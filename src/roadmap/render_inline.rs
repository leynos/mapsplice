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

/// One contiguous run of rendered inline text and whether the dependency
/// collector scans the characters that produced it.
///
/// Delimiters (`*`, `**`, `~~`, `[`, `](destination)`) and code-span text are
/// rendered but never scanned, so [`scanned`](Self::scanned) is false for them.
/// Text-node characters and hard-break whitespace are scanned, so it is true.
///
/// A segment carries two distinct facts. [`scanned`](Self::scanned) answers
/// whether a clause token may be recognized inside these bytes. [`grouped`](Self::grouped)
/// answers whether they stay inside the surrounding collector run. They differ
/// for a footnote reference: it is citation text, so no token may be read from
/// its label, yet the collector visits it as part of the same text run and
/// substitutes whitespace for it, so a `Requires` keyword before it still shares
/// a group with the anchors after it.
pub(in crate::roadmap) struct RenderSegment {
    /// Opening or closing edge of a Markdown formatting node, when present.
    pub(crate) edge: Option<FormattingEdge>,
    /// The rendered characters.
    pub(crate) text: String,
    /// Whether the dependency collector scans these characters as clause text.
    pub(crate) scanned: bool,
    /// Whether these characters continue the surrounding collector group.
    pub(crate) grouped: bool,
}

/// Direction of a wrapper emitted by the inline renderer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::roadmap) enum FormattingEdge {
    /// Opening marker before the child segments.
    Open,
    /// Closing marker after the child segments.
    Close,
}

impl RenderSegment {
    /// A run the collector does not scan and that ends its current group.
    pub(crate) fn masked(text: impl Into<String>) -> Self {
        Self {
            edge: None,
            text: text.into(),
            scanned: false,
            grouped: false,
        }
    }

    /// A run the collector does not scan but keeps inside its current group.
    ///
    /// Used for citation text such as a footnote marker: the collector folds it
    /// into the surrounding run as whitespace, so it must not split the group,
    /// but it is not dependency text, so no token may be recognized in it.
    pub(crate) fn masked_continuous(text: impl Into<String>) -> Self {
        Self {
            edge: None,
            text: text.into(),
            scanned: false,
            grouped: true,
        }
    }

    /// A run the collector scans.
    fn scanned(text: impl Into<String>) -> Self {
        Self {
            edge: None,
            text: text.into(),
            scanned: true,
            grouped: true,
        }
    }
}

/// Render inline Markdown nodes into a single canonical Markdown string.
pub(super) fn render_inline(nodes: &[Node]) -> RoadmapResult<String> {
    render_inline_nodes(nodes, InlineMode::Markdown(None))
        .map(|segments| concat_segments(&segments))
}

/// Keep source spelling for citations such as `[^A&amp;B]` when available.
pub(super) fn render_inline_in(nodes: &[Node], source: Option<&str>) -> RoadmapResult<String> {
    let Some(markdown) = source else {
        return render_inline(nodes);
    };
    render_inline_nodes(nodes, InlineMode::Markdown(Some(markdown)))
        .map(|segments| concat_segments(&segments))
}

/// Render inline nodes for export, replacing hard breaks with whitespace.
///
/// Plain text is emitted literally. The export is machine-readable data, not
/// Markdown source, so it must not carry the backslash escapes that
/// [`render_inline`] needs to keep a rewritten roadmap reparsable.
pub(crate) fn render_inline_export(nodes: &[Node]) -> RoadmapResult<String> {
    render_inline_nodes(nodes, InlineMode::Export).map(|segments| concat_segments(&segments))
}

/// Render inline nodes for export, tagging each run with whether the collector
/// scans it.
///
/// Export classification uses the tags to reject a clause token whose spelling
/// appears only inside a code span, even when identical characters elsewhere in
/// the paragraph would satisfy a plain substring test.
pub(in crate::roadmap) fn render_inline_export_segments(
    nodes: &[Node],
) -> RoadmapResult<Vec<RenderSegment>> {
    render_inline_nodes(nodes, InlineMode::Export)
}

/// Concatenate rendered segments into one string.
fn concat_segments(segments: &[RenderSegment]) -> String {
    segments
        .iter()
        .map(|segment| segment.text.as_str())
        .collect()
}

