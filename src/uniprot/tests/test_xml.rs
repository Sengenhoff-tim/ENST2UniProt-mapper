use super::*;
use crate::test_support::{
    SEQ, minimal_entry_xml, parse_entries, parse_entry, rich_entry, rich_entry_xml, uniprot_xml,
};
use crate::uniprot::FeatureKind;

fn parse_with_excluded(entries: &[String], excluded: &[&str]) -> Vec<String> {
    let excluded: HashSet<UniProtCanonId> =
        excluded.iter().map(|a| UniProtCanonId::new(*a)).collect();
    parse_uniprot_xml(uniprot_xml(entries).as_bytes(), &excluded, "test")
        .unwrap()
        .into_vec()
        .into_iter()
        .map(|(id, _)| id.to_string())
        .collect()
}

#[test]
fn reads_accessions_names_and_sequence() {
    let entry = rich_entry();
    assert_eq!(entry.accessions, ["P99999", "Q00000"]);
    assert_eq!(entry.protein_name.as_deref(), Some("Test protein"));
    assert_eq!(entry.gene_name.as_deref(), Some("TST"));
    assert_eq!(entry.sequence, SEQ);
}

#[test]
fn keeps_only_splice_and_sequence_variant_features() {
    let entry = rich_entry();
    let ids: Vec<&str> = entry
        .features
        .iter()
        .filter_map(|f| f.id.as_deref())
        .collect();
    assert_eq!(
        ids,
        ["VSP_000001", "VSP_000002", "VAR_000001", "VAR_000002"]
    );
}

#[test]
fn reads_feature_details() {
    let entry = rich_entry();
    let vsp1 = &entry.features[0];
    assert_eq!(vsp1.kind, FeatureKind::SpliceVariant);
    assert_eq!((vsp1.begin, vsp1.end), (Some(2), Some(3)));
    assert_eq!(vsp1.original.as_deref(), Some("CD"));
    assert_eq!(vsp1.variations, ["W"]);
    assert_eq!(vsp1.description.as_deref(), Some("In isoform 2."));
    assert_eq!(vsp1.evidence_keys, ["1"]);

    let vsp2 = &entry.features[1];
    assert_eq!((vsp2.original.as_ref(), vsp2.variations.len()), (None, 0));

    let var2 = &entry.features[3];
    assert_eq!(var2.kind, FeatureKind::SequenceVariant);
    assert_eq!((var2.begin, var2.end), (Some(5), Some(5)));
    assert_eq!(var2.location_sequence.as_deref(), Some("P99999-2"));
}

#[test]
fn unknown_positions_are_none() {
    let entry = parse_entry(&minimal_entry_xml(
        "P1",
        r#"<feature type="sequence variant" id="VAR_1"><location><begin status="unknown"/><end position="4"/></location></feature>"#,
    ));
    assert_eq!(
        (entry.features[0].begin, entry.features[0].end),
        (None, Some(4))
    );
}

#[test]
fn reads_the_alternative_products_comment_only() {
    let ap = rich_entry().alternative_products.unwrap();
    assert_eq!(ap.events, ["alternative splicing"]);
    assert_eq!(ap.notes, ["Additional isoforms seem to exist."]);
    assert_eq!(ap.isoforms.len(), 3);

    let iso2 = &ap.isoforms[1];
    assert_eq!(iso2.ids, ["P99999-2"]);
    assert_eq!(iso2.names, ["2", "Beta"]);
    assert_eq!(iso2.sequence_type, IsoformSequenceType::Described);
    assert_eq!(iso2.vsp_ids, ["VSP_000001", "VSP_000002"]);
    assert_eq!(
        ap.isoforms[2].sequence_type,
        IsoformSequenceType::NotDescribed
    );
}

#[test]
fn reads_ensembl_cross_references_with_molecules() {
    let refs = rich_entry().ensembl_refs;
    let refs: Vec<(&str, Option<&str>)> = refs
        .iter()
        .map(|r| (r.transcript_id.as_str(), r.molecule.as_deref()))
        .collect();
    assert_eq!(
        refs,
        [
            ("ENST00000000001.3", Some("P99999-1")),
            ("ENST00000000002.1", Some("P99999-2")),
            ("ENST00000000003.1", None),
        ]
    );
}

