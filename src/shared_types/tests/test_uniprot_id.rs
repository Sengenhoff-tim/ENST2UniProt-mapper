use super::*;

#[test]
fn isoform_id_knows_its_canonical_accession() {
    assert_eq!(
        UniProtIsoId::new("P04637-2").canonical(),
        UniProtCanonId::new("P04637")
    );
}

#[test]
fn uniprot_id_classifies_accessions() {
    assert_eq!(
        UniProtId::from_accession("P04637"),
        UniProtId::Canonical(UniProtCanonId::new("P04637"))
    );
    assert_eq!(
        UniProtId::from_accession("P04637-2"),
        UniProtId::Isoform(UniProtIsoId::new("P04637-2"))
    );
}

#[test]
fn uniprot_id_canonical_for_both_kinds() {
    let expected = UniProtCanonId::new("P04637");
    assert_eq!(UniProtId::from_accession("P04637").canonical(), expected);
    assert_eq!(UniProtId::from_accession("P04637-2").canonical(), expected);
}

#[test]
fn accepts_valid_accessions() {
    for ok in [
        "P04637",
        "Q9Y6K9",
        "O00001",
        "A2BC19",
        "A0A023GPI8",
        "P04637-2",
        "P62258-12",
        "A0A023GPI8-1",
    ] {
        assert!(is_valid_accession(ok), "{ok}");
    }
}

#[test]
fn rejects_invalid_accessions() {
    for bad in [
        "",
        "-",
        "P1",
        "P04637-",
        "P04637--2",
        "P04637-a",
        "p04637",
        "P0463",
        "P046377",
        "A0A023GPI",
        "P1 OR database:cc",
        "P04637&format=json",
        "O0A023GPI8", // the 10-character form cannot start with O, P or Q
        "A0A0236PI8", // the 10-character form needs a letter after A0A0
    ] {
        assert!(!is_valid_accession(bad), "{bad}");
    }
}