/// Render a sequence of inline nodes in one mode.
fn render_inline_nodes(nodes: &[Node], mode: InlineMode<'_>) -> RoadmapResult<Vec<RenderSegment>> {
    nodes
        .iter()
        .map(|node| render_inline_node(node, mode))
        .collect::<RoadmapResult<Vec<_>>>()
        .map(|groups| groups.into_iter().flatten().collect())
}

/// Render one supported inline Markdown node.
fn render_inline_node(node: &Node, mode: InlineMode<'_>) -> RoadmapResult<Vec<RenderSegment>> {
    match node {
        Node::Text(text) => Ok(vec![RenderSegment::scanned(match mode {
            InlineMode::Markdown(_) => escape_markdown(&text.value),
            InlineMode::Export => text.value.clone(),
        })]),
        Node::Emphasis(emphasis) => render_wrapped("*", &emphasis.children, mode),
        Node::Strong(strong) => render_wrapped("**", &strong.children, mode),
        Node::Delete(delete) => render_wrapped("~~", &delete.children, mode),
        Node::InlineCode(code) => Ok(vec![RenderSegment::masked(format!("`{}`", code.value))]),
        // A hard break becomes whitespace the collector scans, so a clause that
        // wraps across it is still one token.
        Node::Break(_) if mode == InlineMode::Export => Ok(vec![RenderSegment::scanned(" ")]),
        Node::Break(_) => Ok(vec![RenderSegment::masked("\\\n")]),
        Node::Image(image) if matches!(mode, InlineMode::Markdown(_)) => {
            let mut rendered = String::new();
            render_image_into(image, &mut rendered);
            Ok(vec![RenderSegment::masked(rendered)])
        }
        Node::Link(link) => render_link(link, mode),
        // The collector replaces a footnote reference with whitespace, so its
        // rendered `[^label]` marker is citation text, not scannable dependency
        // text. Mask it so classification never reads a document number out of
        // a footnote label (`RFC-0002[^RFC-0003]`), matching the collector.
        // Keep it in the surrounding group, though: the collector folds the
        // reference into the run as one space, so `Requires 1.1.2[^note], 1.1.3.`
        // is a single group and the anchor after the citation still belongs to
        // the clause. A plain mask would split the run and export `1.1.3` as
        // stray prose.
        Node::FootnoteReference(reference) => Ok(vec![RenderSegment::masked_continuous(
            render_footnote_reference(reference, mode),
        )]),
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

/// Render children between matching delimiters, such as the `**` of strong emphasis.
fn render_wrapped(
    marker: &str,
    children: &[Node],
    mode: InlineMode<'_>,
) -> RoadmapResult<Vec<RenderSegment>> {
    let mut segments = vec![RenderSegment {
        edge: Some(FormattingEdge::Open),
        ..RenderSegment::masked(marker)
    }];
    segments.extend(render_inline_children(children, mode)?);
    segments.push(RenderSegment {
        edge: Some(FormattingEdge::Close),
        ..RenderSegment::masked(marker)
    });
    Ok(segments)
}

/// Render an inline link with its optional quoted title.
fn render_link(link: &Link, mode: InlineMode<'_>) -> RoadmapResult<Vec<RenderSegment>> {
    let Link {
        children,
        url,
        title,
        ..
    } = link;
    let suffix = title
        .as_ref()
        .map_or_else(String::new, |link_title| format!(" \"{link_title}\""));
    let mut segments = vec![RenderSegment::masked("[")];
    segments.extend(render_inline_children(children, mode)?);
    segments.push(RenderSegment::masked(format!("]({url}{suffix})")));
    Ok(segments)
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

/// Render the children of a supported inline container in the same mode.
fn render_inline_children(
    nodes: &[Node],
    mode: InlineMode<'_>,
) -> RoadmapResult<Vec<RenderSegment>> {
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

/// Render inline Markdown while collapsing source whitespace to one space.
pub(in crate::roadmap) fn render_text(nodes: &[Node]) -> RoadmapResult<String> {
    render_inline_export(nodes).map(|rendered| collapse_whitespace(&rendered))
}

/// Collapse every whitespace run and trim both ends.
pub(in crate::roadmap) fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}
