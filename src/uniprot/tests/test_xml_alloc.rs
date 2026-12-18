//! F-002: heap-allocation measurement for the UniProt XML event loop.
//!
//! `parse_entry` used to build fresh `String`s for path matching on every
//! XML event (element name + `path.join("/")` on Start, `join` on End).
//! This counts the allocations `parse_uniprot_xml` actually makes on
//! synthetic inputs of 1x/4x/16x the 39-entry `testdata` dump and checks
//! (a) the count grows linearly with input size and (b) it stays below a
//! per-tag-event budget that the per-event join allocations blew.
//!
//! Counts, not timings: deterministic on any machine.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::OnceLock;

use super::*;

thread_local! {
    /// `Some(n)` = count this thread's allocations into `n`; `None` = off.
    /// Const-init and free of `Drop`, so reading it inside the allocator
    /// can never allocate or recurse.
    static COUNTED: Cell<Option<usize>> = const { Cell::new(None) };
}

fn count_on_this_thread() {
    COUNTED.with(|c| {
        if let Some(n) = c.get() {
            c.set(Some(n + 1));
        }
    });
}

/// Counts every `alloc`/`alloc_zeroed`/`realloc` the marked thread performs;
/// everything else falls through to the system allocator unchanged, so the
/// rest of the test suite behaves exactly as before.
struct CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_on_this_thread();
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_on_this_thread();
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_on_this_thread();
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAlloc = CountingAlloc;

/// The 39-entry TrEMBL dump shipped with the repo.
const DUMP: &[u8] = include_bytes!("../../../testdata/uniprot_rest_response_39.xml");

/// `reps` copies of the dump's 39 `<entry>` blocks in one document.
/// Duplicate accessions are fine: the parser fully parses every `<entry>`
/// and only de-duplicates on insert, so allocations scale with `reps`.
fn scaled_dump(reps: usize) -> Vec<u8> {
    let doc = std::str::from_utf8(DUMP).expect("the dump is UTF-8");
    let mut blocks: Vec<&str> = Vec::new();
    let mut rest = doc;
    while let Some(start) = rest.find("<entry") {
        let close = rest.find("</entry>").expect("balanced </entry>");
        let end = close + "</entry>".len();
        blocks.push(&rest[start..end]);
        rest = &rest[end..];
    }
    assert_eq!(blocks.len(), 39, "expected the 39-entry dump");
    let mut out = String::with_capacity(DUMP.len() * reps + 64);
    out.push_str("<uniprot>\n");
    for _ in 0..reps {
        for block in &blocks {
            out.push_str(block);
            out.push('\n');
        }
    }
    out.push_str("</uniprot>\n");
    out.into_bytes()
}

/// Start+End ("tag") events of `xml`, counted with the parser's reader
/// configuration.
fn count_tag_events(xml: &[u8]) -> usize {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().expand_empty_elements = true;
    let mut buf = Vec::new();
    let mut events = 0;
    loop {
        buf.clear();
        match reader.read_event_into(&mut buf).expect("well-formed XML") {
            Event::Eof => break,
            Event::Start(_) | Event::End(_) => events += 1,
            _ => {}
        }
    }
    events
}

/// Allocations `parse_uniprot_xml` makes for `xml`. Only this thread's
/// allocations are counted, so tests running in parallel cannot pollute the
/// delta. Returns (allocations, tag events).
fn parse_and_count(xml: &[u8]) -> (usize, usize) {
    let events = count_tag_events(xml);
    COUNTED.with(|c| c.set(Some(0)));
    let entries = parse_uniprot_xml(xml, &HashSet::new(), "alloc-measure").expect("parses");
    let allocations = COUNTED.with(|c| c.take().unwrap());
    assert_eq!(
        entries.len(),
        39,
        "the 39 unique accessions survive de-duplication"
    );
    (allocations, events)
}

/// Allocations of one `parse_uniprot_xml` run at one input size.
struct Measurement {
    reps: usize,
    allocations: usize,
    tag_events: usize,
}

/// Measurements for 1x/4x/16x copies of the dump, computed once (the parse
/// is the expensive part) and shared by both tests below.
fn measurements() -> &'static [Measurement; 3] {
    static MEASUREMENTS: OnceLock<[Measurement; 3]> = OnceLock::new();
    MEASUREMENTS.get_or_init(|| {
        std::array::from_fn(|i| {
            let reps = [1usize, 4, 16][i];
            let xml = scaled_dump(reps);
            let (allocations, tag_events) = parse_and_count(&xml);
            println!(
                "reps={reps:>2} ({:>4} entries): {:>9} allocations, {:>8} tag events, {:.3} allocations per tag event",
                reps * 39,
                allocations,
                tag_events,
                allocations as f64 / tag_events as f64
            );
            Measurement {
                reps,
                allocations,
                tag_events,
            }
        })
    })
}

/// F-002 regression guard: matching an event against its path must not cost
/// heap allocations per event. Before the fix this budget was exceeded by
/// ~2x: every Start event allocated the element name plus a fresh
/// `path.join("/")`, every End event another `join`. The remaining
/// allocations are the owned attribute/value strings the entry model needs,
/// proportional to kept data rather than to events.
const ALLOC_BUDGET_PER_TAG_EVENT: f64 = 1.0;

#[test]
fn event_loop_stays_below_the_per_event_allocation_budget() {
    for m in measurements().iter() {
        let per_event = m.allocations as f64 / m.tag_events as f64;
        assert!(
            per_event < ALLOC_BUDGET_PER_TAG_EVENT,
            "reps={}: {per_event:.3} allocations per tag event exceed the budget \
             of {ALLOC_BUDGET_PER_TAG_EVENT} (F-002: per-event path allocations)",
            m.reps
        );
    }
}

/// Guard for behaviour the F-002 fix must not change: the allocation count
/// stays proportional to the input size — no super-linear path handling and
/// no per-event constant blow-up. Passes before and after the fix.
#[test]
fn allocation_count_grows_linearly_with_input_size() {
    let m = measurements();
    let growth = |a: &Measurement, b: &Measurement| b.allocations as f64 / a.allocations as f64;
    let g14 = growth(&m[0], &m[1]);
    let g416 = growth(&m[1], &m[2]);
    let g116 = growth(&m[0], &m[2]);
    println!("allocation growth: 1x->4x {g14:.2}x, 4x->16x {g416:.2}x, 1x->16x {g116:.2}x");
    // 4x input => ~4x allocations, 16x => ~16x, with generous tolerance for
    // the fixed per-parse overhead (reader buffers, one-time setup).
    assert!(
        (3.0..=5.5).contains(&g14),
        "1x->4x growth {g14:.2}x not linear"
    );
    assert!(
        (3.0..=5.5).contains(&g416),
        "4x->16x growth {g416:.2}x not linear"
    );
    assert!(
        (11.0..=22.0).contains(&g116),
        "1x->16x growth {g116:.2}x not linear"
    );
}
