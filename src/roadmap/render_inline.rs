//! Inline Markdown rendering and mdast names for diagnostics.

use markdown::mdast::{FootnoteReference, Image, Link, Node};

use super::text::escape_markdown;
use crate::roadmap::{
    error::{RoadmapError, RoadmapResult},
    source_location::source_location,
};

/// Rendering context that decides how plain text and breaks are emitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum InlineMode<'source> {
    /// Re-render canonical Markdown for a rewritten roadmap.
    Markdown(Option<&'source str>),
    /// Emit literal content for the machine-readable export.
    Export,
}

/// Render inline Markdown nodes into a single canonical Markdown string.
pub(super) fn render_inline(nodes: &[Node]) -> RoadmapResult<String> {
    render_inline_nodes(nodes, InlineMode::Markdown(None))
}

/// Retain the original spelling of citations when their source is available.
///
/// For example, a parsed `[^A&amp;B]` keeps both its capitals and entity.
pub(super) fn render_inline_in(nodes: &[Node], source: Option<&str>) -> RoadmapResult<String> {
    match source {
        Some(_) => render_inline_nodes(nodes, InlineMode::Markdown(source)),
        None => render_inline(nodes),
    }
}

/// Render inline nodes for export, replacing hard breaks with whitespace.
///
/// Plain text is emitted literally. The export is machine-readable data, not
/// Markdown source, so it must not carry the backslash escapes that
/// [`render_inline`] needs to keep a rewritten roadmap reparsable.
pub(crate) fn render_inline_export(nodes: &[Node]) -> RoadmapResult<String> {
    render_inline_nodes(nodes, InlineMode::Export)
}

/// Render inline nodes for export, also reporting where each footnote marker
/// landed.
///
/// The offsets are byte positions in the returned text, in document order.
/// Recording them during rendering lets a caller select markers by position;
/// searching the rendered text for marker spelling could be fooled by prose
/// that happens to spell one.
pub(crate) fn render_inline_export_with_markers(
    nodes: &[Node],
) -> RoadmapResult<(String, Vec<FootnoteMarker>)> {
    let mut out = RenderOut::default();
    render_inline_nodes_into(nodes, InlineMode::Export, &mut out)?;
    Ok((out.text, out.markers))
}

/// A rendered footnote marker and the byte offset it occupies.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FootnoteMarker {
    /// Byte offset of the marker's opening `[` in the rendered text.
    pub(crate) offset: usize,
    /// The marker exactly as rendered, such as `[^note]`.
    pub(crate) marker: String,
}

/// Output accumulated while rendering a sequence of inline nodes.
#[derive(Default)]
struct RenderOut {
    /// The rendered text so far.
    text: String,
    /// Footnote markers in document order, with their offsets into `text`.
    markers: Vec<FootnoteMarker>,
}

/// Render a sequence of inline nodes in one mode.
fn render_inline_nodes(nodes: &[Node], mode: InlineMode<'_>) -> RoadmapResult<String> {
    let mut out = RenderOut::default();
    render_inline_nodes_into(nodes, mode, &mut out)?;
    Ok(out.text)
}

/// Append the rendering of each inline node to `out`.
fn render_inline_nodes_into(
    nodes: &[Node],
    mode: InlineMode<'_>,
    out: &mut RenderOut,
) -> RoadmapResult<()> {
    for node in nodes {
        render_inline_node_into(node, mode, out)?;
    }
    Ok(())
}

/// Append the rendering of one supported inline Markdown node to `out`.
fn render_inline_node_into(
    node: &Node,
    mode: InlineMode<'_>,
    out: &mut RenderOut,
) -> RoadmapResult<()> {
    match node {
        Node::Text(text) => match mode {
            InlineMode::Markdown(_) => out.text.push_str(&escape_markdown(&text.value)),
            InlineMode::Export => out.text.push_str(&text.value),
        },
        Node::Emphasis(emphasis) => render_wrapped_into("*", &emphasis.children, mode, out)?,
        Node::Strong(strong) => render_wrapped_into("**", &strong.children, mode, out)?,
        Node::Delete(delete) => render_wrapped_into("~~", &delete.children, mode, out)?,
        Node::InlineCode(code) => {
            out.text.push('`');
            out.text.push_str(&code.value);
            out.text.push('`');
        }
        Node::Break(_) if mode == InlineMode::Export => out.text.push(' '),
        Node::Break(_) => out.text.push_str("\\\n"),
        Node::Image(image) if matches!(mode, InlineMode::Markdown(_)) => {
            render_image_into(image, &mut out.text);
        }
        Node::Link(link) => render_link_into(link, mode, out)?,
        Node::FootnoteReference(reference) => {
            let offset = out.text.len();
            let marker = render_footnote_reference(reference, mode);
            out.text.push_str(&marker);
            out.markers.push(FootnoteMarker { offset, marker });
        }
        other => return Err(unsupported_inline_node(other)),
    }
    Ok(())
}

