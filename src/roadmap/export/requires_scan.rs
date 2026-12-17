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
//! other. Each reference gets sentinels from its own slice of a private-use
//! block, so membership in the clause is read off the sentinel present in the
//! prefix rather than guessed from label text. A label that is whitespace-only,
//! multi-byte (`é`), or repeated therefore cannot duplicate a marker, swallow
//! one, or shift the prose boundary.

use markdown::mdast::Node;

use super::{super::render::inline::render_inline_export, text::collapse_whitespace};
use crate::error::Result;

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
/// Each class holds enough distinct characters for realistic paragraphs; a
/// paragraph with more references than a class holds would reuse sentinels,
/// which can only ever duplicate a citation, never drop one.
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
    /// Each reference's sentinels paired with its real marker.
    markers: Vec<(Vec<char>, String)>,
}

impl ClauseRender {
    /// Render a paragraph for clause scanning.
    pub(super) fn new(nodes: &[Node]) -> Result<Self> {
        let rendered = collapse_whitespace(&render_inline_export(nodes)?);
        let masked_nodes = mask_references(nodes);
        let masked = collapse_whitespace(&render_inline_export(&masked_nodes)?);
        let markers = collect_sentinels(nodes);
        Ok(Self {
            rendered,
            masked,
            markers,
        })
    }

    /// Return the markers whose masked position precedes `end`.
    ///
    /// `end` is a byte offset into [`Self::trimmed_masked`]; masking preserves
    /// byte length, so the same offset addresses the rendered text. A marker at
    /// or after the boundary sits in the prose the caller keeps verbatim, so it
    /// is not repeated. Every marker that precedes the boundary is returned, so
    /// a label written twice stays twice.
    ///
    /// Position, not presence, decides membership. The sentinel tables are
    /// finite, so two references far enough apart reuse a character; testing
    /// "does the prefix contain this sentinel" would then admit a marker that
    /// sits *after* the boundary merely because an earlier one matched. The
    /// markers are rendered in document order, so each is located by scanning
    /// forward from the previous one, which makes reuse harmless.
    pub(super) fn markers_before(&self, end: usize) -> Vec<String> {
        let trimmed = self.trimmed_masked();
        let mut cursor = 0;
        let mut kept = Vec::new();
        for (sentinels, marker) in &self.markers {
            // A real reference always has a non-whitespace label character, so
            // an empty sentinel list cannot name a position; skip it rather
            // than guess.
            let Some(first) = sentinels.first() else {
                continue;
            };
            let Some(offset) = find_from(trimmed, *first, cursor) else {
                continue;
            };
            cursor = offset;
            if offset < end {
                kept.push(marker.clone());
            }
        }
        kept
    }

    /// Borrow the masked rendering with leading whitespace removed.
    ///
    /// The caller scans this string, so a clause boundary measured in it
    /// addresses the same bytes [`Self::markers_before`] inspects.
    pub(super) fn trimmed_masked(&self) -> &str { self.masked.trim_start() }
}

/// Return the byte offset of `needle` in `haystack` at or after `from`.
///
/// A separate helper keeps [`ClauseRender::markers_before`] readable; the
/// search is a plain forward scan because the markers appear in document
/// order and each is at or after the previous one.
fn find_from(haystack: &str, needle: char, from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .find(needle)
        .map(|offset| from + offset)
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

/// Return each reference's real marker and the sentinels it uses.
fn collect_sentinels(nodes: &[Node]) -> Vec<(Vec<char>, String)> {
    let mut markers = Vec::new();
    let mut index = 0;
    collect_sentinels_into(nodes, &mut index, &mut markers);
    markers
}

/// Walk `nodes`, recording each reference's marker and sentinels.
fn collect_sentinels_into(
    nodes: &[Node],
    index: &mut usize,
    markers: &mut Vec<(Vec<char>, String)>,
) {
    for node in nodes {
        if let Node::FootnoteReference(reference) = node {
            let label = reference
                .label
                .as_deref()
                .unwrap_or(reference.identifier.as_str());
            let sentinels = label
                .chars()
                .filter(|character| !character.is_whitespace())
                .map(|character| sentinel_char(*index, character.len_utf8()))
                .collect();
            markers.push((sentinels, format!("[^{label}]")));
            *index += 1;
        } else if let Some(children) = super::requires::node_children(node) {
            collect_sentinels_into(children, index, markers);
        }
    }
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
fn mask_with_sentinels(nodes: &[Node], index: &mut usize) -> Vec<Node> {
    nodes
        .iter()
        .map(|node| match node {
            Node::FootnoteReference(reference) => {
                let label = reference
                    .label
                    .as_deref()
                    .unwrap_or(reference.identifier.as_str());
                let masked: String = label
                    .chars()
                    .map(|character| {
                        if character.is_whitespace() {
                            character
                        } else {
                            sentinel_char(*index, character.len_utf8())
                        }
                    })
                    .collect();
                *index += 1;
                Node::Text(markdown::mdast::Text {
                    value: format!("[^{masked}]"),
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
