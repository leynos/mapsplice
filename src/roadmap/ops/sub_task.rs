//! Addendum sub-task splice helpers.

use super::{
    continuity::{ContinuityPlan, ItemPosition, Replacement, RetiredSubtree, continuity_for},
    lookup::{find_sub_task, find_task_parent_mut},
};
use crate::roadmap::{
    RoadmapDocument,
    SubTaskNumber,
    error::{RoadmapError, RoadmapResult},
    model::{ItemIdentity, StepSection, SubTaskEntry, SubTaskSplice, TaskChild, TaskEntry},
    preservation_events::{PreservationInvalidationReason, PreservationReport},
};

/// Placement and validated descendants for one sub-task insertion.
pub(super) struct SubTaskInsertion {
    /// Whether the new descendants follow the addressed sub-task.
    pub(super) after: bool,
    /// Parsed sub-tasks to splice into the parent task.
    pub(super) sub_tasks: Vec<SubTaskEntry>,
}

/// Insert sub-tasks and report whether the parent lost preserved source.
///
/// Returns an error when the addressed parent or sub-task is absent, or when
/// the parent child ordering is structurally inconsistent.
pub(super) fn insert_sub_tasks(
    roadmap: &mut RoadmapDocument,
    target: SubTaskNumber,
    insertion: SubTaskInsertion,
    report: &mut PreservationReport,
) -> RoadmapResult<()> {
    let SubTaskInsertion { after, sub_tasks } = insertion;
    mutate_addressed_sub_task(roadmap, target, report, |task, splice| {
        task.insert_sub_tasks(splice, after, sub_tasks)
    })?;
    Ok(())
}

/// Delete a sub-task and report whether the parent lost preserved source.
///
/// Returns an error when the addressed parent or sub-task is absent, or when
/// the parent child ordering is structurally inconsistent.
pub(super) fn delete_sub_task(
    roadmap: &mut RoadmapDocument,
    target: SubTaskNumber,
    report: &mut PreservationReport,
) -> RoadmapResult<()> {
    mutate_addressed_sub_task(roadmap, target, report, |task, splice| {
        task.delete_sub_task(splice)
    })?;
    Ok(())
}

/// Replace a sub-task and report whether the parent lost preserved source.
///
/// Returns an error when the addressed parent or sub-task is absent, or when
/// the parent child ordering is structurally inconsistent.
pub(super) fn replace_sub_task(
    roadmap: &mut RoadmapDocument,
    target: SubTaskNumber,
    sub_tasks: Vec<SubTaskEntry>,
    report: &mut PreservationReport,
) -> RoadmapResult<Replacement> {
    let count = sub_tasks.len();
    let (phase_index, step_index, task_index, sub_task_index) =
        mutate_addressed_sub_task(roadmap, target, report, |task, splice| {
            task.replace_sub_task(splice, sub_tasks)
        })?;
    Ok(Replacement::new(
        ItemPosition::SubTask {
            phase: phase_index,
            step: step_index,
            task: task_index,
            sub_task: sub_task_index,
        },
        count,
    ))
}

/// Apply `mutate` to the addressed sub-task and return its parent indices.
///
/// Reports a source invalidation when the mutation changed preserved content
/// and always clears the parent's task-list source, because its child sequence
/// moved.
fn mutate_addressed_sub_task(
    roadmap: &mut RoadmapDocument,
    target: SubTaskNumber,
    report: &mut PreservationReport,
    mutate: impl FnOnce(&mut TaskEntry, SubTaskSplice) -> bool,
) -> RoadmapResult<(usize, usize, usize, usize)> {
    let (phase_index, step_index, step, task_index, sub_task_index) =
        find_sub_task_parent_mut(roadmap, target)?;
    {
        let task = step
            .tasks
            .get_mut(task_index)
            .ok_or_else(|| RoadmapError::AnchorNotFound {
                anchor: target.task_number().into(),
            })?;
        let target_identity = sub_task_identity(task, sub_task_index)?;
        let splice = find_sub_task_splice(task, sub_task_index, target_identity)?;
        if mutate(task, splice) {
            report.record_invalidation(PreservationInvalidationReason::ChildMutation);
        }
    }
    step.clear_task_list_source();
    Ok((phase_index, step_index, task_index, sub_task_index))
}

