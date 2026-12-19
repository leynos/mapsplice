//! Adapter from Markdown parser positions to roadmap source coordinates.
//!
//! Roadmap diagnostics record [`SourceLocation`] values so that the error types
//! never depend on the Markdown AST. This module is the single place where a
//! parser [`Position`] crosses into the roadmap domain, which keeps the
//! conversion at the parser boundary instead of inside the shared error type.

use std::ops::Range;

use markdown::{
    decode_named,
    decode_numeric,
    mdast::Text,
    unist::{Point, Position},
};

/// One-based source coordinates captured from a Markdown parser point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceLocation {
    /// One-based source line.
    pub line: usize,
    /// One-based source column.
    pub column: usize,
}

impl std::fmt::Display for SourceLocation {
    /// Render the coordinates as `line N, column M` for diagnostics.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "line {}, column {}", self.line, self.column)
    }
}

/// Convert a Markdown parser position to one-based roadmap coordinates.
pub(crate) const fn source_location(position: &Position) -> SourceLocation {
    SourceLocation {
        line: position.start.line,
        column: position.start.column,
    }
}

/// Map a byte range inside a text node to the source coordinates of its start.
///
/// Markdown normalizes soft line endings, decodes character references and
/// backslash escapes, and strips continuation indentation, so a text node's
/// value is not a slice of the document. When the document is known, the
/// decoded offset is mapped back to the node's raw source span and folded
/// using byte columns and four-byte tab stops. Without the document the value
/// is folded from the node's start, which is exact for a single-line node and
/// for the first line of a wrapped one.
///
/// # Examples
///
/// ```text
/// // Source, parsed into one text node whose value is
/// // "Requires 1.1.2\nand 1.0.1.":
/// //
/// //   line 7: "  Requires 1.1.2"
/// //   line 8: "  and 1.0.1."
/// //
/// // Offset 19..24 is "1.0.1"; the source location is line 8, column 7.
/// ```
pub(crate) fn source_location_at(
    text: &Text,
    source: Option<&str>,
    range: Range<usize>,
) -> Option<SourceLocation> {
    let position = text.position.as_ref()?;
    if let Some(document) = source
        && let Some(location) = locate_in_source(text, document, &range)
    {
        return Some(location);
    }
    fold_from_start(&position.start, &text.value, range.start)
}

/// Locate a decoded byte offset inside the node's raw source span.
fn locate_in_source(text: &Text, source: &str, range: &Range<usize>) -> Option<SourceLocation> {
    let position = text.position.as_ref()?;
    let token = text.value.get(range.clone())?;
    if token.is_empty() {
        return None;
    }
    let span = position.start.offset..position.end.offset;
    let node_source = source.get(span)?;
    let raw_offset = source_offset_for_value(node_source, &text.value, range.start)?;
    let prefix = node_source.get(..raw_offset)?;
    fold_from_start(&position.start, prefix, prefix.len())
}

/// Map a decoded value byte offset back to its byte offset in the raw source.
///
/// The Markdown adapter decodes character references and backslash escapes and
/// removes the indentation and trailing whitespace that the parser strips. The
/// roadmap parser also replaces some node values with a suffix of the raw text
/// without advancing the node start, so each possible suffix start is tried
/// until one decodes the whole value. A mismatch returns `None` so callers can
/// fall back rather than report a shifted column.
fn source_offset_for_value(node_source: &str, value: &str, target: usize) -> Option<usize> {
    let boundaries = (0..=node_source.len()).filter(|&index| node_source.is_char_boundary(index));
    for start in boundaries {
        if let Some(offsets) = align_value_from(node_source, value, start) {
            return offsets.get(target).copied();
        }
    }
    None
}

/// The raw and decoded byte positions after consuming one source element.
struct AlignmentStep {
    /// Raw byte index just past the consumed source element.
    raw_next: usize,
    /// Number of decoded value bytes produced by the element.
    value_next: usize,
}

/// Decoder state that aligns one raw node span with its decoded value.
struct Aligner<'a> {
    /// Raw source span of the Markdown text node.
    node_source: &'a str,
    /// Raw bytes of `node_source`.
    raw: &'a [u8],
    /// Source offset recorded for each decoded value byte.
    offsets: Vec<usize>,
    /// Whether the raw cursor is at the start of a continuation line.
    is_line_start: bool,
}

