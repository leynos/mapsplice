//! Inline Markdown rendering and mdast names for diagnostics.

use markdown::mdast::{FootnoteReference, Link, Node};

use super::text::escape_markdown;
use crate::{
    error::{MapspliceError, Result},
    roadmap::source_location::source_location,
};

/// Rendering context that decides how plain text and breaks are emitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InlineMode {
    /// Re-render canonical Markdown for a rewritten roadmap.
    Markdown,
    /// Emit literal content for the machine-readable export.
    Export,
}

/// Render inline Markdown nodes into a single canonical Markdown string.
pub(super) fn render_inline(nodes: &[Node]) -> Result<String> {
    render_inline_nodes(nodes, InlineMode::Markdown)
}

/// Render inline nodes for export, replacing hard breaks with whitespace.
///
/// Plain text is emitted literally. The export is machine-readable data, not
/// Markdown source, so it must not carry the backslash escapes that
/// [`render_inline`] needs to keep a rewritten roadmap reparsable.
pub(crate) fn render_inline_export(nodes: &[Node]) -> Result<String> {
    render_inline_nodes(nodes, InlineMode::Export)
}

/// Render a sequence of inline nodes in one mode.
fn render_inline_nodes(nodes: &[Node], mode: InlineMode) -> Result<String> {
    nodes
        .iter()
        .map(|node| render_inline_node(node, mode))
        .collect::<Result<Vec<_>>>()
        .map(|parts| parts.concat())
}

/// Render one supported inline Markdown node.
fn render_inline_node(node: &Node, mode: InlineMode) -> Result<String> {
    match node {
        Node::Text(text) => Ok(match mode {
            InlineMode::Markdown => escape_markdown(&text.value),
            InlineMode::Export => text.value.clone(),
        }),
        Node::Emphasis(emphasis) => render_wrapped("*", &emphasis.children, mode),
        Node::Strong(strong) => render_wrapped("**", &strong.children, mode),
        Node::Delete(delete) => render_wrapped("~~", &delete.children, mode),
        Node::InlineCode(code) => Ok(format!("`{}`", code.value)),
        Node::Break(_) if mode == InlineMode::Export => Ok(" ".to_owned()),
        Node::Break(_) => Ok("\\\n".to_owned()),
        Node::Link(link) => render_link(link, mode),
        Node::FootnoteReference(reference) => Ok(render_footnote_reference(reference, mode)),
        other => Err(unsupported_inline_node(other)),
    }
}

/// Render a GFM footnote reference as the visible `[^label]` marker it stands
/// for.
///
/// A reference is citation text, not structure: the roadmap model neither
/// renumbers it nor resolves it, so both modes keep the marker itself. The two
/// modes differ in which spelling they keep.
///
/// Export emits the decoded `label` unescaped, because the exported value is
/// data for a reader, not source that must reparse.
///
/// Canonical Markdown needs a spelling that reparses as the same citation, and
/// the two mdast fields each carry half of it. `label` keeps the author's case
/// but decodes character references, while `identifier` keeps the raw reference
/// spelling — which footnote matching compares — but is case-folded. The marker
/// therefore uses `label` when it differs from the identifier only by case,
/// and the identifier otherwise. That keeps `[^Background]` as written while
/// ensuring an entity-bearing `[^a&amp;b]` still matches its definition instead
/// of collapsing to the disconnected `[^a&b]`; only characters that would end
/// or corrupt the marker are escaped.
fn render_footnote_reference(reference: &FootnoteReference, mode: InlineMode) -> String {
    match mode {
        InlineMode::Markdown => {
            format!(
                "[^{}]",
                escape_footnote_label(&markdown_marker_label(reference))
            )
        }
        InlineMode::Export => {
            let label = reference
                .label
                .as_deref()
                .unwrap_or(reference.identifier.as_str());
            format!("[^{label}]")
        }
    }
}