#[test]
fn reads_evidence_with_database_and_reference_sources() {
    let entry = parse_entry(&minimal_entry_xml(
        "P1",
        r#"<evidence type="ECO:0000303" key="1"><source><dbReference type="PubMed" id="123"/></source></evidence>
           <evidence type="ECO:0000305" key="2"><source ref="3"/></evidence>
           <evidence type="ECO:0000250" key="3"/>"#,
    ));
    let source = |key: &str| entry.evidences[key].source.clone();
    assert!(
        matches!(source("1"), Some(EvidenceSource::DbRef { db, id }) if db == "PubMed" && id == "123")
    );
    assert!(matches!(source("2"), Some(EvidenceSource::Ref(r)) if r == "3"));
    assert!(source("3").is_none());
    assert_eq!(entry.evidences["3"].code, "ECO:0000250");
}

#[test]
fn unescapes_text_and_attributes() {
    let entry = parse_entry(&minimal_entry_xml(
        "P1",
        r#"<protein><recommendedName><fullName>A &amp; B</fullName></recommendedName></protein>
           <feature type="splice variant" id="VSP_1" description="in &quot;x&quot;"><location><position position="1"/></location></feature>"#,
    ));
    assert_eq!(entry.protein_name.as_deref(), Some("A & B"));
    assert_eq!(entry.features[0].description.as_deref(), Some("in \"x\""));
}

#[test]
fn keeps_document_order_and_skips_excluded_entries() {
    let entries = ["P3", "P1", "P2"].map(|a| minimal_entry_xml(a, ""));
    assert_eq!(parse_with_excluded(&entries, &["P1"]), ["P3", "P2"]);
}

#[test]
fn exclusion_matches_primary_accessions_only() {
    let entries = [rich_entry_xml("P1")];
    assert_eq!(parse_with_excluded(&entries, &["Q00000"]), ["P1"]);
}

#[test]
fn keeps_the_first_of_duplicate_entries() {
    let entries = [
        minimal_entry_xml(
            "P1",
            "<protein><recommendedName><fullName>first</fullName></recommendedName></protein>",
        ),
        minimal_entry_xml(
            "P1",
            "<protein><recommendedName><fullName>second</fullName></recommendedName></protein>",
        ),
    ];
    let parsed = parse_entries(&entries);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].1.protein_name.as_deref(), Some("first"));
}

#[test]
fn skips_entries_without_sequence() {
    let entries = [
        r#"<entry><accession>P1</accession></entry>"#.to_string(),
        minimal_entry_xml("P2", ""),
    ];
    assert_eq!(parse_with_excluded(&entries, &[]), ["P2"]);
}

#[test]
fn skips_entries_whose_sequence_is_not_ascii() {
    // `&#201;` is 'É': the sequence is 5 bytes for 4 residues, so every
    // position/slice arithmetic that counts residues as bytes is off.
    let entries = [
        r#"<entry><accession>P1</accession><sequence>MAC&#201;</sequence></entry>"#.to_string(),
        minimal_entry_xml("P2", ""),
    ];
    assert_eq!(parse_with_excluded(&entries, &[]), ["P2"]);
}

#[test]
fn keeps_sequences_made_of_every_amino_acid_code() {
    // The 20 standard codes plus the ambiguity/rare codes B, J, O, U, X, Z.
    let seq = "ACDEFGHIKLMNPQRSTVWYUOXBZJ";
    let entry = parse_entry(&format!(
        r#"<entry><accession>P1</accession><sequence>{seq}</sequence></entry>"#
    ));
    assert_eq!(entry.sequence, seq);
}

