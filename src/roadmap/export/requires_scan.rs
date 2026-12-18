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
//! in the exported value. The paragraph is therefore rendered a second time
//! with every reference masked, and that masked copy alone decides where the
//! clause ends.
//!
//! Masking replaces each non-whitespace label character with a sentinel of the
//! *same UTF-8 length*, so the masked and rendered strings are byte-identical
//! in length and a boundary measured in one addresses the same bytes in the
//! other. Each reference's position in the collapsed rendering comes from the
//! renderer itself, which records the byte offset of every marker it emits, so
//! membership in the clause is a position rather than a search for marker
//! text. Prose that spells a masked marker literally — an escaped
//! `\[^&#xE000;]`, say — therefore cannot be mistaken for a citation, and a
//! label that is whitespace-only, multi-byte (`é`), or repeated can neither
//! duplicate a marker, swallow one, nor shift the prose boundary.

use markdown::mdast::Node;

use super::{
    super::render::inline::{render_inline_export, render_inline_export_with_markers},
    text::collapse_whitespace,
};
use crate::roadmap::error::RoadmapResult;

/// Sentinel characters available at each UTF-8 length, in code-point order.
///
/// Every character listed here must encode to the class's byte length *and*
/// must not be Unicode whitespace. [`collapse_whitespace`] splits on
/// `char::is_whitespace`, so a whitespace sentinel would be folded away and the
/// masked rendering would stop being byte-identical to the real one — the
/// invariant the whole clause boundary depends on. The ASCII control range is
/// therefore skipped past its `\t`, `\n`, `\u{b}` and `\r`, and the two-byte
/// range starts at `U+00A0`+1 to clear `U+0085` and `U+00A0`. The three- and
/// four-byte private-use blocks contain no whitespace at all.
///
/// Each class holds enough distinct characters for realistic paragraphs; reuse
/// past that point is harmless, because a marker's position comes from the
/// renderer rather than from its sentinel text.
const SENTINELS_ONE_BYTE: [char; 24] = [
    '\u{1}', '\u{2}', '\u{3}', '\u{4}', '\u{5}', '\u{6}', '\u{7}', '\u{e}', '\u{f}', '\u{10}',
    '\u{11}', '\u{12}', '\u{13}', '\u{14}', '\u{15}', '\u{16}', '\u{17}', '\u{18}', '\u{19}',
    '\u{1a}', '\u{1b}', '\u{1c}', '\u{1d}', '\u{1e}',
];

/// Two-byte sentinels, starting above the Latin-1 whitespace code points.
const SENTINELS_TWO_BYTE: [char; 24] = [
    '\u{80}', '\u{81}', '\u{82}', '\u{83}', '\u{84}', '\u{86}', '\u{87}', '\u{88}', '\u{89}',
    '\u{8a}', '\u{8b}', '\u{8c}', '\u{8d}', '\u{8e}', '\u{8f}', '\u{90}', '\u{91}', '\u{92}',
    '\u{93}', '\u{94}', '\u{95}', '\u{96}', '\u{97}', '\u{98}',
];

/// Three-byte sentinels from the private-use area, which holds no whitespace.
const SENTINELS_THREE_BYTE: [char; 24] = [
    '\u{e000}', '\u{e001}', '\u{e002}', '\u{e003}', '\u{e004}', '\u{e005}', '\u{e006}', '\u{e007}',
    '\u{e008}', '\u{e009}', '\u{e00a}', '\u{e00b}', '\u{e00c}', '\u{e00d}', '\u{e00e}', '\u{e00f}',
    '\u{e010}', '\u{e011}', '\u{e012}', '\u{e013}', '\u{e014}', '\u{e015}', '\u{e016}', '\u{e017}',
];

/// Four-byte sentinels from the supplementary private-use area.
const SENTINELS_FOUR_BYTE: [char; 24] = [
    '\u{f0000}',
    '\u{f0001}',
    '\u{f0002}',
    '\u{f0003}',
    '\u{f0004}',
    '\u{f0005}',
    '\u{f0006}',
    '\u{f0007}',
    '\u{f0008}',
    '\u{f0009}',
    '\u{f000a}',
    '\u{f000b}',
    '\u{f000c}',
    '\u{f000d}',
    '\u{f000e}',
    '\u{f000f}',
    '\u{f0010}',
    '\u{f0011}',
    '\u{f0012}',
    '\u{f0013}',
    '\u{f0014}',
    '\u{f0015}',
    '\u{f0016}',
    '\u{f0017}',
];

