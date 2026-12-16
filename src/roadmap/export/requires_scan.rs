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
//! in the exported value. The paragraph is therefore rendered twice: as the
//! export will emit it, and with every label byte replaced by [`LABEL_MASK`].
//! The masked copy decides the clause boundary, and counting masked markers
//! before that boundary decides which references the clause holds. Both
//! renderings are byte-identical in length, because the mask replaces one byte
//! with one byte and never introduces or removes whitespace.

use markdown::mdast::Node;

use super::{super::render::inline::render_inline_export, text::collapse_whitespace};
use crate::error::Result;

/// The byte that stands in for a label byte during the masked scan.
///
/// It is a single-byte ASCII control character that no ordinary prose carries,
/// so a masked marker is unambiguous, and it is neither a digit nor whitespace:
/// a masked label can never start an anchor candidate, and masking never
/// changes how the text collapses.
const LABEL_MASK: u8 = 0x7f;

/// A paragraph rendered in both forms the clause scan needs.
pub(super) struct ClauseRender {
    /// The paragraph as the export will emit it, with real markers.
    pub(super) rendered: String,
    /// The same paragraph with every marker label masked, for anchor scanning.
    pub(super) masked: String,
    /// Every reference's real marker, in document order.
    markers: Vec<String>,
}

impl ClauseRender {
    /// Render a paragraph for clause scanning.
    ///
    /// Both renderings are whitespace-collapsed, so their byte offsets agree
    /// character for character: masking replaces each label byte with
    /// [`LABEL_MASK`], which preserves both the length and the whitespace.
    pub(super) fn new(nodes: &[Node]) -> Result<Self> {
        let rendered = collapse_whitespace(&render_inline_export(nodes)?);
        let masked_nodes = mask_references(nodes);
        let masked = collapse_whitespace(&render_inline_export(&masked_nodes)?);
        let markers = collect_markers(nodes);
        Ok(Self {
            rendered,
            masked,
            markers,
        })
    }

    /// Return the markers that begin before `end` in the trimmed rendering.
    ///
    /// `end` is a byte offset into [`Self::trimmed_masked`], the string the
    /// caller scans for anchors. A marker at or after the clause boundary sits
    /// in the prose, which the caller keeps verbatim, so it is not repeated
    /// here. Every marker before the boundary is returned, because a label
    /// written twice is two citations. When the two renderings disagree in
    /// length their offsets are not comparable, so every marker is kept:
    /// repeating a citation is a lesser fault than dropping one.
    pub(super) fn markers_before(&self, end: usize) -> Vec<String> {
        let offsets_agree = self.masked.len() == self.rendered.len();
        let prefix = self.trimmed_masked().get(..end).unwrap_or_default();
        let count = masked_marker_count(prefix);
        if offsets_agree {
            self.markers.iter().take(count).cloned().collect()
        } else {
            self.markers.clone()
        }
    }

    /// Borrow the masked rendering with leading whitespace removed.
    ///
    /// The caller scans this string, so a clause boundary measured in it
    /// addresses the same bytes [`Self::markers_before`] counts against.
    pub(super) fn trimmed_masked(&self) -> &str { self.masked.trim_start() }
}

/// Count masked marker starts in `text`.
///
/// A masked marker is `[^`, a label of mask or whitespace bytes, and `]`. No
/// ordinary prose holds the control byte, so this cannot mistake text outside a
/// marker for one. Allowing whitespace inside the label lets a label that
/// genuinely contains a space stay byte-aligned with its real rendering.
fn masked_marker_count(text: &str) -> usize {
    let mut count = 0;
    let mut remainder = text;
    while let Some(start) = remainder.find("[^") {
        let after_opener = remainder.get(start + 2..).unwrap_or_default();
        if let Some(end) = after_opener.find(']')
            && is_masked_label(after_opener.get(..end).unwrap_or_default())
        {
            count += 1;
        }
        // Advance past only the opener, never to the matching bracket. A
        // literal `[^` in prose (an escaped opener renders as those two bytes)
        // must not consume a real masked marker that follows it.
        remainder = after_opener;
    }
    count
}

/// Return whether a marker label consists only of mask and whitespace bytes.
///
/// Such a label can only come from masking, because ordinary prose does not
/// carry the control byte. Requiring a non-empty label also keeps a literal
/// empty marker from being counted.
fn is_masked_label(label: &str) -> bool {
    let mask = LABEL_MASK as char;
    !label.is_empty()
        && label
            .chars()
            .all(|character| character == mask || character.is_whitespace())
}

/// Clone `nodes`, replacing every reference with an inert, same-length marker.
///
/// A `Text` node renders literally in export mode, so the replacement carries
/// the masked marker through the shared renderer with no escaping and no extra
/// syntax.
fn mask_references(nodes: &[Node]) -> Vec<Node> {
    nodes
        .iter()
        .map(|node| match node {
            Node::FootnoteReference(reference) => {
                let label = reference
                    .label
                    .as_deref()
                    .unwrap_or(reference.identifier.as_str());
                // Whitespace must stay whitespace at the character level, not
                // just ASCII: `collapse_whitespace` uses `char::is_whitespace`,
                // so a non-breaking space (`U+00A0`) either side of a label
                // must collapse identically in both renderings. Replacing the
                // whole character with one mask character keeps the equality,
                // because a masked marker has the same character count and the
                // same whitespace positions. Every non-whitespace character
                // becomes the mask, so no masked label can look like an anchor.
                let masked_label: String = label
                    .chars()
                    .map(|character| {
                        if character.is_whitespace() {
                            character
                        } else {
                            char::from(LABEL_MASK)
                        }
                    })
                    .collect();
                Node::Text(markdown::mdast::Text {
                    value: format!("[^{masked_label}]"),
                    position: None,
                })
            }
            other => mask_reference_children(other),
        })
        .collect()
}

/// Rebuild an inline container with its own references masked.
///
/// Containers keep their shape, so emphasis and link delimiters survive and the
/// masked rendering stays offset-compatible with the real one. A leaf is cloned
/// unchanged.
fn mask_reference_children(node: &Node) -> Node {
    let mut masked = node.clone();
    for_each_child_mut(&mut masked, &mut |children| {
        *children = mask_references(children);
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

/// Collect every reference's real marker in document order.
fn collect_markers(nodes: &[Node]) -> Vec<String> {
    let mut markers = Vec::new();
    for node in nodes {
        if let Node::FootnoteReference(reference) = node {
            let label = reference
                .label
                .as_deref()
                .unwrap_or(reference.identifier.as_str());
            markers.push(format!("[^{label}]"));
        } else if let Some(children) = super::requires::node_children(node) {
            markers.extend(collect_markers(children));
        }
    }
    markers
}
