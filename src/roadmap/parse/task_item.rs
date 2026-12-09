//! Parsing numbered task and sub-task list items.

use markdown::mdast::{List, ListItem, Node};

use super::{
    ParseContext,
    RoadmapAnchor,
    SubTaskNumber,
    TaskNumber,
    checklist::{ChecklistKind, item_source_span, parse_checklist_item_head},
    classification::classify_task_child_list,
    locate,
    nested_task_list,
    parse_sub_task_paragraph,
    parse_task_paragraph,
    sub_task_body::parse_sub_task_body,
    task_children::TaskChildren,
};
use crate::{
    error::{MapspliceError, Result},
    roadmap::{
        model::{
            ItemIdentity,
            MarkdownNodes,
            SourceId,
            SubTaskEntry,
            TaskChild,
            TaskEntry,
            TaskEntryParts,
        },
        numbered_detail::nested_numbered_checkbox,
        source_preservation::original_position_source,
        sub_task_numbering::{SubTaskOrderError, validate_sub_task_position},
    },
};

/// Parse one task list item, retaining target source for unchanged rendering.
///
/// Returns an error when the item is not a valid task or its descendants have
/// invalid roadmap structure.
pub(super) fn parse_task_item(
    item: &ListItem,
    context: ParseContext<'_>,
    original_source: Option<String>,
) -> Result<TaskEntry> {
    let head = parse_checklist_item_head(item, ChecklistKind::Task)
        .map_err(|error| locate(error, item.position.as_ref()))?;
    let source_span = item_source_span(item, head.paragraph, context);
    let (number, summary) = parse_task_paragraph(head.paragraph, context.source_text)
        .map_err(|error| locate(error, head.paragraph.position.as_ref()))?;
    let (sub_tasks, children) = split_task_children(head.child_body, number, context)?;
    TaskEntry::from_parts(TaskEntryParts {
        identity: ItemIdentity {
            source: context.source,
            anchor: RoadmapAnchor::Task(number),
        },
        number,
        checked: head.checked,
        summary: MarkdownNodes::from_nodes_in(summary, context.source_text),
        original_source,
        source_span,
        sub_tasks,
        children,
    })
}

/// Separate body Markdown and numbered sub-tasks in their original order.
fn split_task_children(
    children: &[Node],
    parent: TaskNumber,
    context: ParseContext<'_>,
) -> Result<(Vec<SubTaskEntry>, Vec<TaskChild>)> {
    let mut task_children = TaskChildren::new();
    for child in children {
        if let Node::List(list) = child {
            let classes = classify_task_child_list(list, context.source_text)
                .map_err(|error| locate(error, list.position.as_ref()))?;
            if classes.iter().any(Option::is_some) {
                nested_task_list::parse_sub_task_list(
                    nested_task_list::NestedList {
                        list,
                        classes: &classes,
                        parent,
                    },
                    context,
                    &mut task_children,
                )?;
                continue;
            }
            reject_nested_numbered_detail(list)?;
        }
        task_children.push_body_node(child.clone(), context.source_text);
    }
    Ok(task_children.finish())
}

/// Reject a numbered checkbox nested beneath a checkbox detail in a task body.
///
/// The export adapter cannot represent a numbered detail below another detail,
/// so the parser refuses the same shape with the offending item's location.
pub(super) fn reject_nested_numbered_detail(list: &List) -> Result<()> {
    let Some(item) = nested_numbered_checkbox(list) else {
        return Ok(());
    };
    Err(locate(
        MapspliceError::InvalidRoadmap {
            message: "numbered checkbox details are not valid beneath a checkbox detail".to_owned(),
            location: None,
        },
        item.position.as_ref(),
    ))
}

/// Parse and validate one structural sub-task list item.
///
/// Returns an error when the checklist shape or expected ordinal is invalid.
pub(super) fn parse_sub_task_item(
    item: &ListItem,
    parent: TaskNumber,
    expected_ordinal: u32,
    context: ParseContext<'_>,
) -> Result<SubTaskEntry> {
    let sub_task = parse_sub_task_item_unchecked(item, context)?;
    validate_sub_task_number(parent, expected_ordinal, sub_task.number)?;
    Ok(sub_task)
}

/// Parse a sub-task item without checking its ordinal against its parent.
///
/// Returns an error when the checklist shape or Markdown body is invalid.
pub(super) fn parse_sub_task_item_unchecked(
    item: &ListItem,
    context: ParseContext<'_>,
) -> Result<SubTaskEntry> {
    let head = parse_checklist_item_head(item, ChecklistKind::SubTask)
        .map_err(|error| locate(error, item.position.as_ref()))?;
    let source_span = item_source_span(item, head.paragraph, context);
    let (number, summary) = parse_sub_task_paragraph(head.paragraph, context.source_text)
        .map_err(|error| locate(error, head.paragraph.position.as_ref()))?;
    let body = parse_sub_task_body(head.child_body, context.source_text)?;
    Ok(SubTaskEntry {
        identity: ItemIdentity {
            source: context.source,
            anchor: RoadmapAnchor::SubTask(number),
        },
        number,
        checked: head.checked,
        summary: MarkdownNodes::from_nodes_in(summary, context.source_text),
        body,
        original_source: original_item_source(item, context),
        source_span,
    })
}

/// Capture exact target source for a list item, if its parser span is present.
///
/// Fragment items intentionally return `None` because their source is new and
/// must use canonical rendering.
fn original_item_source(item: &ListItem, context: ParseContext<'_>) -> Option<String> {
    (context.source == SourceId::Target)
        .then(|| {
            item.position
                .as_ref()
                .and_then(|position| original_position_source(position, context.source_text))
        })
        .flatten()
}

/// Check a sub-task's parent and expected position in document order.
fn validate_sub_task_number(
    parent: TaskNumber,
    expected_ordinal: u32,
    number: SubTaskNumber,
) -> Result<()> {
    validate_sub_task_position(parent, expected_ordinal, number).map_err(|error| {
        MapspliceError::InvalidRoadmap {
            message: describe_sub_task_order_error(error),
            location: None,
        }
    })
}

/// Render a shared numbering violation for the parser's diagnostics.
fn describe_sub_task_order_error(error: SubTaskOrderError) -> String {
    match error {
        SubTaskOrderError::WrongParent { parent, actual } => {
            format!("sub-task `{actual}` does not belong to task `{parent}`")
        }
        SubTaskOrderError::OutOfOrder { actual, .. } => {
            format!("sub-task `{actual}` is not in document order")
        }
    }
}
