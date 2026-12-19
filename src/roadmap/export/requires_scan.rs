//! Citation-aware clause scanning for export paragraphs.
//!
//! A dependency clause (`Requires 1.1.1. Success: keep this.`) ends at its last
//! anchor, so prose after that point stays ordinary content. A footnote marker
//! written inside the clause is content too: the dependency is consumed, but
//! the citation must stay visible so a consumer can tell the requirement is
//! sourced.
//!
//! Finding the clause boundary in the rendered text alone is wrong, because a
//! marker's own label is rendered into that text: `[^1.1.1]` looks like an
//! anchor, so the clause would end inside the marker and leave stray brackets
//! in the exported value. The clause boundary is therefore searched in a
//! boundary rendering derived from the collapsed rendering by replacing each
//! marker with spaces of the same byte length. Dependency collection treats a
//! footnote reference as whitespace before scanning, so the two agree: a marker
//! contributes no anchor digits or clause terminator, and a marker between
//! `Requires` and an anchor counts as a clause separator.
//!
//! Equal-length replacements keep the boundary and rendered strings
//! byte-identical in length, so an anchor boundary addresses the same bytes in
//! both. Each marker's position in the collapsed rendering comes from the
//! renderer itself, which records the byte offset of every marker it emits, so
//! membership in the clause is a position rather than a search for marker
//! text. Prose that spells a marker literally — an escaped `\[^&#xE000;]`, say
//! — therefore cannot be mistaken for a citation, and a label that is
//! whitespace-only, multi-byte (`é`), or repeated can neither duplicate a
//! marker, swallow one, nor shift the prose boundary.

use markdown::mdast::Node;

use super::{super::render::inline::render_inline_export_with_markers, text::collapse_whitespace};
use crate::roadmap::error::RoadmapResult;

/// A paragraph rendered in both forms the clause scan needs.
pub(super) struct ClauseRender {
    /// The paragraph as the export will emit it, with real markers.
    pub(super) rendered: String,
    /// The paragraph with every marker replaced by spaces of the same byte
    /// length, byte-identical in length to `rendered`, used to decide the clause
    /// boundary.
    pub(super) boundary: String,
    /// Each reference's byte offset in the collapsed rendering, paired with its
    /// real marker.
    markers: Vec<(usize, String)>,
}

impl ClauseRender {
    /// Render a paragraph for clause scanning.
    pub(super) fn new(nodes: &[Node]) -> RoadmapResult<Self> {
        let (raw_rendered, raw_markers) = render_inline_export_with_markers(nodes)?;
        let raw_offsets: Vec<usize> = raw_markers.iter().map(|marker| marker.offset).collect();
        let (rendered, positions) = collapse_with_offsets(&raw_rendered, &raw_offsets);
        let markers: Vec<(usize, String)> = raw_markers
            .into_iter()
            .zip(positions)
            .map(|(marker, position)| (position, marker.marker))
            .collect();
        let boundary = blank_marker_spans(&rendered, &markers);
        Ok(Self {
            rendered,
            boundary,
            markers,
        })
    }

    /// Return the markers whose position in the collapsed rendering precedes
    /// `end`.
    ///
    /// `end` is a byte offset into the boundary rendering; blanking preserves
    /// byte length, so the same offset addresses the rendered text.
    /// A marker at or after the boundary sits in the prose the caller keeps
    /// verbatim, so it is not repeated. Every marker that precedes the boundary
    /// is returned, so a label written twice stays twice.
    ///
    /// Position, not presence, decides membership, and each position is the
    /// offset reported by the renderer. Searching for marker text would match
    /// prose that happens to spell a marker; this cannot affect a position taken
    /// from the renderer.
    pub(super) fn markers_before(&self, end: usize) -> Vec<String> {
        self.markers
            .iter()
            .filter(|(position, _)| *position < end)
            .map(|(_, marker)| marker.clone())
            .collect()
    }
}

