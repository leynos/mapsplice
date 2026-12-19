//! Adapter from Markdown parser positions to roadmap source coordinates.
//!
//! Roadmap diagnostics record [`SourceLocation`] values so that the error types
//! never depend on the Markdown AST. This module is the single place where a
//! parser [`Position`] crosses into the roadmap domain, which keeps the
//! conversion at the parser boundary instead of inside the shared error type.

use std::ops::Range;

use markdown::{
    mdast::Text,
    unist::{Point, Position},
};

use super::source_location_alignment::offsets_for_value;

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

/// Map several byte ranges inside one text node with a single alignment.
///
/// Markdown normalizes soft line endings, decodes character references and
/// backslash escapes, and strips continuation indentation, so a text node's
/// value is not a slice of the document. When the document is known, the
/// node's decoded value is aligned with its raw source span once, then all
/// requested start offsets are folded in one pass over the raw source using
/// byte columns and four-byte tab stops. Ranges that cannot be located in the
/// source document fall back independently to folding the decoded value from
/// the node start.
///
/// A single-element slice maps one range. Without the document the value is
/// folded from the node's start, which is exact for a single-line node and for
/// the first line of a wrapped one.
///
/// # Examples
///
/// ```text
/// // Source, parsed into one text node whose value is
/// // "Requires 1.1.2 and 1.0.1.":
/// //
/// //   line 7: "  Requires 1.1.2 and 1.0.1."
/// //
/// // Ranges 11..16 and 21..26 start at column 12 and column 22.
/// ```
pub(crate) fn source_locations_at(
    text: &Text,
    source: Option<&str>,
    ranges: &[Range<usize>],
) -> Vec<Option<SourceLocation>> {
    if ranges.is_empty() {
        return Vec::new();
    }
    let Some(position) = text.position.as_ref() else {
        return vec![None; ranges.len()];
    };
    let fallback_offsets: Vec<usize> = ranges.iter().map(|range| range.start).collect();
    let mut locations = fold_offsets(&position.start, &text.value, &fallback_offsets);
    locate_in_source(text, source, ranges, &mut locations);
    locations
}

/// Locate valid requested ranges inside the node's raw source span.
///
/// Ranges that cannot align to the raw source keep their decoded-value
/// fallback location; aligned ranges are overwritten with raw-source columns.
fn locate_in_source(
    text: &Text,
    source: Option<&str>,
    ranges: &[Range<usize>],
    locations: &mut [Option<SourceLocation>],
) {
    let (Some(document), Some(position)) = (source, text.position.as_ref()) else {
        return;
    };
    let Some((node_source, offsets)) = node_value_offsets(text, position, document) else {
        return;
    };
    let targets = raw_targets(text, ranges, &offsets, node_source);
    if targets.is_empty() {
        return;
    }
    let raw_offsets: Vec<usize> = targets.iter().map(|&(_, offset)| offset).collect();
    let folded = fold_offsets(&position.start, node_source, &raw_offsets);
    for ((index, _), location) in targets.into_iter().zip(folded) {
        store_location(locations, index, location);
    }
}

/// Return the node's raw source span and decoded-byte alignment when valid.
fn node_value_offsets<'a>(
    text: &Text,
    position: &Position,
    document: &'a str,
) -> Option<(&'a str, Vec<usize>)> {
    let span = position.start.offset..position.end.offset;
    let node_source = document.get(span)?;
    let offsets = offsets_for_value(node_source, &text.value)?;
    Some((node_source, offsets))
}

/// Select each range's byte offset in the raw node source, when it aligns.
fn raw_targets(
    text: &Text,
    ranges: &[Range<usize>],
    offsets: &[usize],
    node_source: &str,
) -> Vec<(usize, usize)> {
    ranges
        .iter()
        .enumerate()
        .filter_map(|(index, range)| {
            range_raw_offset(text, range, offsets, node_source)
                .map(|raw_offset| (index, raw_offset))
        })
        .collect()
}

/// Return the raw byte offset for one decoded range start when it is valid.
fn range_raw_offset(
    text: &Text,
    range: &Range<usize>,
    offsets: &[usize],
    node_source: &str,
) -> Option<usize> {
    let token = text.value.get(range.clone())?;
    if token.is_empty() {
        return None;
    }
    let raw_offset = *offsets.get(range.start)?;
    node_source.get(..raw_offset).map(|_| raw_offset)
}

/// Store a computed location when its result slot exists.
fn store_location(
    locations: &mut [Option<SourceLocation>],
    index: usize,
    location: Option<SourceLocation>,
) {
    if let Some(slot) = locations.get_mut(index) {
        *slot = location;
    }
}

/// Fold several byte-prefix offsets of `value` from `start` in one pass.
///
/// Each result matches folding the prefix ending at that byte offset from
/// `start`. Offsets beyond the value length produce `None`.
fn fold_offsets(start: &Point, value: &str, offsets: &[usize]) -> Vec<Option<SourceLocation>> {
    let mut ordered: Vec<(usize, usize)> = offsets
        .iter()
        .copied()
        .enumerate()
        .filter(|&(_, offset)| offset <= value.len())
        .map(|(result_index, offset)| (offset, result_index))
        .collect();
    ordered.sort_unstable_by_key(|&(offset, _)| offset);
    let mut locations = vec![None; offsets.len()];
    let mut cursor = FoldCursor::new(start, value.as_bytes());
    for (target, result_index) in ordered {
        cursor.advance(target);
        store_location(&mut locations, result_index, Some(cursor.location()));
    }
    locations
}

/// Cursor that folds byte prefixes of one value into source coordinates.
struct FoldCursor<'a> {
    /// Bytes being folded.
    bytes: &'a [u8],
    /// Next byte index to fold.
    index: usize,
    /// Current one-based line.
    line: usize,
    /// Current one-based column.
    column: usize,
    /// Whether the previous folded byte was a carriage return.
    pending_carriage_return: bool,
}

impl<'a> FoldCursor<'a> {
    /// Start folding `bytes` from `start`.
    const fn new(start: &Point, bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            index: 0,
            line: start.line,
            column: start.column,
            pending_carriage_return: false,
        }
    }

    /// Fold bytes up to `target`, matching prefix folding for carriage returns.
    fn advance(&mut self, target: usize) {
        while self.index < target {
            let Some(byte) = self.bytes.get(self.index).copied() else {
                break;
            };
            self.index += 1;
            if self.pending_carriage_return && byte == b'\n' {
                self.pending_carriage_return = false;
                continue;
            }
            self.pending_carriage_return = false;
            self.fold_byte(byte);
        }
    }

    /// Apply one byte to the line and column counters.
    const fn fold_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.advance_line(),
            b'\r' => {
                self.advance_line();
                self.pending_carriage_return = true;
            }
            b'\t' => self.column = ((self.column + 3) & !3) + 1,
            _ => self.column += 1,
        }
    }

    /// Move to column one on the next line.
    const fn advance_line(&mut self) {
        self.line += 1;
        self.column = 1;
    }

    /// Return the location at the current folded prefix.
    const fn location(&self) -> SourceLocation {
        SourceLocation {
            line: self.line,
            column: self.column,
        }
    }
}

#[cfg(test)]
#[path = "source_location_tests.rs"]
mod tests;
