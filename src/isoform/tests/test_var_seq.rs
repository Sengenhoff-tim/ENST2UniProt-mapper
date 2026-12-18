use super::*;
use crate::test_support::{SEQ, feature};
use crate::uniprot::FeatureKind::SpliceVariant;

fn apply(features: &[Feature]) -> Result<String> {
    apply_var_seq_features(SEQ, &features.iter().collect::<Vec<_>>())
}

#[test]
fn substitutes_a_range() {
    let seq = apply(&[feature(SpliceVariant, "VSP_1", 2, 3, Some("CD"), &["W"])]).unwrap();
    assert_eq!(seq, "AWEFGHIKLMNPQRSTVWY");
}

#[test]
fn deletes_a_range_without_variation() {
    let seq = apply(&[feature(SpliceVariant, "VSP_1", 18, 20, None, &[])]).unwrap();
    assert_eq!(seq, "ACDEFGHIKLMNPQRST");
}

#[test]
fn applies_several_features_regardless_of_input_order() {
    // An earlier feature changing the length must not shift a later one.
    let seq = apply(&[
        feature(SpliceVariant, "VSP_1", 2, 3, Some("CD"), &["WWWW"]),
        feature(SpliceVariant, "VSP_2", 18, 20, None, &[]),
    ])
    .unwrap();
    assert_eq!(seq, "AWWWWEFGHIKLMNPQRST");
}

#[test]
fn rejects_an_original_that_does_not_match() {
    let err = apply(&[feature(SpliceVariant, "VSP_1", 2, 3, Some("XX"), &["W"])]).unwrap_err();
    assert!(err.to_string().contains("mismatch"), "{err}");
}

#[test]
fn rejects_a_variation_that_is_not_ascii() {
    // 'é' is two bytes: splicing it in would leave the reconstructed isoform
    // sequence with byte offsets that disagree with residue counts.
    let err = apply(&[feature(
        SpliceVariant,
        "VSP_1",
        2,
        3,
        Some("CD"),
        &["W\u{e9}"],
    )])
    .unwrap_err();
    assert!(err.to_string().contains("non-ASCII"), "{err}");
}

#[test]
fn rejects_out_of_range_and_unknown_positions() {
    assert!(apply(&[feature(SpliceVariant, "VSP_1", 0, 1, None, &[])]).is_err());
    assert!(apply(&[feature(SpliceVariant, "VSP_1", 19, 21, None, &[])]).is_err());
    assert!(apply(&[feature(SpliceVariant, "VSP_1", 5, 4, None, &[])]).is_err());

    let mut unknown = feature(SpliceVariant, "VSP_1", 1, 1, None, &[]);
    unknown.begin = None;
    assert!(apply(&[unknown]).is_err());
}

#[test]
fn rejects_overlapping_features() {
    // F-004: two deletions whose ranges overlap must be rejected. Applied to
    // the already-mutated sequence they silently remove the wrong residues.
    let err = apply(&[
        feature(SpliceVariant, "VSP_1", 12, 14, None, &[]),
        feature(SpliceVariant, "VSP_2", 10, 15, None, &[]),
    ])
    .unwrap_err();
    assert!(err.to_string().contains("overlap"), "{err}");
}

#[test]
fn rejects_a_feature_that_overlaps_an_earlier_one_regardless_of_order() {
    // The same overlap, given in the opposite input order, must also be caught.
    let err = apply(&[
        feature(SpliceVariant, "VSP_2", 10, 15, None, &[]),
        feature(SpliceVariant, "VSP_1", 12, 14, None, &[]),
    ])
    .unwrap_err();
    assert!(err.to_string().contains("overlap"), "{err}");
}

#[test]
fn applies_the_same_feature_given_twice_once() {
    // F-004: a duplicated vsp_id resolves to the same feature twice; applying
    // it twice would corrupt the sequence, so it is applied once.
    let f = feature(SpliceVariant, "VSP_1", 5, 6, None, &[]);
    let seq = apply(&[f.clone(), f.clone()]).unwrap();
    // removes positions 5..=6 (FG) once
    assert_eq!(seq, "ACDEHIKLMNPQRSTVWY");
}

#[test]
fn applies_the_same_edit_under_different_ids_once() {
    // The same change listed under two VSP ids is one change, not an overlap.
    let seq = apply(&[
        feature(SpliceVariant, "VSP_1", 2, 3, Some("CD"), &["W"]),
        feature(SpliceVariant, "VSP_2", 2, 3, Some("CD"), &["W"]),
    ])
    .unwrap();
    assert_eq!(seq, "AWEFGHIKLMNPQRSTVWY");
}

#[test]
fn rejects_different_edits_of_the_same_range() {
    // Same range, different replacement: neither can be picked safely.
    let err = apply(&[
        feature(SpliceVariant, "VSP_1", 2, 3, Some("CD"), &["W"]),
        feature(SpliceVariant, "VSP_2", 2, 3, Some("CD"), &["Y"]),
    ])
    .unwrap_err();
    assert!(err.to_string().contains("overlap"), "{err}");
}

#[test]
fn accepts_adjacent_but_disjoint_features() {
    // Guard: features that merely touch (one ends where the next begins) are
    // disjoint and must still be applied.
    let seq = apply(&[
        feature(SpliceVariant, "VSP_1", 5, 9, None, &[]),
        feature(SpliceVariant, "VSP_2", 10, 14, None, &[]),
    ])
    .unwrap();
    // removes positions 5..=9 (FGHIK) and 10..=14 (LMNPQ) -> ACDE + RSTVWY
    assert_eq!(seq, "ACDERSTVWY");
}
