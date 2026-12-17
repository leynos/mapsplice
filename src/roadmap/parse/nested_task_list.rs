//! Per-item parsing for nested task lists that mix body bullets and addenda.

use markdown::{
    mdast::{List, ListItem, Node},
    unist::Position,
};

use super::{
    ParseContext,
    SourceText,
    TaskNumber,
    locate,
    partition::{ChildSlot, child_slots},
    task_children::TaskChildren,
    task_item::{parse_sub_task_item, reject_nested_numbered_detail},
};
use crate::roadmap::{
    anchor_kernel::AnchorParts,
    error::{RoadmapError, RoadmapResult},
};

/// One nested list, its per-item classes and its owning task.
#[derive(Clone, Copy)]
pub(super) struct NestedList<'a> {
    /// The nested list being parsed.
    pub(super) list: &'a List,
    /// Per-item classification: `Some` is an addendum sub-task.
    pub(super) classes: &'a [Option<AnchorParts>],
    /// Parent task that owns the list.
    pub(super) parent: TaskNumber,
}

/// Parse a nested checklist and enforce consecutive sub-task ordinals.
///
/// The partition gives every item exactly one owner while preserving source
/// order.
pub(super) fn parse_sub_task_list(
    nested: NestedList<'_>,
    context: ParseContext<'_>,
    task_children: &mut TaskChildren,
) -> RoadmapResult<()> {
    let NestedList {
        list,
        classes,
        parent,
    } = nested;
    if list.ordered {
        return Err(locate(
            RoadmapError::InvalidRoadmap {
                message: "roadmap sub-task lists must be unordered checklist items".to_owned(),
                location: None,
            },
            list.position.as_ref(),
        ));
    }
    let structural = classes.iter().map(Option::is_some).collect::<Vec<_>>();
    let mut body_run = Vec::new();
    for slot in child_slots(&structural) {
        let index = match slot {
            ChildSlot::Body(index) | ChildSlot::SubTask(index) => index,
        };
        let Some(Node::ListItem(item)) = list.children.get(index) else {
            return Err(locate(
                RoadmapError::InvalidRoadmap {
                    message: "roadmap sub-task lists must contain only list items".to_owned(),
                    location: None,
                },
                list.position.as_ref(),
            ));
        };
        if matches!(slot, ChildSlot::SubTask(_)) {
            push_body_list_run(list, &mut body_run, context.source_text, task_children)?;
            let expected_ordinal = task_children.next_sub_task_ordinal()?;
            let sub_task = parse_sub_task_item(item, parent, expected_ordinal, context)
                .map_err(|error| locate(error, item.position.as_ref()))?;
            task_children.push_sub_task(sub_task);
        } else {
            body_run.push(item.clone());
        }
    }
    push_body_list_run(list, &mut body_run, context.source_text, task_children)
}

/// Preserve one consecutive run of ordinary list items as a body block.
///
/// Returns an error when a preserved item hides a numbered checkbox beneath a
/// checkbox detail, which the export adapter could not represent.
fn push_body_list_run(
    list: &List,
    items: &mut Vec<ListItem>,
    source_text: &SourceText,
    task_children: &mut TaskChildren,
) -> RoadmapResult<()> {
    if items.is_empty() {
        return Ok(());
    }
    let position = items
        .first()
        .and_then(|item| item.position.as_ref())
        .zip(items.last().and_then(|item| item.position.as_ref()))
        .map(|(first, last)| Position {
            start: first.start.clone(),
            end: last.end.clone(),
        });
    let mut body_list = list.clone();
    body_list.children = std::mem::take(items)
        .into_iter()
        .map(Node::ListItem)
        .collect();
    body_list.position = position;
    reject_nested_numbered_detail(&body_list)?;
    task_children.push_body_node(Node::List(body_list), source_text);
    Ok(())
}
