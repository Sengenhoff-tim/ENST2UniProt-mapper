//! Amino acid sequences.

use super::newtype::string_newtype;

string_newtype!(
    /// Amino acid sequence (one-letter codes).
    Sequence
);

/// Whether `seq` can be counted and sliced by bytes.
///
/// Residue positions, spans and counts are byte-based everywhere in this crate
/// (`variant::stop`, `isoform::var_seq`, `format`), which is only correct while
/// every residue is a single byte. Input boundaries reject sequences carrying a
/// multi-byte character instead of letting that arithmetic slice mid-character
/// and panic the run.
pub(crate) fn is_single_byte(seq: &str) -> bool {
    seq.is_ascii()
}
