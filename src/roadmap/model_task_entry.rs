//! Behaviour and invariants for roadmap task and sub-task entries.

use std::collections::BTreeSet;

use super::{
    ItemSourceSpan,
    MarkdownNodes,
    RoadmapError,
    RoadmapResult,
    SubTaskEntry,
    SubTaskNumber,
    SubTaskSplice,
    TaskChild,
    TaskEntry,
    TaskEntryParts,
    TaskNumber,
};
impl TaskEntry {
    /// Return the task's current rendered number.
    #[must_use]
    pub const fn number(&self) -> TaskNumber { self.number }

    /// Return the task's checkbox state.
    #[must_use]
    pub const fn checked(&self) -> Option<bool> { self.checked }

    /// Set a task number and invalidate its preserved source.
    pub(crate) fn set_number(&mut self, number: TaskNumber) -> bool {
        self.number = number;
        self.clear_original_source()
    }

    /// Set a task checkbox state and invalidate its preserved source.
    #[cfg(test)]
    pub(crate) fn set_checked(&mut self, checked: Option<bool>) {
        self.checked = checked;
        self.clear_original_source();
    }

    /// Build a parsed task entry from parser-owned parts.
    pub(crate) fn from_parts(parts: TaskEntryParts) -> RoadmapResult<Self> {
        validate_task_children(&parts)?;
        Ok(Self {
            identity: parts.identity,
            number: parts.number,
            checked: parts.checked,
            summary: parts.summary,
            original_source: parts.original_source,
            source_span: parts.source_span,
            sub_tasks: parts.sub_tasks,
            children: parts.children,
        })
    }

    /// Return the structural sub-tasks nested beneath this task.
    #[must_use]
    pub fn sub_tasks(&self) -> &[SubTaskEntry] { &self.sub_tasks }

    /// Return mutable sub-tasks for renumbering and dependency rewriting.
    ///
    /// Callers must preserve the correspondence between this slice and the
    /// structural [`TaskChild`] entries held by the task.
    pub(crate) fn sub_tasks_mut(&mut self) -> &mut [SubTaskEntry] { &mut self.sub_tasks }

    /// Return the original source while this task remains unchanged.
    #[must_use]
    pub(crate) fn original_source(&self) -> Option<&str> { self.original_source.as_deref() }

    /// Return the target-source span while this task remains unchanged.
    #[must_use]
    pub(crate) const fn source_span(&self) -> Option<ItemSourceSpan> { self.source_span }

    /// Clear preserved source after this task or one of its descendants changes.
    ///
    /// Returns whether a preserved source span was present before the mutation,
    /// allowing the application layer to record an actual invalidation without
    /// coupling the model to process-wide observability.
    ///
    /// The byte span is cleared alongside the source text: a completion edit
    /// computed from offsets that no longer match the item would corrupt the
    /// document, so both forms of provenance expire together.
    pub(crate) fn clear_original_source(&mut self) -> bool {
        self.source_span = None;
        self.original_source.take().is_some()
    }

    /// Return the original ordered task-child sequence.
    #[must_use]
    pub(crate) fn children(&self) -> &[TaskChild] { &self.children }

    /// Return the body blocks as an immutable iterator.
    ///
    /// Non-structural [`TaskChild::Body`] runs hold all of a task's nested
    /// body Markdown; there is no separate body field.
    pub fn body_children(&self) -> impl Iterator<Item = &MarkdownNodes> {
        self.children.iter().filter_map(|child| match child {
            TaskChild::Body(body) => Some(body),
            TaskChild::SubTask(_) => None,
        })
    }

    /// Return the mutable body blocks for dependency rewriting.
    ///
    /// Non-structural [`TaskChild::Body`] blocks hold the task's nested body
    /// Markdown, so body text is only reachable through this accessor.
    ///
    /// Only the body blocks are yielded, and only as Markdown nodes. Handing
    /// back `&mut [TaskChild]` would let a caller reorder or replace child
    /// variants, which would silently break the correspondence between the
    /// body blocks and the ordered child sequence that renumbering depends on;
    /// yielding the nodes directly makes that hazard unrepresentable rather
    /// than merely documented.
    pub(crate) fn body_children_mut(&mut self) -> impl Iterator<Item = &mut MarkdownNodes> {
        self.children.iter_mut().filter_map(|child| match child {
            TaskChild::Body(body) => Some(body),
            TaskChild::SubTask(_) => None,
        })
    }