/// Replace every marker's span in `rendered` with spaces of the same byte
/// length.
///
/// The replacement lets a reference act as whitespace, matching dependency
/// collection's flattening, without exposing the marker's label to the anchor
/// scan. Keeping the original byte length means a boundary found in the result
/// is also a byte offset into `rendered`.
fn blank_marker_spans(rendered: &str, markers: &[(usize, String)]) -> String {
    let spans = marker_spans(markers);
    let mut cursor = SpanCursor::new(&spans);
    let mut boundary = String::with_capacity(rendered.len());
    for (index, character) in rendered.char_indices() {
        if cursor.covers(index) {
            push_blank(&mut boundary, character);
        } else {
            boundary.push(character);
        }
    }
    boundary
}

/// Convert each marker into the byte span it occupies in the collapsed text.
fn marker_spans(markers: &[(usize, String)]) -> Vec<(usize, usize)> {
    markers
        .iter()
        .map(|(position, marker)| {
            let collapsed_length = collapse_whitespace(marker).len();
            (*position, position.saturating_add(collapsed_length))
        })
        .collect()
}

/// Push spaces equal to the character's UTF-8 width, preserving byte offsets.
fn push_blank(boundary: &mut String, character: char) {
    for _ in 0..character.len_utf8() {
        boundary.push(' ');
    }
}

/// Advance through ordered marker spans as the rendered text is scanned.
struct SpanCursor<'spans> {
    /// Marker spans in rendered byte order.
    spans: &'spans [(usize, usize)],
    /// Index of the first span that may still cover the current byte.
    next: usize,
}

impl<'spans> SpanCursor<'spans> {
    /// Start before the first marker span.
    const fn new(spans: &'spans [(usize, usize)]) -> Self { Self { spans, next: 0 } }

    /// Return whether byte `position` is inside a marker span.
    fn covers(&mut self, position: usize) -> bool {
        while self
            .spans
            .get(self.next)
            .is_some_and(|(_, end)| *end <= position)
        {
            self.next += 1;
        }
        self.spans
            .get(self.next)
            .is_some_and(|(start, end)| *start <= position && position < *end)
    }
}

/// Collapse whitespace and translate byte offsets in `raw` to the result.
///
/// Each offset must address a non-whitespace byte, as a rendered marker's
/// opening `[` does. The returned text matches [`collapse_whitespace`], and an
/// offset's mapped value is where its byte lands after whitespace runs are
/// folded to one space and both ends trimmed.
pub(super) fn collapse_with_offsets(raw: &str, offsets: &[usize]) -> (String, Vec<usize>) {
    let mut collapser = Collapser::new(raw.len(), offsets.len());
    for (index, character) in raw.char_indices() {
        collapser.record_offsets(offsets, index);
        collapser.push(character);
    }
    (collapser.collapsed, collapser.positions)
}

/// Accumulator for [`collapse_with_offsets`].
struct Collapser {
    /// The collapsed text built so far.
    collapsed: String,
    /// Translated positions, one per recorded offset.
    positions: Vec<usize>,
    /// Whether a space is owed before the next non-whitespace character.
    pending_space: bool,
    /// Whether any non-whitespace character has been emitted yet.
    started: bool,
    /// Index of the next offset in the input list to record.
    next_offset: usize,
}

impl Collapser {
    /// Prepare to collapse `raw_len` bytes and record `offset_count` offsets.
    fn new(raw_len: usize, offset_count: usize) -> Self {
        Self {
            collapsed: String::with_capacity(raw_len),
            positions: Vec::with_capacity(offset_count),
            pending_space: false,
            started: false,
            next_offset: 0,
        }
    }

    /// Record every offset that addresses byte `index` of the input.
    fn record_offsets(&mut self, offsets: &[usize], index: usize) {
        while offsets.get(self.next_offset) == Some(&index) {
            self.flush_space();
            self.positions.push(self.collapsed.len());
            self.next_offset += 1;
        }
    }

    /// Consume one character, collapsing whitespace as it goes.
    fn push(&mut self, character: char) {
        if character.is_whitespace() {
            self.pending_space = self.started;
        } else {
            self.flush_space();
            self.collapsed.push(character);
            self.started = true;
        }
    }

    /// Emit a space owed from a preceding whitespace run, if any.
    fn flush_space(&mut self) {
        if self.pending_space {
            self.collapsed.push(' ');
            self.pending_space = false;
        }
    }
}