/// Render a GFM footnote reference as the visible `[^label]` marker it stands
/// for.
///
/// A reference is citation text, not structure: the roadmap model neither
/// renumbers it nor resolves it, so both modes keep the marker itself. The two
/// modes differ in which spelling they keep.
///
/// Export emits the decoded `label`, because the exported value is data for a
/// reader rather than source that must reparse. Markdown retains the source
/// marker verbatim, falling back to [`markdown_footnote_label`] for nodes
/// without an original source span.
fn render_footnote_reference(reference: &FootnoteReference, mode: InlineMode<'_>) -> String {
    match mode {
        InlineMode::Markdown(source) => {
            let original = source
                .zip(reference.position.as_ref())
                .and_then(|(text, position)| text.get(position.start.offset..position.end.offset));
            original.map_or_else(
                || {
                    let label =
                        markdown_footnote_label(&reference.identifier, reference.label.as_deref());
                    format!("[^{label}]")
                },
                str::to_owned,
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

/// Choose the footnote label spelling that survives a Markdown round trip.
///
/// The `markdown` crate keeps two spellings of a label. `identifier` is the raw
/// source slice, normalized and case-folded: it retains character references
/// (`a&amp;b`) and escapes (`a\]b`, `a\+b`), and it is exactly what footnote
/// matching compares, so it already reparses to the same citation. `label` is
/// the decoded value in the author's case: `a&amp;b` becomes `a&b`, which no
/// longer matches the definition, but `Background` keeps its capitals.
///
/// The chosen spelling is therefore `label` only when decoding it changed
/// nothing beyond case — the label, normalized the way the crate normalizes an
/// identifier, equals the identifier — because then it is the same source
/// characters with the author's spelling. Otherwise a character reference or
/// escape decoded differently, and only the identifier still matches. Both
/// results are valid source and are emitted verbatim; adding escapes would
/// double the ones the identifier already carries.
///
/// The comparison repeats the crate's own `to_lowercase().to_uppercase()`
/// normalization (followed by the lowercasing it applies when storing the
/// identifier), so a label such as `ß`, whose identifier is `ss`, is recognized
/// as the same citation and keeps its written form. It is not `const` because
/// case mapping is not.
pub(super) fn markdown_footnote_label<'label>(
    identifier: &'label str,
    label: Option<&'label str>,
) -> &'label str {
    match label {
        Some(written) if normalize_identifier_case(written) == identifier => written,
        _ => identifier,
    }
}

/// Normalize a label exactly as the `markdown` crate normalizes an identifier.
///
/// The crate stores a reference identifier as `slice.to_lowercase()`
/// `.to_uppercase().to_lowercase()`, so `ß` becomes `ss`; matching that here
/// lets the selector tell a case-only difference from a decoded entity.
fn normalize_identifier_case(label: &str) -> String {
    label.to_lowercase().to_uppercase().to_lowercase()
}

/// Render children between matching delimiters, such as the `**` of strong emphasis.
fn render_wrapped_into(
    marker: &str,
    children: &[Node],
    mode: InlineMode<'_>,
    out: &mut RenderOut,
) -> RoadmapResult<()> {
    out.text.push_str(marker);
    render_inline_nodes_into(children, mode, out)?;
    out.text.push_str(marker);
    Ok(())
}

/// Render an image with an angle-delimited destination, so spaces and
/// unbalanced parentheses in a URL cannot end the resource early.
fn render_image_into(image: &Image, out: &mut String) {
    out.push_str("![");
    push_image_field(&image.alt, out, |ch| ch.is_ascii_punctuation());
    out.push_str("](<");
    push_image_field(&image.url, out, |ch| matches!(ch, '<' | '>'));
    out.push('>');
    if let Some(title) = &image.title {
        out.push_str(" \"");
        push_image_field(title, out, |ch| ch == '"');
        out.push('"');
    }
    out.push(')');
}

/// Protect decoded text from a second round of entity and escape processing.
/// A line ending inside a field must not start a new block in a nested list.
/// GFM splits table cells before parsing images, so protect every pipe.
fn push_image_field(value: &str, out: &mut String, is_delimiter: impl Fn(char) -> bool) {
    for ch in value.chars() {
        match ch {
            '\n' => out.push_str("&#10;"),
            '\r' => out.push_str("&#13;"),
            _ => {
                if matches!(ch, '\\' | '&' | '|') || is_delimiter(ch) {
                    out.push('\\');
                }
                out.push(ch);
            }
        }
    }
}

/// Render an inline link with its optional quoted title.
fn render_link_into(link: &Link, mode: InlineMode<'_>, out: &mut RenderOut) -> RoadmapResult<()> {
    let Link {
        children,
        url,
        title,
        ..
    } = link;
    out.text.push('[');
    render_inline_nodes_into(children, mode, out)?;
    out.text.push_str("](");
    out.text.push_str(url);
    if let Some(link_title) = title {
        out.text.push_str(" \"");
        out.text.push_str(link_title);
        out.text.push('"');
    }
    out.text.push(')');
    Ok(())
}

/// Build the located diagnostic for an inline node the renderer does not support.
fn unsupported_inline_node(node: &Node) -> RoadmapError {
    RoadmapError::InvalidRoadmap {
        message: format!(
            "unsupported inline node `{}` in rendered roadmap",
            node_name(node)
        ),
        location: node.position().map(source_location),
    }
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

#[cfg(test)]
#[path = "render_image_tests.rs"]
mod image_tests;
