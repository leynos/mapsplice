//! Selection of unnumbered checkbox details for in-place completion.
//!
//! `complete --detail N` addresses the Nth unnumbered checkbox detail directly
//! owned by an anchored task or addendum sub-task. Selection walks the same
//! body blocks and unordered lists that the export adapter maps, so the ordinal
//! matches the detail's position among the entry's unnumbered `details`. That
//! array also carries numbered addendum sub-tasks in source order, so a caller
//! must first filter it to the entries with `number: null`
//! before counting; the raw array index is not the ordinal when numbered and
//! unnumbered details interleave. Only direct children are candidates: a
//! checkbox nested beneath another detail belongs to that detail's own
//! `details` array and cannot be addressed from the owner's anchor.
//!
//! The selected detail's source span locates the checkbox marker and opening
//! paragraph, while its parsed inline nodes let suffix detection compare the
//! text a reader sees.

use markdown::mdast::{ListItem, Node};

use super::{
    super::{
        RoadmapAnchor,
        RoadmapDocument,
        SubTaskEntry,
        SubTaskNumber,
        TaskNumber,
        model::{ItemSourceSpan, StepSection, TaskChild, TaskEntry},
        numbered_detail::is_numbered_checkbox,
        source_location::source_location,
    },
    complete::unsafe_edit,
};
use crate::roadmap::{
    error::{RoadmapError, RoadmapResult},
    source_location::SourceLocation,
};

/// One unnumbered checkbox detail directly owned by an anchored item.
pub(super) struct CheckboxDetail<'roadmap> {
    /// Parsed checkbox state.
    pub(super) checked: bool,
    /// Byte span of the detail's marker and opening paragraph.
    pub(super) span: ItemSourceSpan,
    /// Parsed inline nodes of the detail's opening paragraph.
    pub(super) title: &'roadmap [Node],
}

/// The parsed owner whose direct unnumbered details are being addressed.
#[derive(Clone, Copy)]
pub(super) enum DetailOwner<'roadmap> {
    /// A fourth-level task.
    Task(&'roadmap TaskEntry),
    /// An addendum sub-task.
    SubTask(&'roadmap SubTaskEntry),
}

impl DetailOwner<'_> {
    /// Return the source location of the owner's title, when known.
    fn location(self) -> Option<SourceLocation> {
        let nodes = match self {
            Self::Task(task) => task.summary.nodes(),
            Self::SubTask(sub_task) => sub_task.summary.nodes(),
        };
        nodes.first().and_then(Node::position).map(source_location)
    }
}

/// Select the `ordinal`th unnumbered checkbox detail for completion.
///
/// `ordinal` is one-based. Zero, or an ordinal past the owner's last
/// unnumbered detail, is reported as
/// [`RoadmapError::DetailOutOfRange`] with the number of details the owner
/// has and the owner's source location.
pub(super) fn select_detail<'roadmap>(
    owner: DetailOwner<'roadmap>,
    source: &str,
    ordinal: usize,
    anchor: RoadmapAnchor,
) -> RoadmapResult<CheckboxDetail<'roadmap>> {
    let details = direct_details(owner);
    let available = details.len();
    let Some(item) = ordinal.checked_sub(1).and_then(|index| details.get(index)) else {
        return Err(RoadmapError::DetailOutOfRange {
            anchor,
            requested: ordinal,
            available,
            location: owner.location(),
        });
    };
    let Some(Node::Paragraph(paragraph)) = item.children.first() else {
        return Err(unsafe_edit(
            anchor,
            "the detail does not begin with a paragraph",
        ));
    };
    let span = ItemSourceSpan::from_item(item, paragraph, source, false).ok_or_else(|| {
        unsafe_edit(
            anchor,
            "the detail's retained source span does not fit the target text",
        )
    })?;
    let checked = item
        .checked
        .ok_or_else(|| unsafe_edit(anchor, "the detail has no parsed checkbox state"))?;
    Ok(CheckboxDetail {
        checked,
        span,
        title: &paragraph.children,
    })
}

