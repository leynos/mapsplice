//! Lexical recognition of external design-document references.
//!
//! A roadmap may make a task depend on an RFC or an ADR rather than another
//! roadmap item, for example `Requires RFC-0002 G1`. This module recognizes
//! that reference from source bytes. It is deliberately lexical: whether the
//! reference sits inside a `Requires` clause is decided by the caller, so the
//! same recognizer can be reused if another dependency keyword is ever adopted.
//!
//! The grammar is narrow on purpose. A document type is `RFC` or `ADR`, matched
//! case-sensitively. The number follows either a hyphen (`RFC-0002`) or
//! whitespace (`RFC 0002`) and keeps its zero padding. Optional internal
//! references name a gate, decision or section: ASCII letters, an optional
//! hyphen, then digits (`G1` or `G-1`). References are separated by whitespace
//! or a comma. A hyphen between two references (`H4-H5`) is a range, which the
//! caller rejects rather than guesses at.
//!
//! A document number or internal reference must be complete. A digit run that
//! continues into a dotted number (`RFC 1.1.3`, `G1.2`) or a larger word is not
//! consumed as a prefix; the text stays ordinary prose.

use std::ops::Range;

use super::dependency_bytes::ByteCursor;

/// Document types accepted before a number.
const DOCUMENT_TYPES: [&str; 2] = ["RFC", "ADR"];

/// An external design-document requirement found in a dependency clause.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct ExternalReference {
    /// Normalized document name, such as `RFC-0002`, keeping source padding.
    pub(crate) document: String,
    /// Internal references in source order, such as `["G1", "G-2"]`.
    pub(crate) refs: Vec<String>,
}

/// A recognized external reference and the byte offset that follows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ExternalScan {
    /// The normalized reference.
    pub(crate) reference: ExternalReference,
    /// Offset one past the last consumed byte.
    pub(crate) end: usize,
}

/// A malformed external reference that must be reported rather than guessed at.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ScanError {
    /// Human-readable reason.
    pub(crate) message: String,
    /// Byte range of the offending text.
    pub(crate) range: Range<usize>,
}

/// Recognize an external reference beginning exactly at `start`.
///
/// Returns `Ok(None)` when no document type begins at `start`, or when the
/// separator or number is malformed. Returns `Err` for a recognized document
/// followed by an unsupported range of internal references.
///
/// # Example
///
/// ```text
/// scan("RFC-0002 G1, G-2 and 1.1.1", 0)
/// // document "RFC-0002", refs ["G1", "G-2"], end before "and"
/// ```
pub(crate) fn scan(value: &str, start: usize) -> Result<Option<ExternalScan>, ScanError> {
    let bytes = value.as_bytes();
    let Some((kind, number_start, number_end)) = document_prefix(bytes, start) else {
        return Ok(None);
    };
    if crate::roadmap::external_dependency::is_project_alias_at(value, start) {
        return Ok(None);
    }
    let number = value.get(number_start..number_end).unwrap_or_default();
    let mut end = number_end;
    let mut refs = Vec::new();
    while let Some(reference) = next_reference(value, end)? {
        end = reference.token_end;
        refs.push(reference.text);
    }
    Ok(Some(ExternalScan {
        reference: ExternalReference {
            document: format!("{kind}-{number}"),
            refs,
        },
        end,
    }))
}

/// Return the document type and number bounds when a whole document begins.
///
/// A well-formed document needs a word-start type, a hyphen or whitespace, and
/// a digit run that does not continue into another word or a dotted number. The
/// dotted check keeps `RFC 1.1.3` from being read as document `RFC-1` with a
/// stray `.1.3`. Callers use this both to parse a reference and to recognize
/// where the next reference starts, so the two decisions cannot disagree.
fn document_prefix(bytes: &[u8], start: usize) -> Option<(&'static str, usize, usize)> {
    let kind = document_kind_at(bytes, start)?;
    if !ByteCursor::at(bytes, start).is_word_start() {
        return None;
    }
    let number_start = number_start_after_type(bytes, start + kind.len())?;
    let number_end = ByteCursor::at(bytes, number_start).consume_digits();
    if number_end == number_start || continues_number(bytes, number_end) {
        return None;
    }
    Some((kind, number_start, number_end))
}

/// Return whether a digit run ending at `end` continues into a larger word or
/// dotted number, so it cannot be a complete document number or reference.
fn continues_number(bytes: &[u8], end: usize) -> bool {
    ByteCursor::at(bytes, end)
        .byte_at()
        .is_some_and(|byte| byte.is_ascii_alphanumeric())
        || ByteCursor::at(bytes, end).is_dotted_continuation()
}

/// Return the document type spelled at `start`, when it is `RFC` or `ADR`.
fn document_kind_at(bytes: &[u8], start: usize) -> Option<&'static str> {
    DOCUMENT_TYPES
        .into_iter()
        .find(|kind| ByteCursor::at(bytes, start).starts_with(kind.as_bytes()))
}

/// Return where the document number begins after the type and its separator.
///
/// The separator is a hyphen or any whitespace, matching the design grammar and
/// the clause scanner, which treats `char::is_whitespace` as whitespace. A
/// non-breaking space therefore still separates `RFC` from its number, so the
/// digits are never mistaken for a roadmap anchor and rewritten.
fn number_start_after_type(bytes: &[u8], after_type: usize) -> Option<usize> {
    if ByteCursor::at(bytes, after_type).byte_at()? == b'-' {
        return Some(after_type + 1);
    }
    if !is_whitespace_start(bytes, after_type) {
        return None;
    }
    let after_space = skip_whitespace_unicode(bytes, after_type);
    match ByteCursor::at(bytes, after_space).byte_at()? {
        b'-' => Some(after_space + 1),
        _ => Some(after_space),
    }
}

