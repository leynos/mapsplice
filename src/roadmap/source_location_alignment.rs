//! Raw-source alignment for mapping decoded text offsets to source positions.
//!
//! The Markdown adapter decodes character references and backslash escapes and
//! strips continuation prefixes, so a text node's value is not a slice of the
//! document. This module walks the node's raw source span once to map every
//! decoded byte back to its byte offset in the raw source.

use markdown::{decode_named, decode_numeric};

/// Map every decoded value byte back to its byte offset in the raw source.
///
/// The Markdown adapter decodes character references and backslash escapes and
/// removes the indentation and trailing whitespace that the parser strips. The
/// roadmap parser also replaces some node values with a suffix of the raw text
/// without advancing the node start, so each possible suffix start is tried
/// until one decodes the whole value. A mismatch returns `None` so callers can
/// fall back rather than report a shifted column.
pub(super) fn offsets_for_value(node_source: &str, value: &str) -> Option<Vec<usize>> {
    let boundaries = (0..=node_source.len()).filter(|&index| node_source.is_char_boundary(index));
    for start in boundaries {
        if let Some(offsets) = align_value_from(node_source, value, start) {
            return Some(offsets);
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

/// One position in the raw source and decoded value during alignment.
#[derive(Clone, Copy)]
struct Cursor {
    /// Raw byte index in the node source.
    raw: usize,
    /// Decoded value byte index.
    value: usize,
}

/// Saved alignment state for retrying a continuation line without a prefix.
struct Branch {
    /// Cursor position where the alternative content starts.
    cursor: Cursor,
    /// Length of the offsets vector before the line was consumed.
    offsets_len: usize,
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

    /// Consume one character reference, backslash escape, literal byte, or
    /// stripped space from the raw source.
    fn consume_step(
        &mut self,
        raw_index: usize,
        decoded_remaining: &[u8],
    ) -> Option<AlignmentStep> {
        if let Some(step) = self.consume_character_reference(raw_index, decoded_remaining) {
            return Some(step);
        }
        let raw_byte = self.raw.get(raw_index).copied()?;
        let value_byte = decoded_remaining.first().copied()?;
        if let Some(step) = self.consume_backslash_escape(raw_index, value_byte) {
            return Some(step);
        }
        self.literal_or_space(raw_index, raw_byte, value_byte)
    }

    /// Return every possible content start after stripping a continuation prefix.
    ///
    /// A `>` at a continuation line start may be a stripped blockquote marker
    /// or literal text: only the surrounding container indentation determines
    /// which, and that is absent from the raw node span. The caller therefore
    /// tries the literal position before each marker-stripped alternative. The
    /// full value alignment decides which candidate matches the parser.
    fn continuation_prefix_candidates(
        &self,
        mut raw_index: usize,
        decoded_remaining: &[u8],
    ) -> Vec<usize> {
        let mut candidates = Vec::new();
        while let Some(byte) = self.raw.get(raw_index).copied() {
            if byte == b'>' {
                candidates.push(raw_index);
                raw_index += 1;
            } else if matches!(byte, b' ' | b'\t')
                && !self.retains_whitespace(raw_index, decoded_remaining)
            {
                raw_index += 1;
            } else {
                break;
            }
        }
        candidates.push(raw_index);
        candidates
    }

    /// Branch the cursor over continuation prefixes when at a line start.
    fn prepare_line_start(
        &mut self,
        branches: &mut Vec<Branch>,
        cursor: &mut Cursor,
        decoded_remaining: &[u8],
    ) {
        if !self.is_line_start {
            return;
        }
        let candidates = self.continuation_prefix_candidates(cursor.raw, decoded_remaining);
        let offsets_len = self.offsets.len();
        for &candidate in candidates.iter().skip(1).rev() {
            branches.push(Branch {
                cursor: Cursor {
                    raw: candidate,
                    value: cursor.value,
                },
                offsets_len,
            });
        }
        if let Some(&candidate) = candidates.first() {
            cursor.raw = candidate;
        }
        self.is_line_start = false;
    }

    /// Restore the latest alternative continuation prefix, if one exists.
    fn restore_branch(&mut self, branches: &mut Vec<Branch>, cursor: &mut Cursor) -> bool {
        let Some(branch) = branches.pop() else {
            return false;
        };
        self.offsets.truncate(branch.offsets_len);
        *cursor = branch.cursor;
        self.is_line_start = false;
        true
    }

    /// Return the offsets when only whitespace remains in the raw source.
    fn finish(&self, raw_index: usize) -> Option<Vec<usize>> {
        let remainder = self.raw.get(raw_index..)?;
        if remainder.iter().all(u8::is_ascii_whitespace) {
            return Some(self.offsets.clone());
        }
        None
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
    let mut cursor = Cursor {
        raw: start,
        value: 0,
    };
    let mut branches = Vec::new();
    loop {
        if cursor.value == decoded.len() {
            if let Some(offsets) = aligner.finish(cursor.raw) {
                return Some(offsets);
            }
        } else if let Some(step) = advance(&mut aligner, &mut branches, &mut cursor, decoded) {
            aligner.record_consumed(&step);
            cursor.raw = step.raw_next;
            cursor.value += step.value_next;
            continue;
        }
        aligner
            .restore_branch(&mut branches, &mut cursor)
            .then_some(())?;
    }
}

/// Consume one decoded step from `cursor`, or return `None` when it cannot
/// continue and a saved branch should be tried instead.
fn advance(
    aligner: &mut Aligner<'_>,
    branches: &mut Vec<Branch>,
    cursor: &mut Cursor,
    decoded: &[u8],
) -> Option<AlignmentStep> {
    let remaining = decoded.get(cursor.value..)?;
    aligner.prepare_line_start(branches, cursor, remaining);
    aligner.consume_step(cursor.raw, remaining)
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