/// Return every direct unnumbered checkbox detail of one owner.
fn direct_details(owner: DetailOwner<'_>) -> Vec<&ListItem> {
    match owner {
        DetailOwner::Task(task) => task
            .children()
            .iter()
            .filter_map(|child| match child {
                TaskChild::Body(body) => Some(body.nodes()),
                TaskChild::SubTask(_) => None,
            })
            .flat_map(detail_items)
            .collect(),
        DetailOwner::SubTask(sub_task) => detail_items(sub_task.body.nodes()),
    }
}

/// Return the unnumbered checkbox details in one body block, in source order.
///
/// Ordered lists are skipped because the export adapter rejects them before
/// they can contribute details; considering them here would address a checkbox
/// that the export contract cannot represent.
fn detail_items(nodes: &[Node]) -> Vec<&ListItem> {
    nodes
        .iter()
        .filter_map(|node| match node {
            Node::List(list) if !list.ordered => Some(list),
            _ => None,
        })
        .flat_map(|list| list.children.iter())
        .filter_map(|node| match node {
            Node::ListItem(item) if is_unnumbered_detail(item) => Some(item),
            _ => None,
        })
        .collect()
}

/// Report whether an item is a detail the export maps at the owner's level.
///
/// A checkbox item without an opening paragraph is not a representable detail,
/// and an item with a dotted numeric prefix is a numbered detail rather than an
/// unnumbered one.
fn is_unnumbered_detail(item: &ListItem) -> bool {
    item.checked.is_some()
        && matches!(item.children.first(), Some(Node::Paragraph(_)))
        && !is_numbered_checkbox(item)
}

/// Return the source location of a phase or step heading, when present.
pub(super) fn anchor_location(
    roadmap: &RoadmapDocument,
    anchor: RoadmapAnchor,
) -> Option<SourceLocation> {
    let title = match anchor {
        RoadmapAnchor::Phase(number) => roadmap
            .phases
            .iter()
            .find(|phase| phase.number == number)
            .map(|phase| &phase.title),
        RoadmapAnchor::Step(number) => roadmap
            .phases
            .iter()
            .flat_map(|phase| phase.steps.iter())
            .find(|step| step.number == number)
            .map(|step| &step.title),
        RoadmapAnchor::Task(_) | RoadmapAnchor::SubTask(_) => None,
    }?;
    title
        .nodes()
        .first()
        .and_then(Node::position)
        .map(source_location)
}

/// Iterate over every task in document order.
pub(super) fn tasks(roadmap: &RoadmapDocument) -> impl Iterator<Item = &TaskEntry> {
    roadmap
        .phases
        .iter()
        .flat_map(|phase| phase.steps.iter())
        .flat_map(StepSection::tasks)
}

/// Find a task by its rendered number.
pub(super) fn find_task(
    roadmap: &RoadmapDocument,
    target: TaskNumber,
) -> RoadmapResult<&TaskEntry> {
    tasks(roadmap)
        .find(|task| task.number() == target)
        .ok_or_else(|| RoadmapError::AnchorNotFound {
            anchor: target.into(),
        })
}

/// Find a sub-task by its rendered number beneath its parent task.
///
/// A missing parent is reported as the requested sub-task anchor, so the
/// diagnostic names the anchor the caller asked for rather than its prefix.
pub(super) fn find_sub_task(
    roadmap: &RoadmapDocument,
    target: SubTaskNumber,
) -> RoadmapResult<&SubTaskEntry> {
    let task = tasks(roadmap)
        .find(|task| task.number() == target.task_number())
        .ok_or_else(|| RoadmapError::AnchorNotFound {
            anchor: target.into(),
        })?;
    task.sub_tasks()
        .iter()
        .find(|sub_task| sub_task.number == target)
        .ok_or_else(|| RoadmapError::AnchorNotFound {
            anchor: target.into(),
        })
}
