use std::collections::{HashMap, HashSet};

use crate::shared_types::{EnsemblId, UniProtCanonId};

use super::log::{Stage, log_pipeline_event};

/// Appends every accession that `id_mapping` maps one of the `ensts` to,
/// unless it is already in `accessions`. The ENSTs are visited sorted by id
/// (callers typically pass `HashMap` keys), so the result is stable across
/// runs.
pub(super) fn extend_with_mapped_accessions<'a>(
    accessions: &mut Vec<UniProtCanonId>,
    ensts: impl Iterator<Item = &'a EnsemblId>,
    id_mapping: &HashMap<EnsemblId, Vec<UniProtCanonId>>,
) {
    let mut existing: HashSet<UniProtCanonId> = accessions.iter().cloned().collect();

    let mut ensts: Vec<&EnsemblId> = ensts.collect();
    ensts.sort();

    for ensembl_id in ensts {
        if let Some(uniprot_ids) = id_mapping.get(ensembl_id) {
            for uniprot_id in uniprot_ids {
                if existing.insert(uniprot_id.clone()) {
                    accessions.push(uniprot_id.clone());
                }
            }
        }
    }
}

/// Sample-variant ENSTs that no processed UniProt entry consumed: no id
/// mapping, a mapped accession found neither in the XML nor via the API, or
/// not cross-referenced by the entry. They get a sequence from Ensembl
/// (FASTA, then API) so their variants are kept.
///
/// The id mapping is assumed to be complete: an ENST is dropped (and logged)
/// only if every accession it maps to is excluded. An ENST that also maps to a
/// non-excluded accession keeps its Ensembl entry, so its sample variants are
/// not lost when that other entry does not consume it. An ENST absent from the
/// mapping has no UniProt identity and always gets its Ensembl entry.
/// Sorted for stable output.
pub(super) fn ensembl_fallback_candidates<'a>(
    variant_ensts: impl Iterator<Item = &'a EnsemblId>,
    id_mapping: &HashMap<EnsemblId, Vec<UniProtCanonId>>,
    assigned: &HashSet<EnsemblId>,
    excluded: &HashSet<UniProtCanonId>,
) -> Vec<EnsemblId> {
    let mut result: Vec<EnsemblId> = variant_ensts
        .filter(|enst| !assigned.contains(*enst))
        .filter(|enst| {
            let mapped: &[UniProtCanonId] =
                id_mapping.get(*enst).map(Vec::as_slice).unwrap_or_default();
            let all_excluded = !mapped.is_empty() && mapped.iter().all(|id| excluded.contains(id));
            if all_excluded {
                let ids: Vec<&str> = mapped.iter().map(|id| id.as_str()).collect();
                log_pipeline_event(
                    Stage::TranscriptMapping,
                    enst.as_str(),
                    &format!(
                        "excluded from Ensembl fallback, all mapped accessions excluded ({})",
                        ids.join(", ")
                    ),
                );
            }
            !all_excluded
        })
        .cloned()
        .collect();
    result.sort();
    result
}

#[cfg(test)]
#[path = "tests/test_mapping.rs"]
mod tests;
