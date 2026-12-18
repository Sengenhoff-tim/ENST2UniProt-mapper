use super::*;
use crate::test_support::{minimal_entry_xml, rich_entry_xml, uniprot_xml, write_file};

/// Runs the whole pipeline offline (no API fallbacks) on:
/// - XML: P99999 (rich: consumes ENST..01-03), P88888, P77777 (excluded)
/// - include list: P00000 (not in the XML)
/// - id mapping: ENST..30 -> P77777 (excluded), ENST..40 -> P66666 (nowhere)
/// - variants: ENST..02 (on P99999-2), ENST..09 (unmapped), ENST..30,
///   ENST..40, ENST..50 (unmapped, not in the FASTA)
/// - FASTA: ENST..09, ENST..30, ENST..40
///
/// Returns the output's ID lines.
async fn run_offline() -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str, content: &str| write_file(&dir, name, content);

    let xml = uniprot_xml(&[
        rich_entry_xml("P99999"),
        minimal_entry_xml("P88888", ""),
        minimal_entry_xml("P77777", ""),
    ]);
    let opts = RunOptions {
        ensure_accessions: Some(path("acc.txt", "P00000\n")),
        sample_variants: Some(path(
            "variants.txt",
            "ENST00000000002.1\t3E>3K\n\
                 ENST00000000009.1\t2A>2Y\n\
                 ENST00000000030.1\t2A>2C\n\
                 ENST00000000040.1\t1M>1V\n\
                 ENST00000000050.1\t1M>1V\n",
        )),
        ensembl_idmapping: Some(path(
            "idmapping.dat",
            "P99999-2\tEnsembl_TRS\tENST00000000002.1\n\
             P77777\tEnsembl_TRS\tENST00000000030.1\n\
             P66666\tEnsembl_TRS\tENST00000000040.1\n",
        )),
        exclude_accessions: Some(path("exclude.txt", "P77777\n")),
        output: dir.path().join("out.txt"),
        uniprot_xml: Some(path("uniprot.xml", &xml)),
        uniprot_api_fallback: false,
        ensembl_fasta: Some(path(
            "pep.fa",
            ">ENST00000000009.1\nMACDEFGH\n>ENST00000000030.1\nMAAAA\n>ENST00000000040.1\nMWWWW\n",
        )),
        ensembl_api_fallback: false,
        retry_config: RetryConfig::default(),
        uniprot_variants_enabled: true,
    };
    let output_path = opts.output.clone();

    run(opts).await.unwrap();

    std::fs::read_to_string(output_path)
        .unwrap()
        .lines()
        .filter_map(|l| l.strip_prefix("ID   "))
        .map(|l| l.split_whitespace().next().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn builds_xml_entries_then_ensembl_entries_and_honours_the_exclude_list() {
    assert_eq!(
        run_offline().await,
        [
            // every XML entry except the excluded P77777, in file order
            "P99999",
            "P88888",
            // unconsumed sample transcripts with a FASTA sequence, sorted;
            // ENST..30 maps to the excluded P77777, ENST..50 has no sequence
            "ENST00000000009",
            "ENST00000000040",
        ]
    );
}

/// `RunOptions` with every input missing, writing to `output`.
fn no_inputs(output: std::path::PathBuf) -> RunOptions {
    RunOptions {
        ensure_accessions: None,
        sample_variants: None,
        ensembl_idmapping: None,
        exclude_accessions: None,
        output,
        uniprot_xml: None,
        uniprot_api_fallback: false,
        ensembl_fasta: None,
        ensembl_api_fallback: false,
        retry_config: RetryConfig::default(),
        uniprot_variants_enabled: true,
    }
}

/// A previous good result at `--output`, which no failed run may destroy.
const PREVIOUS_OUTPUT: &str = "ID   P12345   A result written by an earlier run.\n";

/// Every input that aborts the run while it is being read: the run must then
/// leave an existing `--output` exactly as it was (F-003).
#[tokio::test]
async fn a_run_that_fails_on_an_input_does_not_touch_the_previous_output() {
    let dir = tempfile::tempdir().unwrap();
    let output = write_file(&dir, "out.txt", PREVIOUS_OUTPUT);
    let xml = write_file(
        &dir,
        "uniprot.xml",
        &uniprot_xml(&[minimal_entry_xml("P99999", "")]),
    );
    let missing = dir.path().join("missing.txt");
    let not_utf8 = dir.path().join("not-utf8.txt");
    std::fs::write(&not_utf8, [0xff, 0xfe, 0x00, 0x01]).unwrap();

    let cases: Vec<(&str, RunOptions)> = vec![
        (
            "--ensure-accessions missing",
            RunOptions {
                ensure_accessions: Some(missing.clone()),
                uniprot_xml: Some(xml.clone()),
                ..no_inputs(output.clone())
            },
        ),
        (
            "--sample-variants missing",
            RunOptions {
                sample_variants: Some(missing.clone()),
                uniprot_xml: Some(xml.clone()),
                ..no_inputs(output.clone())
            },
        ),
        (
            "--sample-variants not UTF-8",
            RunOptions {
                sample_variants: Some(not_utf8.clone()),
                uniprot_xml: Some(xml.clone()),
                ..no_inputs(output.clone())
            },
        ),
        (
            "--ensembl-idmapping missing",
            RunOptions {
                ensembl_idmapping: Some(missing.clone()),
                uniprot_xml: Some(xml.clone()),
                ..no_inputs(output.clone())
            },
        ),
        (
            "--exclude-accessions missing",
            RunOptions {
                exclude_accessions: Some(missing.clone()),
                uniprot_xml: Some(xml.clone()),
                ..no_inputs(output.clone())
            },
        ),
        (
            "--uniprot-xml missing",
            RunOptions {
                uniprot_xml: Some(missing.clone()),
                ..no_inputs(output.clone())
            },
        ),
    ];

    for (label, opts) in cases {
        let err = run(opts).await.unwrap_err();
        assert_eq!(
            std::fs::read_to_string(&output).unwrap(),
            PREVIOUS_OUTPUT,
            "{label}: the failed run destroyed the previous output (error: {err:?})"
        );
    }
}

/// The same for a run that fails *after* the first entries were written: here
/// `--ensembl-fasta` cannot be opened, which aborts step 5.
#[tokio::test]
async fn a_run_that_fails_after_writing_entries_does_not_touch_the_previous_output() {
    let dir = tempfile::tempdir().unwrap();
    let output = write_file(&dir, "out.txt", PREVIOUS_OUTPUT);
    let opts = RunOptions {
        uniprot_xml: Some(write_file(
            &dir,
            "uniprot.xml",
            &uniprot_xml(&[minimal_entry_xml("P99999", "")]),
        )),
        // ENST..09 is consumed by no entry, so the FASTA is read in step 5.
        sample_variants: Some(write_file(
            &dir,
            "variants.txt",
            "ENST00000000009.1\t2A>2Y\n",
        )),
        ensembl_fasta: Some(dir.path().join("missing-pep.fa")),
        ..no_inputs(output.clone())
    };

    let err = run(opts).await.unwrap_err();

    assert_eq!(
        std::fs::read_to_string(&output).unwrap(),
        PREVIOUS_OUTPUT,
        "the failed run destroyed the previous output (error: {err:?})"
    );
}

#[tokio::test]
async fn without_inputs_an_empty_file_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("out.txt");

    run(no_inputs(output.clone())).await.unwrap();

    assert_eq!(std::fs::read_to_string(output).unwrap(), "");
}

