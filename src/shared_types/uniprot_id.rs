//! UniProt accessions: canonical, isoform, or either.

use super::newtype::string_newtype;

string_newtype!(
    /// Canonical UniProt accession, e.g. `P04637`.
    UniProtCanonId
);

string_newtype!(
    /// UniProt isoform accession, e.g. `P04637-2`.
    UniProtIsoId
);

impl UniProtIsoId {
    /// The canonical accession this isoform belongs to, e.g. `P04637-2` -> `P04637`.
    pub(crate) fn canonical(&self) -> UniProtCanonId {
        UniProtCanonId::new(self.0.split('-').next().unwrap_or(&self.0))
    }
}

/// A UniProt accession that may name either the canonical sequence or an isoform.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum UniProtId {
    Canonical(UniProtCanonId),
    Isoform(UniProtIsoId),
}

impl UniProtId {
    /// Classifies an accession: `P04637-2` is an isoform, `P04637` canonical.
    pub(crate) fn from_accession(accession: &str) -> Self {
        if accession.contains('-') {
            Self::Isoform(UniProtIsoId::new(accession))
        } else {
            Self::Canonical(UniProtCanonId::new(accession))
        }
    }

    /// The canonical accession, e.g. `P04637` for both `P04637` and `P04637-2`.
    pub(crate) fn canonical(&self) -> UniProtCanonId {
        match self {
            Self::Canonical(id) => id.clone(),
            Self::Isoform(id) => id.canonical(),
        }
    }
}

/// Whether `s` is a syntactically valid UniProt accession: non-empty and built
/// only from ASCII letters, digits and `-` (the isoform separator).
///
/// Accessions are read from user-supplied files and later interpolated into the
/// query string of a UniProt REST URL (`uniprot::batch::build_uniprot_stream_url`),
/// where characters such as space, `&`, `+`, `:`, `(`, `)` or `#` would inject or
/// truncate the query. Callers validate every accession they read and reject the
/// rest instead of passing them on.
pub(crate) fn is_valid_accession(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[cfg(test)]
#[path = "tests/test_uniprot_id.rs"]
mod tests;
