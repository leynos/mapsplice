//! Byte-level helpers shared by the dependency-clause scanners.
//!
//! The anchor scanner and the external-reference scanner both walk the same
//! text value one byte at a time. Keeping the primitive reads and the digit and
//! whitespace runs in one place means the two scanners agree on what a
//! separator and a word boundary are, which is what stops an external
//! document number from being read as a roadmap anchor.

/// Return the byte at `index`, or `None` past the end of the slice.
pub(super) fn byte_at(bytes: &[u8], index: usize) -> Option<u8> { bytes.get(index).copied() }

/// Return whether `needle` begins at `index`.
pub(super) fn starts_with(bytes: &[u8], index: usize, needle: &[u8]) -> bool {
    bytes.get(index..index.saturating_add(needle.len())) == Some(needle)
}

/// Consume consecutive ASCII digits from `index`.
pub(super) fn consume_digits(bytes: &[u8], index: usize) -> usize {
    let mut end = index;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end = end.saturating_add(1);
    }
    end
}

/// Consume consecutive ASCII whitespace from `index`.
pub(super) fn skip_whitespace(bytes: &[u8], index: usize) -> usize {
    let mut end = index;
    while bytes.get(end).is_some_and(u8::is_ascii_whitespace) {
        end = end.saturating_add(1);
    }
    end
}

/// Return whether `index` starts a word rather than continuing one.
pub(super) fn is_word_start(bytes: &[u8], index: usize) -> bool {
    !bytes
        .get(index.wrapping_sub(1))
        .is_some_and(u8::is_ascii_alphanumeric)
}
