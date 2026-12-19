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

/// Return whether `index` starts a word rather than continuing one.
///
/// A digit after `.<digit>` continues a dotted number such as `G1.2`, and a
/// digit after a letter-hyphen prefix continues a reference or hyphenated word
/// such as `G-1` or `RFC-1`. Neither starts a word, so their digits are not
/// read as roadmap anchors.
pub(super) fn is_word_start(bytes: &[u8], index: usize) -> bool {
    !is_word_continuation(bytes, index)
}

/// Return whether the byte before `index` continues a word or dotted number.
fn is_word_continuation(bytes: &[u8], index: usize) -> bool {
    let previous = bytes.get(index.wrapping_sub(1)).copied();
    if previous.is_some_and(|byte| byte.is_ascii_alphanumeric()) {
        return true;
    }
    if previous == Some(b'.')
        && bytes
            .get(index.wrapping_sub(2))
            .is_some_and(u8::is_ascii_digit)
    {
        return true;
    }
    previous == Some(b'-')
        && bytes
            .get(index.wrapping_sub(2))
            .is_some_and(u8::is_ascii_alphabetic)
}

/// Return whether a dot is part of a dotted numeric token.
pub(super) fn is_dot_between_digits(bytes: &[u8], index: usize) -> bool {
    bytes
        .get(index.wrapping_sub(1))
        .is_some_and(u8::is_ascii_digit)
        && bytes.get(index + 1).is_some_and(u8::is_ascii_digit)
}

/// Return an anchor candidate that starts exactly at `start`.
pub(super) fn anchor_candidate_at(value: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = value.as_bytes();
    let byte = byte_at(bytes, start)?;
    if !is_anchor_start(bytes, start, byte) {
        return None;
    }
    let end = consume_anchor(bytes, start);
    is_anchor_end(bytes, end).then_some((start, end))
}

/// Return whether an anchor candidate ends before another alphanumeric byte.
pub(super) fn is_anchor_end(bytes: &[u8], end: usize) -> bool {
    !bytes.get(end).is_some_and(u8::is_ascii_alphanumeric)
}

/// Return whether a byte can start an anchor candidate.
pub(super) fn is_anchor_start(bytes: &[u8], start: usize, byte: u8) -> bool {
    byte.is_ascii_digit() && is_word_start(bytes, start)
}

/// Consume a dotted numeric anchor candidate from its starting byte.
pub(super) fn consume_anchor(bytes: &[u8], start: usize) -> usize {
    let mut end = consume_digits(bytes, start);
    while has_dot_digit(bytes, end) {
        end = consume_digits(bytes, end + 1);
    }
    end
}

/// Return whether a digit run ending at `end` continues as a dotted number.
pub(super) fn is_dotted_continuation(bytes: &[u8], end: usize) -> bool { has_dot_digit(bytes, end) }

/// Return whether a dot is followed by another digit segment.
fn has_dot_digit(bytes: &[u8], dot_index: usize) -> bool {
    matches!(
        (bytes.get(dot_index), bytes.get(dot_index + 1)),
        (Some(b'.'), Some(next)) if next.is_ascii_digit()
    )
}