impl<'a> Aligner<'a> {
    /// Start aligning `node_source` with a value of `capacity` decoded bytes.
    fn new(node_source: &'a str, capacity: usize) -> Self {
        Self {
            node_source,
            raw: node_source.as_bytes(),
            offsets: Vec::with_capacity(capacity),
            is_line_start: false,
        }
    }

    /// Consume one blockquote marker, character reference, backslash escape,
    /// literal byte, or stripped space from the raw source.
    fn step(&mut self, raw_index: usize, decoded_remaining: &[u8]) -> Option<AlignmentStep> {
        let start_index = if self.is_line_start {
            self.skip_continuation_prefix(raw_index, decoded_remaining)
        } else {
            raw_index
        };
        if let Some(step) = self.consume_character_reference(start_index, decoded_remaining) {
            return Some(step);
        }
        let raw_byte = self.raw.get(start_index).copied()?;
        let value_byte = decoded_remaining.first().copied()?;
        if let Some(step) = self.consume_backslash_escape(start_index, value_byte) {
            return Some(step);
        }
        self.literal_or_space(start_index, raw_byte, value_byte)
    }

    /// Skip stripped indentation and blockquote markers at a continuation line
    /// start, stopping before raw whitespace that appears in the decoded value.
    fn skip_continuation_prefix(&self, mut raw_index: usize, decoded_remaining: &[u8]) -> usize {
        while let Some(byte) = self.raw.get(raw_index).copied() {
            let is_prefix = match byte {
                b'>' => true,
                b' ' | b'\t' => !self.retains_whitespace(raw_index, decoded_remaining),
                _ => false,
            };
            if !is_prefix {
                break;
            }
            raw_index += 1;
        }
        raw_index
    }

    /// Return whether raw whitespace at `raw_index` survives as decoded content.
    fn retains_whitespace(&self, raw_index: usize, decoded_remaining: &[u8]) -> bool {
        let Some(&value_byte) = decoded_remaining.first() else {
            return false;
        };
        if self.raw.get(raw_index).copied() != Some(value_byte) {
            return false;
        }
        match decoded_remaining.get(1) {
            None => true,
            Some(&b' ' | b'\t') => false,
            Some(&next) => self.raw.get(raw_index + 1).copied() == Some(next),
        }
    }

    /// Update the line-start state after a step that consumed a decoded byte.
    fn record_consumed(&mut self, step: &AlignmentStep) {
        if step.value_next == 0 {
            return;
        }
        let consumed = self.raw.get(step.raw_next.saturating_sub(1)).copied();
        self.is_line_start = matches!(consumed, Some(b'\n' | b'\r'));
    }

    /// Match a character reference at `raw_index` and record each decoded
    /// byte's source start.
    fn consume_character_reference(
        &mut self,
        raw_index: usize,
        decoded_remaining: &[u8],
    ) -> Option<AlignmentStep> {
        let rest = self.node_source.get(raw_index..)?;
        let (reference, consumed) = character_reference(rest)?;
        if !decoded_remaining.starts_with(reference.as_bytes()) {
            return None;
        }
        self.offsets
            .extend(std::iter::repeat_n(raw_index, reference.len()));
        Some(AlignmentStep {
            raw_next: raw_index + consumed,
            value_next: reference.len(),
        })
    }

    /// Match a backslash escape at `raw_index` against the next decoded byte.
    fn consume_backslash_escape(
        &mut self,
        raw_index: usize,
        value_byte: u8,
    ) -> Option<AlignmentStep> {
        if self.raw.get(raw_index) != Some(&b'\\') {
            return None;
        }
        let escaped = self.raw.get(raw_index + 1).copied()?;
        if !escaped.is_ascii_punctuation() {
            return None;
        }
        if escaped != value_byte {
            return None;
        }
        self.offsets.push(raw_index + 1);
        Some(AlignmentStep {
            raw_next: raw_index + 2,
            value_next: 1,
        })
    }

    /// Match a literal byte, or skip a space or tab that the parser stripped.
    fn literal_or_space(
        &mut self,
        raw_index: usize,
        raw_byte: u8,
        value_byte: u8,
    ) -> Option<AlignmentStep> {
        if raw_byte == value_byte {
            self.offsets.push(raw_index);
            return Some(AlignmentStep {
                raw_next: raw_index + 1,
                value_next: 1,
            });
        }
        if raw_byte == b' ' || raw_byte == b'\t' {
            return Some(AlignmentStep {
                raw_next: raw_index + 1,
                value_next: 0,
            });
        }
        None
    }
}