/// A paragraph rendered in both forms the clause scan needs.
pub(super) struct ClauseRender {
    /// The paragraph as the export will emit it, with real markers.
    pub(super) rendered: String,
    /// The paragraph with every reference masked, byte-identical in length to
    /// `rendered`, used to decide the clause boundary.
    pub(super) masked: String,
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
        let markers = raw_markers
            .into_iter()
            .zip(positions)
            .map(|(marker, position)| (position, marker.marker))
            .collect();
        let masked_nodes = mask_references(nodes);
        let masked = collapse_whitespace(&render_inline_export(&masked_nodes)?);
        Ok(Self {
            rendered,
            masked,
            markers,
        })
    }

    /// Return the markers whose position in the collapsed rendering precedes
    /// `end`.
    ///
    /// `end` is a byte offset into the trimmed masked rendering; masking
    /// preserves byte length, so the same offset addresses the rendered text.
    /// A marker at or after the boundary sits in the prose the caller keeps
    /// verbatim, so it is not repeated. Every marker that precedes the boundary
    /// is returned, so a label written twice stays twice.
    ///
    /// Position, not presence, decides membership, and each position is the
    /// offset reported by the renderer. Searching for masked marker text would
    /// match prose that happens to spell that text; the sentinel tables are
    /// finite as well, so two references far enough apart reuse characters.
    /// Neither can affect a position taken from the renderer.
    pub(super) fn markers_before(&self, end: usize) -> Vec<String> {
        self.markers
            .iter()
            .filter(|(position, _)| *position < end)
            .map(|(_, marker)| marker.clone())
            .collect()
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

/// Return the sentinel character for reference `index` at UTF-8 length `width`.
///
/// The result always encodes to `width` bytes and is never whitespace, which is
/// what keeps the masked rendering byte-identical to the real one.
fn sentinel_char(index: usize, width: usize) -> char {
    let table: &[char] = match width {
        1 => &SENTINELS_ONE_BYTE,
        2 => &SENTINELS_TWO_BYTE,
        3 => &SENTINELS_THREE_BYTE,
        _ => &SENTINELS_FOUR_BYTE,
    };
    // `checked_rem` rather than `%`: the lint suite forbids the remainder
    // operator outright. A table is never empty, so this cannot fail.
    let offset = u32::try_from(index)
        .unwrap_or(0)
        .checked_rem(u32::try_from(table.len()).unwrap_or(1))
        .unwrap_or(0);
    table
        .get(usize::try_from(offset).unwrap_or(0))
        .copied()
        .unwrap_or('\u{e000}')
}

/// Return the marker a reference renders as once its label is masked.
///
/// Whitespace is kept inside the label and the marker is collapsed *with* its
/// brackets, since [`collapse_whitespace`] splits on both sides of the brackets
/// and so cannot touch them. The result has the same collapsed byte length as
/// the real marker, which keeps the masked rendering aligned with the rendered
/// one so a boundary measured in either addresses the same bytes.
fn masked_marker(label: &str, index: usize) -> String {
    let masked: String = label
        .chars()
        .map(|character| {
            if character.is_whitespace() {
                character
            } else {
                sentinel_char(index, character.len_utf8())
            }
        })
        .collect();
    collapse_whitespace(&format!("[^{masked}]"))
}

/// Clone `nodes`, replacing each reference with a sentinel-masked marker.
///
/// A `Text` node renders literally in export mode, so the replacement carries
/// through the shared renderer with no escaping. Whitespace is kept so both
/// renderings collapse identically; every other character becomes a sentinel of
/// equal UTF-8 length, so the byte offsets stay equal.
fn mask_references(nodes: &[Node]) -> Vec<Node> {
    let mut index = 0;
    mask_with_sentinels(nodes, &mut index)
}

/// Replace references in `nodes`, numbering them from `index`.
///
/// The replacement value comes from [`masked_marker`], the same helper the
/// masked rendering builds with, so a replacement can never drift from the
/// layout the renderer reported positions for.
fn mask_with_sentinels(nodes: &[Node], index: &mut usize) -> Vec<Node> {
    nodes
        .iter()
        .map(|node| match node {
            Node::FootnoteReference(reference) => {
                let label = reference
                    .label
                    .as_deref()
                    .unwrap_or(reference.identifier.as_str());
                let value = masked_marker(label, *index);
                *index += 1;
                Node::Text(markdown::mdast::Text {
                    value,
                    position: None,
                })
            }
            other => mask_container(other, index),
        })
        .collect()
}

/// Rebuild an inline container with its own references masked.
///
/// Containers keep their shape so emphasis and link delimiters survive, which
/// keeps the masked rendering's clause boundary comparable to the real one.
fn mask_container(node: &Node, index: &mut usize) -> Node {
    let mut masked = node.clone();
    for_each_child_mut(&mut masked, &mut |children| {
        *children = mask_with_sentinels(children, index);
    });
    masked
}

/// Apply `visit` to the inline children of a container, if it has any.
fn for_each_child_mut(node: &mut Node, visit: &mut impl FnMut(&mut Vec<Node>)) {
    match node {
        Node::Paragraph(value) => visit(&mut value.children),
        Node::Heading(value) => visit(&mut value.children),
        Node::Emphasis(value) => visit(&mut value.children),
        Node::Strong(value) => visit(&mut value.children),
        Node::Delete(value) => visit(&mut value.children),
        Node::Link(value) => visit(&mut value.children),
        Node::LinkReference(value) => visit(&mut value.children),
        _ => {}
    }
}
