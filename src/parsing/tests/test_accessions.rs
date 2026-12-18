use super::*;
use crate::test_support::write_file;

#[test]
fn reads_one_accession_per_line_trimmed_skipping_blanks() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_file(&dir, "acc.txt", "P04637\n  P38398 \n\nQ9Y6K9\n");
    let ids = parse_accession_list(&path).unwrap();
    let ids: Vec<&str> = ids.iter().map(UniProtCanonId::as_str).collect();
    assert_eq!(ids, ["P04637", "P38398", "Q9Y6K9"]);
}

#[test]
fn missing_file_is_an_error() {
    assert!(parse_accession_list(std::path::Path::new("/nonexistent/acc.txt")).is_err());
}

#[test]
fn isoform_accessions_are_replaced_by_their_entry() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_file(&dir, "acc.txt", "P04637-2\nP38398\n");
    let ids = parse_accession_list(&path).unwrap();
    let ids: Vec<&str> = ids.iter().map(UniProtCanonId::as_str).collect();
    assert_eq!(ids, ["P04637", "P38398"]);
}

#[test]
fn exclude_list_ignores_isoform_accessions() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_file(&dir, "exclude.txt", "P04637-2\n  P38398 \n\n");
    let excluded = parse_exclude_list(&path).unwrap();
    assert_eq!(excluded, [UniProtCanonId::new("P38398")].into());
}

#[test]
fn rejects_lines_that_are_not_valid_uniprot_accessions() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_file(
        &dir,
        "acc.txt",
        "P04637\nP1 OR database:cc\nQ9Y6K9\nnot a valid accession line with spaces & weird\n",
    );
    let ids = parse_accession_list(&path).unwrap();
    let ids: Vec<&str> = ids.iter().map(UniProtCanonId::as_str).collect();
    assert_eq!(ids, ["P04637", "Q9Y6K9"]);
}

#[test]
fn keeps_every_valid_accession_form() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_file(
        &dir,
        "acc.txt",
        "P04637\nP04637-2\nQ9Y6K9\nA0A1B2C3D4\n  P38398  \n",
    );
    let ids = parse_accession_list(&path).unwrap();
    let ids: Vec<&str> = ids.iter().map(UniProtCanonId::as_str).collect();
    assert_eq!(ids, ["P04637", "P04637", "Q9Y6K9", "A0A1B2C3D4", "P38398"]);
}
