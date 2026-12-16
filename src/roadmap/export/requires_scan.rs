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

/// Sentinel bases by UTF-8 length class: one byte, three bytes, four bytes.
///
/// Two-byte characters reuse the one-byte base region's upper half, which is
/// still outside ordinary ASCII prose. Every base region is sizeable enough for
/// many references without leaving its class.
const SENTINEL_BASES: [u32; 3] = [0x01, 0xe000, 0x1_0000];

/// The first two-byte sentinel, kept clear of the one-byte block.
const TWO_BYTE_BASE: u32 = 0x0080;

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

    /// Return the markers whose sentinel appears before `end`.
    ///
    /// `end` is a byte offset into [`Self::trimmed_masked`]; masking preserves
    /// byte length, so the same offset addresses the rendered text. A marker at
    /// or after the boundary sits in the prose the caller keeps verbatim, so it
    /// is not repeated. Every marker whose sentinel precedes the boundary is
    /// returned, so a label written twice stays twice.
    pub(super) fn markers_before(&self, end: usize) -> Vec<String> {
        let prefix = self.trimmed_masked().get(..end).unwrap_or_default();
        self.markers
            .iter()
            .filter(|(sentinels, _)| sentinels.iter().any(|sentinel| prefix.contains(*sentinel)))
            .map(|(_, marker)| marker.clone())
            .collect()
    }

    /// Borrow the masked rendering with leading whitespace removed.
    ///
    /// The caller scans this string, so a clause boundary measured in it
    /// addresses the same bytes [`Self::markers_before`] inspects.
    pub(super) fn trimmed_masked(&self) -> &str { self.masked.trim_start() }
}

/// Return the sentinel character for reference `index` at UTF-8 length `width`.
///
/// The result always encodes to `width` bytes, which is what keeps the masked
/// rendering the same length as the real one.
fn sentinel_char(index: usize, width: usize) -> char {
    let (base, span) = match width {
        1 => (SENTINEL_BASES[0], 0x7f),
        2 => (TWO_BYTE_BASE, 0x7f),
        3 => (SENTINEL_BASES[1], 0x1000),
        _ => (SENTINEL_BASES[2], 0x10000),
    };
    // `checked_rem` rather than `%`: the lint suite forbids the remainder
    // operator outright. A span is never zero, so this cannot fail.
    let offset = u32::try_from(index)
        .unwrap_or(0)
        .checked_rem(span)
        .unwrap_or(0);
    char::from_u32(base.saturating_add(offset)).unwrap_or('\u{E000}')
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