    /// Find the index of a structural sub-task by rendered number.
    #[must_use]
    pub(crate) fn find_sub_task_index(&self, target: SubTaskNumber) -> Option<usize> {
        self.sub_tasks
            .iter()
            .position(|sub_task| sub_task.number == target)
    }

    /// Insert sub-tasks while keeping the child order vector aligned.
    pub(crate) fn insert_sub_tasks(
        &mut self,
        splice: SubTaskSplice,
        after: bool,
        sub_tasks: Vec<SubTaskEntry>,
    ) -> bool {
        let invalidated = self.clear_original_source();
        let new_children = sub_task_children(&sub_tasks);
        let insert_at = splice.sub_task_index + usize::from(after);
        let child_insert_at = splice.child_index + usize::from(after);
        self.sub_tasks.splice(insert_at..insert_at, sub_tasks);
        self.children
            .splice(child_insert_at..child_insert_at, new_children);
        invalidated
    }

    /// Delete one sub-task while keeping the child order vector aligned.
    pub(crate) fn delete_sub_task(&mut self, splice: SubTaskSplice) -> bool {
        let invalidated = self.clear_original_source();
        self.sub_tasks.remove(splice.sub_task_index);
        self.children.remove(splice.child_index);
        invalidated
    }

    /// Replace one sub-task while keeping the child order vector aligned.
    pub(crate) fn replace_sub_task(
        &mut self,
        splice: SubTaskSplice,
        sub_tasks: Vec<SubTaskEntry>,
    ) -> bool {
        let invalidated = self.clear_original_source();
        let new_children = sub_task_children(&sub_tasks);
        self.sub_tasks
            .splice(splice.sub_task_index..=splice.sub_task_index, sub_tasks);
        self.children
            .splice(splice.child_index..=splice.child_index, new_children);
        invalidated
    }

    /// Remove a sub-task without updating structural children for invariant tests.
    #[cfg(test)]
    pub(crate) fn remove_sub_task_without_child_update_for_test(
        &mut self,
        sub_task_index: usize,
    ) -> SubTaskEntry {
        self.sub_tasks.remove(sub_task_index)
    }
}

impl SubTaskEntry {
    /// Return the original source while this sub-task remains unchanged.
    #[must_use]
    pub(crate) fn original_source(&self) -> Option<&str> { self.original_source.as_deref() }

    /// Return the target-source span while this sub-task remains unchanged.
    #[must_use]
    pub(crate) const fn source_span(&self) -> Option<ItemSourceSpan> { self.source_span }

    /// Clear preserved source after this sub-task changes.
    ///
    /// Returns whether a preserved source span was present before the mutation,
    /// allowing the application layer to record an actual invalidation without
    /// coupling the model to process-wide observability.
    pub(crate) fn clear_original_source(&mut self) -> bool {
        self.source_span = None;
        self.original_source.take().is_some()
    }
}

/// Build child markers for the supplied sub-task sequence in the same order.
fn sub_task_children(sub_tasks: &[SubTaskEntry]) -> Vec<TaskChild> {
    sub_tasks
        .iter()
        .map(|sub_task| TaskChild::SubTask(sub_task.identity))
        .collect()
}

/// Validate that structural children identify exactly the task's sub-tasks.
///
/// Returns [`RoadmapError::InvalidRoadmap`] when either representation is
/// missing an identity or contains an identity not present in the other.
fn validate_task_children(parts: &TaskEntryParts) -> RoadmapResult<()> {
    let sub_task_identities = parts
        .sub_tasks
        .iter()
        .map(|sub_task| sub_task.identity)
        .collect::<BTreeSet<_>>();
    let child_identities = parts
        .children
        .iter()
        .filter_map(|child| match child {
            TaskChild::Body(_) => None,
            TaskChild::SubTask(identity) => Some(*identity),
        })
        .collect::<BTreeSet<_>>();
    if sub_task_identities == child_identities {
        Ok(())
    } else {
        Err(RoadmapError::InvalidRoadmap {
            message: format!(
                "task `{}` has inconsistent structural sub-task children",
                parts.number
            ),
            location: None,
        })
    }
}