#[test]
fn keeps_sequences_written_as_ascii_character_references() {
    // `&#65;` is 'A': single-byte, so character references must keep working
    // for sequences — only multi-byte ones are rejected.
    let entry =
        parse_entry(r#"<entry><accession>P1</accession><sequence>AC&#65;&#66;</sequence></entry>"#);
    assert_eq!(entry.sequence, "ACAB");
}

#[test]
fn keeps_entries_whose_text_outside_the_sequence_is_not_ascii() {
    // Only `<sequence>` is checked: names and descriptions may legitimately
    // carry accents (`&#246;` is 'ö').
    let entry = parse_entry(&minimal_entry_xml(
        "P1",
        r#"<protein><recommendedName><fullName>T&#246;rsten &amp; S&#246;rg</fullName></recommendedName></protein>
           <gene><name type="primary">TST</name></gene>"#,
    ));
    assert_eq!(
        entry.protein_name.as_deref(),
        Some("T\u{f6}rsten & S\u{f6}rg")
    );
    assert_eq!(entry.gene_name.as_deref(), Some("TST"));
    assert_eq!(entry.sequence, SEQ);
}

#[test]
fn ignores_unknown_elements_and_values() {
    let entry = parse_entry(&minimal_entry_xml(
        "P1",
        r#"<brandNewElement a="b"><x>y</x></brandNewElement>
           <feature type="brand new type"><location><position position="1"/></location></feature>"#,
    ));
    assert!(entry.features.is_empty());
}

#[test]
fn malformed_xml_is_an_error() {
    let xml = "<uniprot><entry><accession>P1</accession><sequence>AC</entry></uniprot>";
    assert!(parse_uniprot_xml(xml.as_bytes(), &HashSet::new(), "test").is_err());
}

#[test]
fn document_cut_between_entries_is_an_error() {
    let complete = uniprot_xml(&[minimal_entry_xml("P1", ""), minimal_entry_xml("P2", "")]);
    let cut = &complete[..complete.find("</entry>").unwrap() + "</entry>".len()];
    let err = parse_uniprot_xml(cut.as_bytes(), &HashSet::new(), "test")
        .err()
        .unwrap();
    assert!(err.to_string().contains("truncated"), "{err}");
}

#[test]
fn truncated_xml_is_an_error() {
    let xml = "<uniprot><entry><accession>P1</accession>";
    assert!(parse_uniprot_xml(xml.as_bytes(), &HashSet::new(), "test").is_err());
}

#[test]
fn resolves_character_references_and_trims_around_references() {
    let entry = parse_entry(&minimal_entry_xml(
        "P1",
        "<protein><recommendedName><fullName>\n    5&#x27;-nucleotidase &lt;&#65;&gt;\n  </fullName></recommendedName></protein>",
    ));
    assert_eq!(entry.protein_name.as_deref(), Some("5'-nucleotidase <A>"));
}

#[test]
fn unknown_entities_are_an_error() {
    let xml = uniprot_xml(&[minimal_entry_xml(
        "P1",
        "<protein><recommendedName><fullName>A &nbsp; B</fullName></recommendedName></protein>",
    )]);
    let err = parse_uniprot_xml(xml.as_bytes(), &HashSet::new(), "test").unwrap_err();
    assert!(
        format!("{err:#}").contains("unknown entity '&nbsp;'"),
        "{err:#}"
    );
}

#[test]
fn a_nested_sequence_is_not_the_entry_sequence() {
    // F-002 guard: elements are matched by their full path, not by their
    // last segment. Text in `comment/isoform/sequence` must not make an
    // entry look like it has a sequence, so this entry is skipped.
    let entry = r#"<entry dataset="Swiss-Prot" created="2000-01-01" modified="2024-01-01" version="1">
  <accession>P1</accession>
  <comment type="alternative products">
    <isoform><id>P1-2</id><sequence type="described">NOT_A_SEQUENCE</sequence></isoform>
  </comment>
</entry>"#;
    assert!(parse_entries(&[entry.to_string()]).is_empty());
}

#[test]
fn db_references_under_evidence_are_not_cross_references() {
    // F-002 guard, Start side: `evidence/source/dbReference` (and its
    // `molecule`) must not be treated as a top-level `dbReference`.
    let entry = parse_entry(&minimal_entry_xml(
        "P1",
        r#"<evidence type="ECO:0000270" key="1"><source><dbReference type="Ensembl" id="ENST00000000009.1"><molecule id="P1-1"/></dbReference></source></evidence>"#,
    ));
    assert!(entry.ensembl_refs.is_empty());
    assert!(entry.evidences.contains_key("1"));
}