/// Replace one sub-task and continue the identities that stay in place.
pub(super) fn replace_sub_task_with_continuity(
    roadmap: &mut RoadmapDocument,
    target: SubTaskNumber,
    sub_tasks: Vec<SubTaskEntry>,
    report: &mut PreservationReport,
) -> RoadmapResult<ContinuityPlan> {
    let retired = RetiredSubtree::sub_task(find_sub_task(roadmap, target)?);
    let replacement = replace_sub_task(roadmap, target, sub_tasks, report)?;
    Ok(continuity_for(roadmap, &retired, replacement))
}

/// Find the owning step and indices of an addressed sub-task.
fn find_sub_task_parent_mut(
    roadmap: &mut RoadmapDocument,
    target: SubTaskNumber,
) -> RoadmapResult<(usize, usize, &mut StepSection, usize, usize)> {
    let (phase_index, step_index, step, task_index) =
        find_task_parent_mut(roadmap, target.task_number())?;
    let sub_task_index = {
        let task = step
            .tasks
            .get(task_index)
            .ok_or_else(|| RoadmapError::AnchorNotFound {
                anchor: target.task_number().into(),
            })?;
        task.find_sub_task_index(target)
            .ok_or_else(|| RoadmapError::AnchorNotFound {
                anchor: target.into(),
            })?
    };
    Ok((phase_index, step_index, step, task_index, sub_task_index))
}

/// Resolve a sub-task identity from its index in the parent task.
fn sub_task_identity(task: &TaskEntry, sub_task_index: usize) -> RoadmapResult<ItemIdentity> {
    task.sub_tasks()
        .get(sub_task_index)
        .map(|sub_task| sub_task.identity)
        .ok_or_else(|| RoadmapError::InvalidRoadmap {
            message: format!("sub-task `{}` is missing from parent task", task.number),
            location: None,
        })
}

/// Locate matching sub-task positions in the structural and child vectors.
fn find_sub_task_splice(
    task: &TaskEntry,
    sub_task_index: usize,
    identity: ItemIdentity,
) -> RoadmapResult<SubTaskSplice> {
    let child_index = task
        .children()
        .iter()
        .position(|child| matches!(child, TaskChild::SubTask(candidate) if *candidate == identity))
        .ok_or_else(|| RoadmapError::InvalidRoadmap {
            message: format!(
                "sub-task `{}` is missing from task child order",
                task.number
            ),
            location: None,
        })?;
    Ok(SubTaskSplice {
        sub_task_index,
        child_index,
    })
}

#[cfg(test)]
mod tests {
    //! Unit tests for sub-task splice model invariants.

    use rstest::rstest;

    use crate::roadmap::{
        RoadmapOperation,
        apply_command,
        model::{ItemIdentity, TaskChild, TaskEntry},
        parse_anchor,
        parse_fragment,
        parse_roadmap,
    };

