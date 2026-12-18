use super::*;
use crate::test_support::strs;

fn enst(id: &str) -> EnsemblId {
    EnsemblId::new(id)
}

fn acc(id: &str) -> UniProtCanonId {
    UniProtCanonId::new(id)
}

fn mapping(pairs: &[(&str, &[&str])]) -> HashMap<EnsemblId, Vec<UniProtCanonId>> {
    pairs
        .iter()
        .map(|(e, accs)| (enst(e), accs.iter().map(|a| acc(a)).collect()))
        .collect()
}

#[test]
fn extends_accessions_in_transcript_order_without_duplicates() {
    let id_mapping = mapping(&[
        ("ENST2", &["P2", "P1"]),
        ("ENST1", &["P3"]),
        ("ENST9", &["P9"]),
    ]);
    let mut accessions = vec![acc("P1")];
    let ensts = [enst("ENST2"), enst("ENST1"), enst("ENST404")];

    extend_with_mapped_accessions(&mut accessions, ensts.iter(), &id_mapping);

    // ENST1 is visited before ENST2; P1 was already present; ENST9 isn't a sample transcript.
    assert_eq!(strs(&accessions), ["P1", "P3", "P2"]);
}

#[test]
fn fallback_candidates_are_unconsumed_and_not_excluded() {
    let id_mapping = mapping(&[
        ("ENST1", &["P1"]),
        ("ENST2", &["P2"]),
        ("ENST3", &["P3", "P4"]),
    ]);
    let variant_ensts = [enst("ENST4"), enst("ENST3"), enst("ENST2"), enst("ENST1")];
    let consumed: HashSet<EnsemblId> = [enst("ENST1")].into();
    let excluded: HashSet<UniProtCanonId> = [acc("P4")].into();

    let candidates =
        ensembl_fallback_candidates(variant_ensts.iter(), &id_mapping, &consumed, &excluded);

    // ENST1 consumed, ENST4 has no mapping, and both are out. ENST3 maps to the
    // excluded P4 *and* to the kept P3, so it stays a candidate: it is dropped
    // only when every mapped accession is excluded (F-009).
    assert_eq!(strs(&candidates), ["ENST2", "ENST3", "ENST4"]);
}

/// F-009: ENST3 maps to P3 (kept) and P4 (excluded) and no entry consumed it,
/// so dropping it would lose its sample variants.
#[test]
fn a_transcript_is_kept_when_only_one_of_its_mapped_accessions_is_excluded() {
    let id_mapping = mapping(&[("ENST3", &["P3", "P4"])]);
    let variant_ensts = [enst("ENST3")];
    let consumed: HashSet<EnsemblId> = HashSet::new();
    let excluded: HashSet<UniProtCanonId> = [acc("P4")].into();

    let candidates =
        ensembl_fallback_candidates(variant_ensts.iter(), &id_mapping, &consumed, &excluded);

    assert_eq!(strs(&candidates), ["ENST3"]);
}

#[test]
fn a_transcript_is_dropped_when_every_mapped_accession_is_excluded() {
    let id_mapping = mapping(&[("ENST3", &["P3", "P4"]), ("ENST5", &["P5"])]);
    let variant_ensts = [enst("ENST3"), enst("ENST5")];
    let consumed: HashSet<EnsemblId> = HashSet::new();
    let excluded: HashSet<UniProtCanonId> = [acc("P3"), acc("P4"), acc("P5")].into();

    let candidates =
        ensembl_fallback_candidates(variant_ensts.iter(), &id_mapping, &consumed, &excluded);

    assert!(candidates.is_empty(), "{candidates:?}");
}

#[test]
fn a_transcript_is_dropped_when_its_only_mapped_accession_is_excluded() {
    let id_mapping = mapping(&[("ENST3", &["P3"])]);
    let variant_ensts = [enst("ENST3")];
    let consumed: HashSet<EnsemblId> = HashSet::new();
    let excluded: HashSet<UniProtCanonId> = [acc("P3")].into();

    let candidates =
        ensembl_fallback_candidates(variant_ensts.iter(), &id_mapping, &consumed, &excluded);

    assert!(candidates.is_empty(), "{candidates:?}");
}

#[test]
fn an_unmapped_transcript_and_one_with_an_empty_mapping_list_are_kept() {
    let mut id_mapping = mapping(&[("ENST3", &[])]);
    id_mapping.insert(enst("ENST7"), Vec::new());
    let variant_ensts = [enst("ENST3"), enst("ENST4"), enst("ENST7")];
    let consumed: HashSet<EnsemblId> = HashSet::new();
    let excluded: HashSet<UniProtCanonId> = [acc("P4")].into();

    let candidates =
        ensembl_fallback_candidates(variant_ensts.iter(), &id_mapping, &consumed, &excluded);

    assert_eq!(strs(&candidates), ["ENST3", "ENST4", "ENST7"]);
}

#[test]
fn a_consumed_transcript_is_not_a_candidate_even_when_one_mapped_accession_is_excluded() {
    let id_mapping = mapping(&[("ENST3", &["P3", "P4"])]);
    let variant_ensts = [enst("ENST3")];
    let consumed: HashSet<EnsemblId> = [enst("ENST3")].into();
    let excluded: HashSet<UniProtCanonId> = [acc("P4")].into();

    let candidates =
        ensembl_fallback_candidates(variant_ensts.iter(), &id_mapping, &consumed, &excluded);

    assert!(candidates.is_empty(), "{candidates:?}");
}