/// Choose the label spelling that survives a Markdown round trip.
///
/// `label` keeps the author's case but decodes character references, and
/// `identifier` keeps the reference spelling but is case-folded. When the two
/// agree apart from case, the label is the more faithful spelling; otherwise a
/// character reference decoded differently and only the identifier still
/// matches the definition.
fn markdown_marker_label(reference: &FootnoteReference) -> String {
    match reference.label.as_deref() {
        Some(label) if label.eq_ignore_ascii_case(reference.identifier.as_str()) => {
            label.to_owned()
        }
        _ => reference.identifier.clone(),
    }
}

/// Escape the label characters that would end or corrupt a footnote marker.
///
/// GFM ends a label at an unescaped `]` and rejects an unescaped `[` inside
/// one, and a backslash is itself the escape character, so all three need the
/// prefix. Numeric labels such as `1` are unaffected.
pub(super) fn escape_footnote_label(label: &str) -> String {
    let mut escaped = String::with_capacity(label.len());
    for character in label.chars() {
        if matches!(character, '\\' | '[' | ']') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// Render children between matching delimiters, such as the `**` of strong emphasis.
fn render_wrapped(marker: &str, children: &[Node], mode: InlineMode) -> Result<String> {
    let inner = render_inline_children(children, mode)?;
    Ok(format!("{marker}{inner}{marker}"))
}

/// Render an inline link with its optional quoted title.
fn render_link(link: &Link, mode: InlineMode) -> Result<String> {
    let Link {
        children,
        url,
        title,
        ..
    } = link;
    let suffix = title
        .as_ref()
        .map_or_else(String::new, |link_title| format!(" \"{link_title}\""));
    let label = render_inline_children(children, mode)?;
    Ok(format!("[{label}]({url}{suffix})"))
}

/// Build the located diagnostic for an inline node the renderer does not support.
fn unsupported_inline_node(node: &Node) -> MapspliceError {
    MapspliceError::InvalidRoadmap {
        message: format!(
            "unsupported inline node `{}` in rendered roadmap",
            node_name(node)
        ),
        location: node.position().map(source_location),
    }
}

/// Render the children of a supported inline container in the same mode.
fn render_inline_children(nodes: &[Node], mode: InlineMode) -> Result<String> {
    render_inline_nodes(nodes, mode)
}

/// Return a stable mdast node name for renderer diagnostics.
pub(super) const fn node_name(node: &Node) -> &'static str {
    match node {
        Node::Root(_) => "root",
        Node::Blockquote(_) => "blockquote",
        Node::FootnoteDefinition(_) => "footnoteDefinition",
        Node::MdxJsxFlowElement(_) => "mdxJsxFlowElement",
        Node::List(_) => "list",
        Node::MdxjsEsm(_) => "mdxjsEsm",
        Node::Toml(_) => "toml",
        Node::Yaml(_) => "yaml",
        Node::Break(_) => "break",
        Node::InlineCode(_) => "inlineCode",
        Node::InlineMath(_) => "inlineMath",
        Node::Delete(_) => "delete",
        Node::Emphasis(_) => "emphasis",
        Node::MdxTextExpression(_) => "mdxTextExpression",
        Node::FootnoteReference(_) => "footnoteReference",
        Node::Html(_) => "html",
        Node::Image(_) => "image",
        Node::ImageReference(_) => "imageReference",
        Node::MdxJsxTextElement(_) => "mdxJsxTextElement",
        Node::Link(_) => "link",
        Node::LinkReference(_) => "linkReference",
        Node::Strong(_) => "strong",
        Node::Text(_) => "text",
        Node::Code(_) => "code",
        Node::Math(_) => "math",
        Node::MdxFlowExpression(_) => "mdxFlowExpression",
        Node::Heading(_) => "heading",
        Node::Table(_) => "table",
        Node::ThematicBreak(_) => "thematicBreak",
        Node::TableRow(_) => "tableRow",
        Node::TableCell(_) => "tableCell",
        Node::ListItem(_) => "listItem",
        Node::Definition(_) => "definition",
        Node::Paragraph(_) => "paragraph",
    }
}