    const ROADMAP_WITH_TWO_SUB_TASKS: &str = concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] 1.1.1.1. Removed sub-task.\n",
        "  - [x] 1.1.1.2. Remaining sub-task.\n",
    );

    const ROADMAP_WITH_THREE_SUB_TASKS: &str = concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  Parent body before sub-tasks.\n",
        "  - [ ] 1.1.1.1. First sub-task.\n",
        "  - [x] 1.1.1.2. Second sub-task.\n",
        "  - [ ] 1.1.1.3. Third sub-task.\n",
    );

    const ONE_SUB_TASK_FRAGMENT: &str = "  - [ ] 1.1.1.1. Inserted sub-task.\n";
    const ONE_REPLACEMENT_SUB_TASK_FRAGMENT: &str = "  - [x] 1.1.1.1. Replacement sub-task.\n";
    const TWO_REPLACEMENT_SUB_TASK_FRAGMENT: &str = concat!(
        "  - [x] 1.1.1.1. Replacement sub-task A.\n",
        "  - [ ] 1.1.1.2. Replacement sub-task B.\n",
    );

    /// The mutation a vector-alignment case applies.
    #[derive(Clone, Copy, Debug)]
    enum Mutation {
        Insert { anchor: &'static str, after: bool },
        Replace { anchor: &'static str },
    }

    /// One sub-task mutation and the vectors it must keep aligned.
    #[derive(Clone, Copy, Debug)]
    struct Case {
        mutation: Mutation,
        fragment: &'static str,
        numbers: &'static [&'static str],
        checked: &'static [bool],
    }

    #[rstest]
    #[case::insert_before_first(Case {
        mutation: Mutation::Insert { anchor: "1.1.1.1", after: false },
        fragment: ONE_SUB_TASK_FRAGMENT,
        numbers: &["1.1.1.1", "1.1.1.2", "1.1.1.3", "1.1.1.4"],
        checked: &[false, false, true, false],
    })]
    #[case::insert_after_last(Case {
        mutation: Mutation::Insert { anchor: "1.1.1.3", after: true },
        fragment: ONE_SUB_TASK_FRAGMENT,
        numbers: &["1.1.1.1", "1.1.1.2", "1.1.1.3", "1.1.1.4"],
        checked: &[false, true, false, false],
    })]
    #[case::replace_first(Case {
        mutation: Mutation::Replace { anchor: "1.1.1.1" },
        fragment: ONE_REPLACEMENT_SUB_TASK_FRAGMENT,
        numbers: &["1.1.1.1", "1.1.1.2", "1.1.1.3"],
        checked: &[true, true, false],
    })]
    #[case::replace_last_with_multiple(Case {
        mutation: Mutation::Replace { anchor: "1.1.1.3" },
        fragment: TWO_REPLACEMENT_SUB_TASK_FRAGMENT,
        numbers: &["1.1.1.1", "1.1.1.2", "1.1.1.3", "1.1.1.4"],
        checked: &[false, true, true, false],
    })]
    fn sub_task_mutations_keep_structural_and_child_vectors_aligned(#[case] case: Case) {
        let mut roadmap =
            parse_roadmap(ROADMAP_WITH_THREE_SUB_TASKS).expect("sub-task roadmap should parse");
        let fragment = parse_fragment(case.fragment).expect("sub-task fragment should parse");
        let operation = match case.mutation {
            Mutation::Insert { anchor, after } => RoadmapOperation::Insert {
                anchor: parse_anchor(anchor).expect("sub-task anchor should parse"),
                after,
            },
            Mutation::Replace { anchor } => RoadmapOperation::Replace {
                anchor: parse_anchor(anchor).expect("sub-task anchor should parse"),
            },
        };

        apply_command(&mut roadmap, operation, Some(fragment))
            .expect("sub-task mutation should succeed");

        let task = parent_task(&roadmap).expect("roadmap should keep the parent task");
        assert_sub_task_numbers(task, case.numbers);
        assert_sub_task_checked_states(task, case.checked);
        assert_sub_task_child_identity_alignment(task);
    }

    #[test]
    fn delete_sub_task_removes_matching_child_reference() {
        let mut roadmap =
            parse_roadmap(ROADMAP_WITH_TWO_SUB_TASKS).expect("sub-task roadmap should parse");
        let anchor = parse_anchor("1.1.1.1").expect("sub-task anchor should parse");

        apply_command(&mut roadmap, RoadmapOperation::Delete { anchor }, None)
            .expect("sub-task delete should succeed");

        let task = parent_task(&roadmap).expect("roadmap should keep the parent task");

        assert_eq!(task.sub_tasks().len(), 1);
        let remaining_sub_task = task
            .sub_tasks()
            .first()
            .expect("task should keep the remaining sub-task");
        assert_eq!(
            sub_task_child_identities(task),
            vec![remaining_sub_task.identity]
        );
    }

    fn parent_task(roadmap: &crate::roadmap::RoadmapDocument) -> Option<&TaskEntry> {
        roadmap
            .phases
            .first()
            .and_then(|phase| phase.steps.first())
            .and_then(|step| step.tasks.first())
    }

    fn assert_sub_task_numbers(task: &TaskEntry, expected: &[&str]) {
        let actual = task
            .sub_tasks()
            .iter()
            .map(|sub_task| sub_task.number.to_string())
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
    }

    fn assert_sub_task_checked_states(task: &TaskEntry, expected: &[bool]) {
        let actual = task
            .sub_tasks()
            .iter()
            .map(|sub_task| sub_task.checked)
            .collect::<Vec<_>>();
        let expected_states = expected.iter().copied().map(Some).collect::<Vec<_>>();
        assert_eq!(actual, expected_states);
    }

    fn assert_sub_task_child_identity_alignment(task: &TaskEntry) {
        let sub_task_identities = task
            .sub_tasks()
            .iter()
            .map(|sub_task| sub_task.identity)
            .collect::<Vec<_>>();
        assert_eq!(sub_task_child_identities(task), sub_task_identities);
    }

    fn sub_task_child_identities(task: &TaskEntry) -> Vec<ItemIdentity> {
        task.children()
            .iter()
            .filter_map(|child| match child {
                TaskChild::SubTask(identity) => Some(*identity),
                TaskChild::Body(_) => None,
            })
            .collect()
    }
}
