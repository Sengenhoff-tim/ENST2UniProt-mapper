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

/// Whether `s` is a valid UniProt accession, optionally with an isoform
/// suffix (`P04637`, `A0A023GPI8`, `P04637-2`).
///
/// Follows UniProt's accession format:
/// `[OPQ][0-9][A-Z0-9]{3}[0-9]` or `[A-NR-Z][0-9]([A-Z][A-Z0-9]{2}[0-9]){1,2}`,
/// plus `-<digits>` for an isoform.
///
/// Accessions are read from user-supplied files and later interpolated into the
/// query string of a UniProt REST URL (`uniprot::batch::build_uniprot_stream_url`),
/// so anything else (spaces, `&`, `+`, `:`, `#`, ...) must be rejected before it
/// gets there. Callers validate every accession they read and log the rest.
pub(crate) fn is_valid_accession(s: &str) -> bool {
    let (base, isoform) = match s.split_once('-') {
        Some((base, isoform)) => (base, Some(isoform)),
        None => (s, None),
    };
    let isoform_ok = isoform.is_none_or(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    isoform_ok && is_valid_base_accession(base.as_bytes())
}

fn is_valid_base_accession(b: &[u8]) -> bool {
    let upper_or_digit = |c: u8| c.is_ascii_uppercase() || c.is_ascii_digit();
    match b {
        // [OPQ][0-9][A-Z0-9]{3}[0-9]
        [b'O' | b'P' | b'Q', d, rest @ .., last] if b.len() == 6 => {
            d.is_ascii_digit() && rest.iter().all(|&c| upper_or_digit(c)) && last.is_ascii_digit()
        }
        // [A-NR-Z][0-9]([A-Z][A-Z0-9]{2}[0-9]){1,2}
        [first, d, blocks @ ..] if b.len() == 6 || b.len() == 10 => {
            first.is_ascii_uppercase()
                && !matches!(first, b'O' | b'P' | b'Q')
                && d.is_ascii_digit()
                && blocks.chunks(4).all(|block| {
                    block[0].is_ascii_uppercase()
                        && upper_or_digit(block[1])
                        && upper_or_digit(block[2])
                        && block[3].is_ascii_digit()
                })
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "tests/test_uniprot_id.rs"]
mod tests;
