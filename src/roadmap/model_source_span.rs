//! Byte offsets locating one checklist item in its original source.

use markdown::mdast::{ListItem, Node, Paragraph};

/// Byte offsets locating one checklist item's marker and opening paragraph.
///
/// The completion command edits the original document text rather than the
/// rendered model, so it needs the exact bytes of the checkbox marker and the
/// title. The Markdown parser reports offsets in bytes while columns count
/// characters, so these spans stay byte offsets. `title_start` is the start of
/// the opening paragraph: the numbered prefix for a task or addendum sub-task,
/// or the first content byte for an unnumbered checkbox detail.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ItemSourceSpan {
    /// Offset of the list item's bullet marker.
    pub(crate) item_start: usize,
    /// Offset of the item's title text: its numbered prefix, or the first
    /// content byte of an unnumbered checkbox detail.
    pub(crate) title_start: usize,
    /// Offset just past the title's inline content.
    ///
    /// Closing emphasis, strong, and strikethrough markers follow this point,
    /// so a done suffix inserted here stays inside them. Constructs with
    /// literal content, such as inline code and links, end here instead, so
    /// the suffix follows them.
    pub(crate) title_content_end: usize,
    /// Offset just past the item's opening paragraph.
    pub(crate) paragraph_end: usize,
    /// Whether the title begins with a dotted roadmap number.
    ///
    /// Tasks and addendum sub-tasks carry a number, while an unnumbered
    /// checkbox detail begins directly with its text. Completion uses this to
    /// avoid reading the detail's first word separator as the end of a
    /// numbered prefix.
    pub(crate) has_numbered_prefix: bool,
}

impl ItemSourceSpan {
    /// Build the span for one checklist item and its opening paragraph.
    ///
    /// Returns `None` when the parser recorded no position for either node,
    /// when the title content has no end, or when the resulting byte span does
    /// not fit `source` or land on character boundaries.
    pub(crate) fn from_item(
        item: &ListItem,
        paragraph: &Paragraph,
        source: &str,
        has_numbered_prefix: bool,
    ) -> Option<Self> {
        let span = Self {
            item_start: item.position.as_ref()?.start.offset,
            title_start: paragraph.position.as_ref()?.start.offset,
            title_content_end: title_content_end(paragraph)?,
            paragraph_end: paragraph.position.as_ref()?.end.offset,
            has_numbered_prefix,
        };
        span.is_valid_in(source).then_some(span)
    }

    /// Return whether the span is ordered and lands on character boundaries.
    #[must_use]
    pub(crate) const fn is_valid_in(self, source: &str) -> bool {
        self.item_start <= self.title_start
            && self.title_start <= self.title_content_end
            && self.title_content_end <= self.paragraph_end
            && self.paragraph_end <= source.len()
            && source.is_char_boundary(self.item_start)
            && source.is_char_boundary(self.title_start)
            && source.is_char_boundary(self.title_content_end)
            && source.is_char_boundary(self.paragraph_end)
    }
}

/// Return the offset just past the title's inline content.
///
/// Closing emphasis, strong, and strikethrough markers are excluded so a done
/// suffix can be inserted inside them; any other construct ends the content,
/// so the suffix follows inline code or a link rather than changing it.
fn title_content_end(paragraph: &Paragraph) -> Option<usize> {
    paragraph
        .children
        .last()
        .and_then(inline_content_end)
        .or_else(|| {
            paragraph
                .position
                .as_ref()
                .map(|position| position.end.offset)
        })
}

/// Return the end of one inline node, descending through emphasis containers.
fn inline_content_end(node: &Node) -> Option<usize> {
    let end = node.position().map(|position| position.end.offset);
    let is_emphasis_container =
        matches!(node, Node::Strong(_) | Node::Emphasis(_) | Node::Delete(_));
    if !is_emphasis_container {
        return end;
    }
    node.children()
        .and_then(|children| children.last())
        .and_then(inline_content_end)
        .or(end)
}
