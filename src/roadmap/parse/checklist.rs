//! Shared checklist item head parsing for roadmap structures.

use markdown::mdast::{ListItem, Node, Paragraph};

use super::{ParseContext, SourceId};
use crate::roadmap::{
    error::{RoadmapError, RoadmapResult},
    model::ItemSourceSpan,
};

/// Validated opening paragraph and remaining blocks of a checklist item.
#[derive(Debug)]
pub(super) struct ChecklistItemHead<'item> {
    /// Checked state supplied by the Markdown checklist marker.
    pub(super) checked: Option<bool>,
    /// Opening paragraph containing the numbered roadmap item.
    pub(super) paragraph: &'item Paragraph,
    /// Blocks following the opening paragraph.
    pub(super) child_body: &'item [Node],
}

/// Roadmap item level used to choose checklist error messages.
#[derive(Clone, Copy)]
pub(super) enum ChecklistKind {
    /// A task directly beneath a step.
    Task,
    /// A sub-task nested beneath a task.
    SubTask,
}

impl ChecklistKind {
    /// Describe the required unordered checklist shape for this item level.
    const fn required_message(self) -> &'static str {
        match self {
            Self::Task => "roadmap task lists must be unordered checklist items",
            Self::SubTask => "roadmap sub-task lists must be unordered checklist items",
        }
    }

    /// Describe the required opening paragraph for this item level.
    const fn paragraph_message(self) -> &'static str {
        match self {
            Self::Task => "task list items must start with a paragraph",
            Self::SubTask => "sub-task list items must start with a paragraph",
        }
    }
}

/// Require a checklist marker and opening paragraph before parsing children.
pub(super) fn parse_checklist_item_head(
    item: &ListItem,
    kind: ChecklistKind,
) -> RoadmapResult<ChecklistItemHead<'_>> {
    if item.checked.is_none() {
        return Err(invalid_roadmap(kind.required_message()));
    }
    let first = item
        .children
        .first()
        .ok_or_else(|| invalid_roadmap(kind.paragraph_message()))?;
    let Node::Paragraph(paragraph) = first else {
        return Err(invalid_roadmap(kind.paragraph_message()));
    };
    Ok(ChecklistItemHead {
        checked: item.checked,
        paragraph,
        child_body: item.children.get(1..).unwrap_or(&[]),
    })
}

/// Capture the target-source span for one checklist item's marker and title.
///
/// The completion command edits the original document text instead of
/// rendering the model, so it needs the offsets the Markdown parser reported.
/// The title starts at the opening paragraph, after the checkbox, and ends
/// before any nested blocks, so the span covers exactly the text a done suffix
/// belongs in. Fragment items return `None`: their content is new and has no
/// position in the target source.
pub(super) fn item_source_span(
    item: &ListItem,
    paragraph: &Paragraph,
    context: ParseContext<'_>,
) -> Option<ItemSourceSpan> {
    if context.source != SourceId::Target {
        return None;
    }
    let span = ItemSourceSpan {
        item_start: item.position.as_ref()?.start.offset,
        title_start: paragraph.position.as_ref()?.start.offset,
        title_content_end: title_content_end(paragraph)?,
        paragraph_end: paragraph.position.as_ref()?.end.offset,
    };
    span.is_valid_in(context.source_text).then_some(span)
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

/// Construct a roadmap-grammar error from a checklist requirement.
fn invalid_roadmap(message: &str) -> RoadmapError {
    RoadmapError::InvalidRoadmap {
        message: message.to_owned(),
        location: None,
    }
}

#[cfg(test)]
mod tests {
    //! Tests for shared checklist item head parsing.

    use markdown::mdast::{Html, ListItem, Node};
    use rstest::rstest;

    use super::{ChecklistKind, parse_checklist_item_head};
    use crate::RoadmapError;

    #[rstest]
    #[case::task(ChecklistKind::Task, "task list items must start with a paragraph")]
    #[case::sub_task(
        ChecklistKind::SubTask,
        "sub-task list items must start with a paragraph"
    )]
    fn checklist_item_head_rejects_checked_items_without_paragraph(
        #[case] kind: ChecklistKind,
        #[case] expected: &str,
    ) {
        let item = ListItem {
            children: vec![Node::Html(Html {
                value: "<div></div>".to_owned(),
                position: None,
            })],
            position: None,
            spread: false,
            checked: Some(false),
        };

        let error = parse_checklist_item_head(&item, kind)
            .expect_err("checked item without paragraph should fail");

        assert_eq!(invalid_roadmap_message(&error), expected);
    }

    /// Extract the diagnostic text so cases can assert on the reason only.
    fn invalid_roadmap_message(error: &RoadmapError) -> &str {
        match error {
            RoadmapError::InvalidRoadmap { message, .. } => message,
            other => panic!("expected InvalidRoadmap error, got {other:?}"),
        }
    }
}