#[tokio::test]
async fn without_an_id_mapping_the_xml_entries_are_still_written() {
    let dir = tempfile::tempdir().unwrap();
    let xml = uniprot_xml(&[
        minimal_entry_xml("P99999", ""),
        minimal_entry_xml("P88888", ""),
    ]);
    let output = dir.path().join("out.txt");
    let opts = RunOptions {
        uniprot_xml: Some(write_file(&dir, "uniprot.xml", &xml)),
        ensure_accessions: Some(write_file(&dir, "acc.txt", "P99999\n")),
        ..no_inputs(output.clone())
    };

    run(opts).await.unwrap();

    let out = std::fs::read_to_string(output).unwrap();
    let ids: Vec<&str> = out
        .lines()
        .filter_map(|l| l.strip_prefix("ID   "))
        .map(|l| l.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(ids, ["P99999", "P88888"]);
}

/// Guard: a *successful* run still replaces the whole `--output` (it must not
/// append to, or leave beside, what was there before), and leaves no
/// half-written temporary file behind.
#[tokio::test]
async fn a_successful_run_replaces_the_previous_output() {
    let dir = tempfile::tempdir().unwrap();
    let output = write_file(&dir, "out.txt", "STALE CONTENT THAT MUST NOT SURVIVE\n");
    let opts = RunOptions {
        uniprot_xml: Some(write_file(
            &dir,
            "uniprot.xml",
            &uniprot_xml(&[minimal_entry_xml("P99999", "")]),
        )),
        ..no_inputs(output.clone())
    };

    run(opts).await.unwrap();

    let out = std::fs::read_to_string(&output).unwrap();
    assert!(
        !out.contains("STALE CONTENT"),
        "the run did not replace the previous output: {out}"
    );
    assert!(out.contains("ID   P99999"), "unexpected output: {out}");

    let mut files: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(files, ["out.txt", "uniprot.xml"], "leftover files");
}

/// Guard: an output path that cannot be created is still reported as such,
/// with the same message, now that the file is created only once the inputs
/// have been read.
#[tokio::test]
async fn an_unwritable_output_path_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let opts = RunOptions {
        uniprot_xml: Some(write_file(
            &dir,
            "uniprot.xml",
            &uniprot_xml(&[minimal_entry_xml("P99999", "")]),
        )),
        output: dir.path().join("no-such-dir").join("out.txt"),
        ..no_inputs(dir.path().join("out.txt"))
    };

    let err = run(opts).await.unwrap_err();

    assert!(
        format!("{err:?}").contains("failed to create output file"),
        "unexpected error: {err:?}"
    );
}


