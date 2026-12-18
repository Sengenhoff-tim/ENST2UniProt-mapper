use crate::shared_types::is_single_byte;
use crate::uniprot::Feature;
use anyhow::{Result, anyhow};

/// Apply a set of VAR_SEQ features to the canonical sequence to produce an
/// isoform sequence. Features must be applied in descending position order
/// to avoid index drift from earlier substitutions/deletions, and must be
/// pairwise disjoint; overlapping features are rejected rather than applied to
/// an already-mutated sequence (which would silently corrupt the result).
///
/// Features describing the same edit (same range, `original` and replacement)
/// are applied once, whatever their VSP ids: the same change listed under two
/// names is one change, not an overlap.
pub(super) fn apply_var_seq_features(canonical: &str, features: &[&Feature]) -> Result<String> {
    let mut sorted: Vec<&Feature> = features.to_vec();
    // Descending `begin`; the rest of the key only groups identical edits so
    // that `dedup_by` sees them side by side.
    sorted.sort_by(|a, b| {
        b.begin
            .cmp(&a.begin)
            .then_with(|| edit_key(a).cmp(&edit_key(b)))
    });
    sorted.dedup_by(|a, b| a.begin == b.begin && edit_key(a) == edit_key(b));

    let mut seq = canonical.to_string();

    // `begin` of the feature applied in the previous iteration. Features are
    // applied in descending `begin` order, so this is the lowest `begin`
    // applied so far; a feature reaching into it would overlap an already
    // applied one (F-004).
    let mut prev_begin = usize::MAX;

    for feature in sorted {
        let start = feature
            .begin
            .ok_or_else(|| anyhow!("VAR_SEQ begin position is unknown"))?;
        let end = feature
            .end
            .ok_or_else(|| anyhow!("VAR_SEQ end position is unknown"))?;

        if start == 0 || start > end || end > seq.len() {
            return Err(anyhow!(
                "VAR_SEQ position {}..{} out of range for sequence length {}",
                start,
                end,
                seq.len()
            ));
        }

        // Overlapping features must not be applied to the already-mutated
        // sequence: the second edit would hit shifted residues (and, for
        // features without `<original>`, go unverified), silently corrupting
        // the isoform. Reject instead so the isoform is skipped and logged.
        if end >= prev_begin {
            return Err(anyhow!(
                "overlapping VAR_SEQ features: {}..{} overlaps the feature already applied at {}",
                start,
                end,
                prev_begin
            ));
        }
        prev_begin = start;

        let range_start = start - 1;
        let range_end = end;

        if let Some(original) = feature.original.as_deref() {
            let actual = &seq[range_start..range_end];
            if actual != original {
                return Err(anyhow!(
                    "VAR_SEQ original sequence mismatch at {}..{}: expected '{}', found '{}'",
                    start,
                    end,
                    original,
                    actual
                ));
            }
        }

        // no <variation> = "Missing" → deletion
        let replacement = feature.variations.first().map(|s| s.as_str()).unwrap_or("");
        if !is_single_byte(replacement) {
            return Err(anyhow!(
                "VAR_SEQ variation at {}..{} contains non-ASCII characters",
                start,
                end
            ));
        }

        seq.replace_range(range_start..range_end, replacement);
    }

    Ok(seq)
}

/// What a feature does to the sequence, apart from its `begin`: two features
/// with the same `begin` and key are the same edit.
fn edit_key(f: &Feature) -> (Option<usize>, Option<&str>, Option<&str>) {
    (
        f.end,
        f.original.as_deref(),
        f.variations.first().map(String::as_str),
    )
}

#[cfg(test)]
#[path = "tests/test_var_seq.rs"]
mod tests;