/// Decode raw source from `start` and record the source offset of every value
/// byte.
fn align_value_from(node_source: &str, value: &str, start: usize) -> Option<Vec<usize>> {
    let decoded = value.as_bytes();
    let mut aligner = Aligner::new(node_source, decoded.len());
    let mut raw_index = start;
    let mut value_index = 0usize;
    while value_index < decoded.len() {
        let remaining = decoded.get(value_index..)?;
        let step = aligner.step(raw_index, remaining)?;
        aligner.record_consumed(&step);
        raw_index = step.raw_next;
        value_index += step.value_next;
    }
    let remainder = aligner.raw.get(raw_index..)?;
    remainder
        .iter()
        .all(u8::is_ascii_whitespace)
        .then_some(aligner.offsets)
}

/// Form of a Markdown character reference.
#[derive(Clone, Copy)]
enum ReferenceKind {
    /// Named reference such as `&amp;`.
    Named,
    /// Decimal numeric reference such as `&#105;`.
    Decimal,
    /// Hexadecimal numeric reference such as `&#x69;`.
    Hex,
}

impl ReferenceKind {
    /// Classify the bytes following `&` and return the value start offset.
    fn from_bytes(bytes: &[u8]) -> Option<(Self, usize)> {
        let marker = bytes.get(1).copied()?;
        if marker != b'#' {
            return Some((Self::Named, 1));
        }
        let sign = bytes.get(2).copied()?;
        if sign == b'x' || sign == b'X' {
            return Some((Self::Hex, 3));
        }
        Some((Self::Decimal, 2))
    }

    /// Maximum number of value bytes allowed by this reference form.
    const fn max_length(self) -> usize {
        match self {
            Self::Named => 31,
            Self::Decimal => 7,
            Self::Hex => 6,
        }
    }

    /// Return whether `byte` is valid in this reference form's value.
    const fn is_value_byte(self, byte: u8) -> bool {
        match self {
            Self::Named => byte.is_ascii_alphanumeric(),
            Self::Decimal => byte.is_ascii_digit(),
            Self::Hex => byte.is_ascii_hexdigit(),
        }
    }

    /// Decode the reference value.
    fn decode(self, value: &str) -> Option<String> {
        match self {
            Self::Named => decode_named(value, true),
            Self::Decimal => Some(decode_numeric(value, 10)),
            Self::Hex => Some(decode_numeric(value, 16)),
        }
    }
}

/// Decode one Markdown character reference at the start of `source`.
fn character_reference(source: &str) -> Option<(String, usize)> {
    let bytes = source.as_bytes();
    if bytes.first() != Some(&b'&') {
        return None;
    }
    let (kind, value_start) = ReferenceKind::from_bytes(bytes)?;
    let value_end = scan_reference_value(bytes, value_start, kind)?;
    let value = source.get(value_start..value_end)?;
    Some((kind.decode(value)?, value_end + 1))
}

/// Find the end of a reference value and require a closing semicolon.
fn scan_reference_value(bytes: &[u8], start: usize, kind: ReferenceKind) -> Option<usize> {
    let mut end = start;
    while end - start < kind.max_length() {
        let Some(byte) = bytes.get(end).copied() else {
            break;
        };
        if !kind.is_value_byte(byte) {
            break;
        }
        end += 1;
    }
    if end == start || bytes.get(end) != Some(&b';') {
        return None;
    }
    Some(end)
}

/// Advance a start point over a raw prefix, counting line breaks and bytes.
fn fold_from_start(start: &Point, value: &str, offset: usize) -> Option<SourceLocation> {
    let prefix = value.as_bytes().get(..offset)?;
    let (mut line, mut column) = (start.line, start.column);
    let mut index = 0usize;
    while let Some(byte) = prefix.get(index).copied() {
        match byte {
            b'\n' => {
                line += 1;
                column = 1;
            }
            b'\r' => {
                line += 1;
                column = 1;
                if prefix.get(index + 1) == Some(&b'\n') {
                    index += 1;
                }
            }
            b'\t' => column = ((column + 3) & !3) + 1,
            _ => column += 1,
        }
        index += 1;
    }
    Some(SourceLocation { line, column })
}

#[cfg(test)]
#[path = "source_location_tests.rs"]
mod tests;
