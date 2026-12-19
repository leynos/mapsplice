//! Inline rendering, whitespace normalization, and label recognition.

use markdown::mdast::{Node, Paragraph};

use super::super::render::inline::{
    RenderSegment,
    render_inline_export,
    render_inline_export_segments,
};
use crate::roadmap::error::RoadmapResult;

/// Render inline Markdown while collapsing source whitespace to one space.
pub(super) fn render_text(nodes: &[Node]) -> RoadmapResult<String> {
    render_inline_export(nodes).map(|rendered| collapse_whitespace(&rendered))
}

/// Render inline Markdown for export, collapsing whitespace and tagging each
/// byte run with whether the dependency collector scans it.
///
/// Used to decide whether a clause token is real: a token whose rendered bytes
/// fall inside an unscanned run (a code span, emphasis delimiter, or link
/// destination) is not a dependency, even when the same characters appear in
/// scanned text elsewhere in the paragraph.
pub(super) fn render_text_segments(nodes: &[Node]) -> RoadmapResult<Vec<RenderSegment>> {
    render_inline_export_segments(nodes)
}

/// Render a paragraph as a labelled or unlabelled export entry.
pub(super) fn paragraph_entry(paragraph: &Paragraph) -> RoadmapResult<(Option<String>, String)> {
    if let Some((label, remainder)) = split_label(&paragraph.children)? {
        return Ok((Some(label), render_text(&remainder)?));
    }
    Ok((None, render_text(&paragraph.children)?))
}

/// Split already-rendered paragraph text into its optional label and body.
///
/// This mirrors [`paragraph_entry`] for text that arrives as a rendered
/// string rather than as inline nodes, such as prose recovered after a
/// dependency clause. For example, `Success: keep this.` becomes
/// `(Some("Success"), "keep this.")`.
///
/// `strong_label` records whether the prose opens with a real `Strong` node
/// (provenance the caller derives from the source mask). A leading
/// `**LABEL:**` is only treated as a label when it is real; escaped source
/// such as `\*\*Success:\*\*` renders identically but is literal text, so it
/// stays unlabelled, matching the node-aware [`split_label`].
pub(super) fn entry_from_rendered(rendered: &str, strong_label: bool) -> (Option<String>, String) {
    if strong_label && let Some((label, remainder)) = split_strong_rendered_label(rendered) {
        return (Some(label), remainder);
    }
    let Some((label, remainder)) = rendered.split_once(':') else {
        return (None, rendered.to_owned());
    };
    let normalized = collapse_whitespace(label);
    if !is_label(&normalized) {
        return (None, rendered.to_owned());
    }
    (
        Some(normalized.trim().to_owned()),
        collapse_whitespace(remainder),
    )
}

/// Split a rendered strong label, such as `**Success:** keep this.`.
///
/// Only called once the caller has confirmed, from the source mask, that the
/// leading `**` is a real emphasis delimiter rather than escaped literal text.
/// The colon must sit inside the delimiters, matching the node-aware
/// [`split_label`], which requires the strong node's own text to end with `:`.
fn split_strong_rendered_label(rendered: &str) -> Option<(String, String)> {
    let inner = rendered.strip_prefix("**")?;
    let close = inner.find("**")?;
    let label_with_colon = inner.get(..close)?;
    let label = label_with_colon.strip_suffix(':')?;
    let normalized = collapse_whitespace(label);
    if !is_label(&normalized) {
        return None;
    }
    let remainder = inner.get(close + 2..)?;
    Some((normalized.trim().to_owned(), collapse_whitespace(remainder)))
}

/// Split a leading plain or strong label from inline nodes.
fn split_label(nodes: &[Node]) -> RoadmapResult<Option<(String, Vec<Node>)>> {
    let Some(first) = nodes.first() else {
        return Ok(None);
    };
    match first {
        Node::Text(_) | Node::Break(_) => Ok(split_plain_label(nodes)),
        Node::Strong(strong) => {
            let rendered_label = render_text(&strong.children)?;
            let Some(label) = rendered_label.strip_suffix(':') else {
                return Ok(None);
            };
            if !is_label(label) {
                return Ok(None);
            }
            Ok(Some((
                label.trim().to_owned(),
                nodes.get(1..).unwrap_or_default().to_vec(),
            )))
        }
        _ => Ok(None),
    }
}

/// Split a plain label that may span a soft or hard line break.
///
/// Markdown keeps a soft line ending inside one text node but represents a
/// hard break as a separate node, so the label is read from the leading run of
/// text and break nodes rather than from the first node alone. Whitespace is
/// normalized before the label is validated, which makes a wrapped or
/// space-padded label export identically to its single-line form.
fn split_plain_label(nodes: &[Node]) -> Option<(String, Vec<Node>)> {
    let run_end = nodes
        .iter()
        .position(|node| !matches!(node, Node::Text(_) | Node::Break(_)))
        .unwrap_or(nodes.len());
    let run = nodes.get(..run_end)?;
    let flattened = flatten_text_run(run)?;
    let (label, _) = flattened.split_once(':')?;
    let normalized = collapse_whitespace(label);
    if !is_label(&normalized) {
        return None;
    }
    let (colon_index, local_offset) = locate_colon(run, label.len())?;
    let mut remainder = Vec::new();
    if let Some(Node::Text(node)) = run.get(colon_index) {
        let mut remainder_text = node.clone();
        node.value
            .get(local_offset + 1..)
            .unwrap_or_default()
            .clone_into(&mut remainder_text.value);
        remainder.push(Node::Text(remainder_text));
    }
    remainder.extend_from_slice(run.get(colon_index + 1..).unwrap_or_default());
    remainder.extend_from_slice(nodes.get(run_end..).unwrap_or_default());
    Some((normalized, remainder))
}

/// Flatten a run of text and break nodes, rendering each break as a space.
fn flatten_text_run(nodes: &[Node]) -> Option<String> {
    let mut flattened = String::new();
    for node in nodes {
        match node {
            Node::Text(text) => flattened.push_str(&text.value),
            Node::Break(_) => flattened.push(' '),
            _ => return None,
        }
    }
    Some(flattened)
}

/// Find the node and local byte offset that hold the colon.
fn locate_colon(nodes: &[Node], colon_offset: usize) -> Option<(usize, usize)> {
    let mut consumed = 0;
    for (index, node) in nodes.iter().enumerate() {
        let length = match node {
            Node::Text(text) => text.value.len(),
            Node::Break(_) => 1,
            _ => return None,
        };
        if colon_offset < consumed + length {
            return Some((index, colon_offset - consumed));
        }
        consumed += length;
    }
    None
}

/// Return whether a phrase is a supported short label.
fn is_label(label: &str) -> bool {
    let normalized = label.trim();
    !normalized.is_empty()
        && normalized.chars().all(|character| {
            character.is_ascii_alphabetic() || character == ' ' || character == '-'
        })
}

/// Collapse every whitespace run and trim both ends.
pub(super) fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}