/// A minimal entry with an explicit sequence and one Ensembl cross-reference,
/// so a sample variant can be routed onto it.
fn entry_with_sequence(sequence: &str) -> String {
    format!(
        r#"<entry dataset="Swiss-Prot" created="2000-01-01" modified="2024-01-01" version="1">
  <accession>P99999</accession>
  <dbReference type="Ensembl" id="ENST00000000001.1"/>
  <sequence length="4" mass="400" checksum="0" modified="2000-01-01" version="1">{sequence}</sequence>
</entry>"#
    )
}

/// Runs the pipeline on [`entry_with_sequence`] with one sample variant.
async fn run_with_variant(sequence: &str, variant: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let xml = uniprot_xml(&[entry_with_sequence(sequence)]);
    let output = dir.path().join("out.txt");
    let opts = RunOptions {
        uniprot_xml: Some(write_file(&dir, "uniprot.xml", &xml)),
        sample_variants: Some(write_file(&dir, "variants.txt", variant)),
        ..no_inputs(output.clone())
    };

    run(opts).await.unwrap();

    std::fs::read_to_string(output).unwrap()
}

/// An entry whose `<sequence>` carries a character reference to a non-ASCII
/// code point (`&#201;` is 'É': 5 bytes for 4 residues) must be rejected rather
/// than resolved: position arithmetic counts residues as bytes, so a variant at
/// the last position slices mid-character and panics the whole run.
#[tokio::test]
async fn a_non_ascii_sequence_is_rejected_instead_of_panicking_the_run() {
    let out = run_with_variant("MAC&#201;", "ENST00000000001.1\t5X>5Y\n").await;
    assert!(
        !out.contains("P99999"),
        "the corrupt entry must not be written:\n{out}"
    );
}

/// Guard: the same run with an ASCII sequence still writes the entry and places
/// the sample variant, so rejecting non-ASCII sequences does not over-reach.
#[tokio::test]
async fn an_ascii_sequence_of_the_same_shape_is_still_written() {
    let out = run_with_variant("MACX", "ENST00000000001.1\t4X>4Y\n").await;
    assert!(out.contains("ID   P99999"), "{out}");
    assert!(
        out.contains("FT   VARIANT         4\nFT                   /note=\"X -> Y\""),
        "{out}"
    );
}


/// F-009 inputs, fully offline:
/// - XML: P22222 (`xml_body` inserted; no cross-reference by default)
/// - id mapping: ENST..31 -> P11111 (excluded) and -> P22222
/// - variants: ENST..31 with 2C>2Y, which fits both P22222's sequence and the
///   FASTA sequence below
/// - FASTA: ENST..31
///
/// Returns the output.
async fn run_partially_excluded_mapping(xml_body: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str, content: &str| write_file(&dir, name, content);

    let xml = uniprot_xml(&[minimal_entry_xml("P22222", xml_body)]);
    let opts = RunOptions {
        ensure_accessions: None,
        sample_variants: Some(path("variants.txt", "ENST00000000031.1\t2C>2Y\n")),
        ensembl_idmapping: Some(path(
            "idmapping.dat",
            "P11111\tEnsembl_TRS\tENST00000000031.1\n\
             P22222\tEnsembl_TRS\tENST00000000031.1\n",
        )),
        exclude_accessions: Some(path("exclude.txt", "P11111\n")),
        output: dir.path().join("out.txt"),
        uniprot_xml: Some(path("uniprot.xml", &xml)),
        uniprot_api_fallback: false,
        ensembl_fasta: Some(path("pep.fa", ">ENST00000000031.1\nACDEFGH\n")),
        ensembl_api_fallback: false,
        retry_config: RetryConfig::default(),
        uniprot_variants_enabled: true,
    };
    let output_path = opts.output.clone();

    run(opts).await.unwrap();

    std::fs::read_to_string(output_path).unwrap()
}

/// The excluded P11111 is left out, but P22222 is not, and P22222's entry does
/// not cross-reference ENST..31: the transcript must still get its synthetic
/// entry instead of losing its sample variant.
#[tokio::test]
async fn a_transcript_with_one_excluded_and_one_kept_accession_keeps_its_variant() {
    let out = run_partially_excluded_mapping("").await;

    assert!(out.contains("ID   P22222"), "{out}");
    assert!(out.contains("ID   ENST00000000031"), "{out}");
    assert!(out.contains("/id=\"ENST00000000031_0\""), "{out}");
}

/// Guard: when the kept accession's entry does cross-reference the transcript,
/// the entry consumes it, so no synthetic entry is written next to it.
#[tokio::test]
async fn a_transcript_consumed_by_its_kept_accession_gets_no_synthetic_entry() {
    let out =
        run_partially_excluded_mapping("<dbReference type=\"Ensembl\" id=\"ENST00000000031.1\"/>")
            .await;

    let ids: Vec<&str> = out
        .lines()
        .filter_map(|l| l.strip_prefix("ID   "))
        .map(|l| l.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(ids, ["P22222"], "{out}");
    assert!(out.contains("/id=\"ENST00000000031_0\""), "{out}");
}
