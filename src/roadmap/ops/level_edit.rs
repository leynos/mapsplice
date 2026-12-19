//! Level-specific delete and replace edits applied by the anchor operations.

use super::{
    continuity::{ContinuityPlan, ItemPosition, Replacement, RetiredSubtree, continuity_for},
    lookup::{find_step, find_step_parent_mut, find_task, find_task_parent_mut},
};
use crate::roadmap::{
    RoadmapDocument,
    StepNumber,
    TaskNumber,
    error::RoadmapResult,
    footnote_rules::{
        place_rescued_definitions,
        remove_step_and_rescue,
        replacement_step_labels,
        retain_unreplaced_definitions,
        take_step_definitions,
    },
    model::{StepSection, TaskEntry},
};

/// Remove one step by number.
///
/// Standalone footnote definitions in the removed step survive: another step
/// may still cite them, and a definition is citation source that must outlive
/// the section that happened to hold it. Both body and trailing definitions are
/// rescued; a definition inside a task body belongs to that task and is removed
/// with it.
pub(super) fn delete_step(roadmap: &mut RoadmapDocument, target: StepNumber) -> RoadmapResult<()> {
    let (_, phase, step_index) = find_step_parent_mut(roadmap, target)?;
    let rescued = remove_step_and_rescue(&mut phase.steps, step_index);
    place_rescued_definitions(phase, step_index, rescued);
    Ok(())
}

/// Remove one task by number and invalidate its parent's preserved list source.
pub(super) fn delete_task(roadmap: &mut RoadmapDocument, target: TaskNumber) -> RoadmapResult<()> {
    let (_, _, step, task_index) = find_task_parent_mut(roadmap, target)?;
    step.clear_task_list_source();
    step.tasks.remove(task_index);
    Ok(())
}

/// Splice `replacements` over the addressed slot and describe the outcome.
///
/// The position describes the slot before the splice; the returned
/// [`Replacement`] reports how many items now occupy it, which is what
/// descendant pairing needs. The count is read before the splice consumes the
/// vector.
pub(super) fn splice_replacement<T>(
    collection: &mut Vec<T>,
    index: usize,
    replacements: Vec<T>,
    position: ItemPosition,
) -> Replacement {
    let count = replacements.len();
    collection.splice(index..=index, replacements);
    Replacement::new(position, count)
}

/// Replace one step with the fragment's steps.
pub(super) fn replace_step(
    roadmap: &mut RoadmapDocument,
    target: StepNumber,
    steps: Vec<StepSection>,
) -> RoadmapResult<Replacement> {
    let (phase_index, phase, step_index) = find_step_parent_mut(roadmap, target)?;
    let replacement_labels = replacement_step_labels(&steps);
    // A definition held by the replaced step is citation source; keep it so a
    // surviving citation is not orphaned by the replacement, unless the
    // fragment supplies its own copy of the same label.
    let rescued = phase
        .steps
        .get_mut(step_index)
        .map_or_else(Vec::new, take_step_definitions);
    let retained = retain_unreplaced_definitions(rescued, &replacement_labels);
    let replacement = splice_replacement(
        &mut phase.steps,
        step_index,
        steps,
        ItemPosition::Step {
            phase: phase_index,
            step: step_index,
        },
    );
    place_rescued_definitions(phase, step_index, retained);
    Ok(replacement)
}

/// Replace one task with the fragment's tasks and invalidate its parent's list source.
pub(super) fn replace_task(
    roadmap: &mut RoadmapDocument,
    target: TaskNumber,
    tasks: Vec<TaskEntry>,
) -> RoadmapResult<Replacement> {
    let (phase_index, step_index, step, task_index) = find_task_parent_mut(roadmap, target)?;
    step.clear_task_list_source();
    Ok(splice_replacement(
        &mut step.tasks,
        task_index,
        tasks,
        ItemPosition::Task {
            phase: phase_index,
            step: step_index,
            task: task_index,
        },
    ))
}

/// Replace one step and continue the identities that stay in place.
pub(super) fn replace_step_with_continuity(
    roadmap: &mut RoadmapDocument,
    target: StepNumber,
    steps: Vec<StepSection>,
) -> RoadmapResult<ContinuityPlan> {
    let retired = RetiredSubtree::step(find_step(roadmap, target)?);
    let replacement = replace_step(roadmap, target, steps)?;
    Ok(continuity_for(roadmap, &retired, replacement))
}

/// Replace one task and continue the identities that stay in place.
pub(super) fn replace_task_with_continuity(
    roadmap: &mut RoadmapDocument,
    target: TaskNumber,
    tasks: Vec<TaskEntry>,
) -> RoadmapResult<ContinuityPlan> {
    let retired = RetiredSubtree::task(find_task(roadmap, target)?);
    let replacement = replace_task(roadmap, target, tasks)?;
    Ok(continuity_for(roadmap, &retired, replacement))
}