/// Return whether a UTF-8 character at `index` is Unicode whitespace.
///
/// The scanner works over bytes, so a multi-byte whitespace character such as
/// U+00A0 (non-breaking space, `C2 A0`) is decoded here before it is skipped.
fn is_whitespace_start(bytes: &[u8], index: usize) -> bool {
    decoded_char_at(bytes, index).is_some_and(char::is_whitespace)
}

/// Decode the UTF-8 character beginning at `index`.
fn decoded_char_at(bytes: &[u8], index: usize) -> Option<char> {
    let tail = bytes.get(index..)?;
    let width = match tail.first()? {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => return None,
    };
    std::str::from_utf8(tail.get(..width)?).ok()?.chars().next()
}

/// Advance past every Unicode whitespace character, returning the next offset.
fn skip_whitespace_unicode(bytes: &[u8], index: usize) -> usize {
    let mut end = index;
    while let Some(character) = decoded_char_at(bytes, end) {
        if !character.is_whitespace() {
            break;
        }
        end += character.len_utf8();
    }
    end
}

/// One internal reference parsed after the document number.
struct ReferenceToken {
    /// Text exactly as written, such as `G-2`.
    text: String,
    /// Offset one past the token.
    token_end: usize,
}

/// Skip an `and` connector when a complete reference follows it.
///
/// The coding plan permits `and` between internal references, so
/// `RFC-0002 G1 and G-2` must consume the `and`. Ordinary prose such as
/// `G1 and the scope` must not be consumed: the connector is skipped only when
/// a letters-then-digits reference begins after it. Returns the offset just
/// past the connector, or `separator_end` unchanged when it is not skipped.
fn skip_and_connector(value: &str, separator_end: usize) -> usize {
    let bytes = value.as_bytes();
    let Some(letters_end) = consume_letters(bytes, separator_end) else {
        return separator_end;
    };
    let is_connector = value.get(separator_end..letters_end) == Some("and");
    if !is_connector || consume_reference_tail(bytes, letters_end).is_some() {
        return separator_end;
    }
    let after_and = skip_whitespace_unicode(bytes, letters_end);
    // Skip only when whitespace separated the connector from the reference.
    if after_and > letters_end {
        after_and
    } else {
        separator_end
    }
}

/// Parse one internal reference that follows a separator, rejecting a range.
///
/// Returns `Ok(None)` when no reference begins after the separator, so the
/// separator and any prose after it remain untouched.
fn next_reference(value: &str, end: usize) -> Result<Option<ReferenceToken>, ScanError> {
    let bytes = value.as_bytes();
    let after_space = skip_whitespace_unicode(bytes, end);
    let mut separator_end = after_space;
    if ByteCursor::at(bytes, separator_end).byte_at() == Some(b',') {
        separator_end = skip_whitespace_unicode(bytes, separator_end + 1);
    } else if separator_end == end {
        return Ok(None);
    }
    // The coding plan permits `and` between internal references, as in
    // `RFC-0002 G1 and G-2`. Skip the connector only when a complete reference
    // follows it, so ordinary prose such as `G1 and the scope` is not consumed.
    separator_end = skip_and_connector(value, separator_end);
    let Some(letters_end) = consume_letters(bytes, separator_end) else {
        return Ok(None);
    };
    // A document type starts its own external reference. Without this,
    // `RFC-0002 G1, ADR-003 H2` would read `ADR-003` as a reference of
    // `RFC-0002`, so the same ADR would export differently depending on whether
    // it was written `ADR-003` or `ADR 003`. A bare `ADR1` reference, which is
    // not a document, is still read as a reference.
    if document_prefix(bytes, separator_end).is_some() {
        return Ok(None);
    }
    let Some(reference_end) = consume_reference_tail(bytes, letters_end) else {
        return Ok(None);
    };
    if let Some(range_end) = range_after(value, reference_end) {
        return Err(ScanError {
            message: concat!(
                "an internal reference range such as `H4-H5` is not supported; name each ",
                "reference separately"
            )
            .to_owned(),
            range: separator_end..range_end,
        });
    }
    Ok(Some(ReferenceToken {
        text: value
            .get(separator_end..reference_end)
            .unwrap_or_default()
            .to_owned(),
        token_end: reference_end,
    }))
}

/// Consume the ASCII letters at the start of a reference, or return `None`.
fn consume_letters(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start;
    while ByteCursor::at(bytes, index)
        .byte_at()
        .is_some_and(|byte| byte.is_ascii_alphabetic())
    {
        index += 1;
    }
    (index > start).then_some(index)
}

/// Consume an optional hyphen and the required digits that follow the letters.
///
/// A digit run followed by a dot and another digit is a prefix of a dotted
/// number (`G1.2`), not a reference, while a terminal full stop (`G1.`) remains
/// a valid reference ending.
fn consume_reference_tail(bytes: &[u8], letters_end: usize) -> Option<usize> {
    let digits_start = if ByteCursor::at(bytes, letters_end).byte_at() == Some(b'-') {
        letters_end + 1
    } else {
        letters_end
    };
    let digits_end = ByteCursor::at(bytes, digits_start).consume_digits();
    if digits_end == digits_start || continues_number(bytes, digits_end) {
        return None;
    }
    Some(digits_end)
}

/// Detect hyphen and en-dash ranges such as `H4-H5` and `H4–H5`.
fn range_after(value: &str, end: usize) -> Option<usize> {
    let second = value.get(end..)?.strip_prefix(['-', '–'])?;
    let start = value.len() - second.len();
    let letters_end = if second.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        start
    } else {
        consume_letters(value.as_bytes(), start)?
    };
    consume_reference_tail(value.as_bytes(), letters_end)
}

#[cfg(test)]
#[path = "dependency_external_tests.rs"]
mod tests;
