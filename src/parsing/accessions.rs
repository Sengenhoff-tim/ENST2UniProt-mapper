use std::collections::HashSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::shared_types::{UniProtCanonId, UniProtId, is_valid_accession};

use super::log::{Stage, log_line_event, log_line_rejection};

/// Reads the accessions to ensure, one per line (trimmed, blank lines
/// skipped). Isoform accessions such as `P04637-2` are replaced by their
/// entry's accession (`P04637`). Each replacement is logged.
///
/// Why: the output has one entry per UniProt entry, and isoforms are part of
/// it (canonical sequence, VAR_SEQ features, CC ALTERNATIVE PRODUCTS,
/// variants as `P04637-2:<pos>`), never entries of their own. Entries are
/// looked up by canonical primary accession, so an isoform accession would
/// match nothing in the XML and be reported missing. Fetched from the API
/// on its own, it would come back as a separate isoform-only entry without
/// features, i.e. a second, incomplete entry for the same protein.
pub(crate) fn parse_accession_list(path: &Path) -> Result<Vec<UniProtCanonId>> {
    let mut accessions = Vec::new();
    for (location, id) in read_accessions(path)? {
        accessions.push(match id {
            UniProtId::Canonical(id) => id,
            UniProtId::Isoform(iso) => {
                let canonical = iso.canonical();
                log_line_event(
                    Stage::AccessionList,
                    &location,
                    &format!("isoform accession {iso} replaced by its entry {canonical}"),
                );
                canonical
            }
        });
    }
    Ok(accessions)
}

/// Reads the accessions to exclude, one per line (trimmed, blank lines
/// skipped). Only whole entries can be excluded: isoform accessions such as
/// `P04637-2` are logged as rejected and ignored, so that they do not
/// exclude the entire entry `P04637`.
pub(crate) fn parse_exclude_list(path: &Path) -> Result<HashSet<UniProtCanonId>> {
    let mut accessions = HashSet::new();
    for (location, id) in read_accessions(path)? {
        match id {
            UniProtId::Canonical(id) => {
                accessions.insert(id);
            }
            UniProtId::Isoform(iso) => log_line_rejection(
                Stage::AccessionList,
                &location,
                &format!("ignored isoform accession {iso}: only whole entries can be excluded"),
            ),
        }
    }
    Ok(accessions)
}

/// The non-blank lines of `path`, trimmed and classified, each with its
/// `<path>:<line>` location. Lines that are not a valid UniProt accession are
/// logged as rejected and skipped, so they never reach the REST query URL.
fn read_accessions(path: &Path) -> Result<Vec<(String, UniProtId)>> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("failed to read accession list '{}'", path.display()))?;
    let mut accessions = Vec::new();
    for (line_no, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let location = format!("{}:{}", path.display(), line_no + 1);
        if !is_valid_accession(line) {
            log_line_rejection(
                Stage::AccessionList,
                &location,
                &format!("ignored, '{line}' is not a valid UniProt accession"),
            );
            continue;
        }
        accessions.push((location, UniProtId::from_accession(line)));
    }
    Ok(accessions)
}

#[cfg(test)]
#[path = "tests/test_accessions.rs"]
mod tests;
