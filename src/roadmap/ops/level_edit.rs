//! Level-specific delete and replace edits applied by the anchor operations.

use std::collections::BTreeSet;

use markdown::mdast::Node;

use super::{
    continuity::{ContinuityPlan, ItemPosition, Replacement, RetiredSubtree, continuity_for},
    lookup::{
        find_phase,
        find_phase_index,
        find_step,
        find_step_parent_mut,
        find_task,
        find_task_parent_mut,
    },
};
use crate::roadmap::{
    PhaseNumber,
    RoadmapDocument,
    StepNumber,
    TaskNumber,
    error::RoadmapResult,
    footnote::is_footnote_definition,
    model::{MarkdownNodes, PhaseSection, StepSection, TaskEntry},
    step_section::{collect_definition_labels, prune_replaced_definitions},
};

/// Remove one phase by number.
///
/// Standalone footnote definitions in the removed phase survive, so a citation
/// in a surviving phase keeps its source. A definition in a removed step's body
/// or trailing blocks is section-level citation source, and it is rescued
/// especially from the last phase, whose trailing blocks no longer render.
pub(super) fn delete_phase(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
) -> RoadmapResult<()> {
    let index = find_phase_index(roadmap, target)?;
    let rescued = remove_and_rescue(&mut roadmap.phases, index);
    place_phase_definitions(roadmap, index, rescued);
    Ok(())
}

/// Remove the section at `index` and return its standalone definitions.
fn remove_and_rescue<T: DefinitionSection>(
    sections: &mut Vec<T>,
    index: usize,
) -> Vec<(Node, Option<String>)> {
    let mut section = sections.remove(index);
    section.take_definitions()
}

/// A section whose standalone definitions are rescued when it is deleted.
trait DefinitionSection {
    /// Remove and return the section's standalone definitions.
    fn take_definitions(&mut self) -> Vec<(Node, Option<String>)>;
}

impl DefinitionSection for PhaseSection {
    fn take_definitions(&mut self) -> Vec<(Node, Option<String>)> { take_phase_definitions(self) }
}

impl DefinitionSection for StepSection {
    fn take_definitions(&mut self) -> Vec<(Node, Option<String>)> { take_step_definitions(self) }
}

/// Remove and return every standalone definition a phase owns.
///
/// Both the phase's own body and trailing blocks and each step's body and
/// trailing blocks are citation source at phase scope. A definition inside a
/// task body belongs to that task and is not taken.
fn take_phase_definitions(phase: &mut PhaseSection) -> Vec<(Node, Option<String>)> {
    // Collect in render order: the phase body, then each step's body and
    // trailing blocks, and only then the phase's own trailing blocks. A phase
    // renders its trailing blocks last, so collecting them second would put
    // their definitions ahead of the steps' and let a later duplicate take
    // precedence under GFM's first-definition-wins rule.
    let mut rescued = take_definitions_with_source(&mut phase.body);
    for step in &mut phase.steps {
        rescued.extend(take_step_definitions(step));
    }
    rescued.extend(take_definitions_with_source(&mut phase.trailing));
    rescued
}

/// Remove and return every standalone definition a step owns.
///
/// The step's body and trailing blocks are citation source at step scope, and
/// collecting them in render order keeps their relative precedence when a later
/// duplicate exists. A definition inside a task body belongs to that task and is
/// not taken.
fn take_step_definitions(step: &mut StepSection) -> Vec<(Node, Option<String>)> {
    let mut rescued = take_definitions_with_source(&mut step.body);
    rescued.extend(take_definitions_with_source(&mut step.trailing));
    rescued
}

/// Move rescued phase definitions into a surviving phase, or the preamble.
///
/// Prefers the phase that followed the removed one, else the last surviving
/// phase, else the preamble when no phase remains. Each definition carries its
/// preserved source, so its bytes are unchanged by the move.
///
/// Placement follows source order, because GFM resolves a citation to the first
/// definition with its label:
///
/// - A phase now at the removed slot came *after* the removed one, so the rescued definitions
///   precede it and are prepended to its body. A phase renders its body and steps before its
///   trailing blocks, so the body is the earliest position that survives.
/// - The fallback target is an *earlier* phase (or the preamble), which came before the removed
///   one. Its own definitions must keep precedence, so the rescued ones are appended to its
///   trailing blocks, the latest position in that phase.
fn place_phase_definitions(
    roadmap: &mut RoadmapDocument,
    removed_index: usize,
    rescued: Vec<(Node, Option<String>)>,
) {
    if rescued.is_empty() {
        return;
    }
    let has_following_phase = removed_index < roadmap.phases.len();
    let target_index = removed_index.min(roadmap.phases.len().saturating_sub(1));
    if let Some(phase) = roadmap.phases.get_mut(target_index) {
        if has_following_phase {
            phase.body.prepend_nodes_with_source(rescued);
        } else {
            phase.trailing.append_nodes_with_source(rescued);
        }
    } else {
        roadmap.preamble.append_nodes_with_source(rescued);
    }
}

/// Remove one step by number.
///
/// Standalone footnote definitions in the removed step survive: another step
/// may still cite them, and a definition is citation source that must outlive
/// the section that happened to hold it. Both body and trailing definitions are
/// rescued; a definition inside a task body belongs to that task and is removed
/// with it.
pub(super) fn delete_step(roadmap: &mut RoadmapDocument, target: StepNumber) -> RoadmapResult<()> {
    let (_, phase, step_index) = find_step_parent_mut(roadmap, target)?;
    let rescued = remove_and_rescue(&mut phase.steps, step_index);
    place_rescued_definitions(phase, step_index, rescued);
    Ok(())
}

/// Remove and return every footnote definition with its preserved source.
///
/// Used to rescue standalone definitions from a section being deleted, so a
/// surviving citation does not lose its source.
fn take_definitions_with_source(markdown: &mut MarkdownNodes) -> Vec<(Node, Option<String>)> {
    let mut taken = Vec::new();
    for (node, source) in markdown.take_nodes_with_source() {
        if is_footnote_definition(&node) {
            taken.push((node, source));
        } else {
            markdown.push_node_with_source(node, source);
        }
    }
    taken
}

/// Move rescued definitions into the step now at the removed slot, else the
/// phase trailing when the removed step was the last one.
///
/// The slot holds the following step for a deletion and the first replacement
/// step for a replacement. Each definition carries its preserved source, so its
/// bytes are unchanged by the move. They are placed *before* the surviving
/// section's own definitions, because GFM resolves a citation to the first
/// definition with its label; the rescued definitions came from an earlier
/// position, so they must keep that precedence when labels collide.
fn place_rescued_definitions(
    phase: &mut PhaseSection,
    removed_index: usize,
    rescued: Vec<(Node, Option<String>)>,
) {
    if rescued.is_empty() {
        return;
    }
    let Some(step) = phase.steps.get_mut(removed_index) else {
        phase.trailing.prepend_nodes_with_source(rescued);
        return;
    };
    // A step renders its body before its trailing blocks, so a definition in
    // the survivor's body would otherwise precede the rescued ones. Placing the
    // rescued definitions at the front of the body keeps them first, which is
    // what GFM's first-definition-wins rule needs to preserve each citation.
    step.body.prepend_nodes_with_source(rescued);
}

/// Collect every footnote label defined anywhere inside `step`.
fn collect_step_definition_labels(step: &StepSection, labels: &mut BTreeSet<String>) {
    collect_definition_labels(step.body.nodes(), labels);
    collect_definition_labels(step.trailing.nodes(), labels);
    for task in step.tasks() {
        for body in task.body_children() {
            collect_definition_labels(body.nodes(), labels);
        }
        for sub_task in task.sub_tasks() {
            collect_definition_labels(sub_task.body.nodes(), labels);
        }
    }
}

/// Return every footnote label defined anywhere in `phases`.
fn replacement_phase_labels(phases: &[PhaseSection]) -> BTreeSet<String> {
    let mut labels = BTreeSet::new();
    for phase in phases {
        collect_definition_labels(phase.body.nodes(), &mut labels);
        for step in &phase.steps {
            collect_step_definition_labels(step, &mut labels);
        }
        collect_definition_labels(phase.trailing.nodes(), &mut labels);
    }
    labels
}

/// Return every footnote label defined anywhere in `steps`.
fn replacement_step_labels(steps: &[StepSection]) -> BTreeSet<String> {
    let mut labels = BTreeSet::new();
    for step in steps {
        collect_step_definition_labels(step, &mut labels);
    }
    labels
}

/// Drop rescued definitions whose labels the replacement fragment defines.
///
/// The fragment is the author's replacement content, so its definition wins
/// over the old section's copy. A rescued definition whose own label collides
/// is dropped, and non-conflicting definitions nested inside it take its place
/// so surviving citations keep their source. A non-conflicting definition
/// survives, but any nested definition the fragment replaces is removed from
/// it, and non-conflicting definitions nested inside the removed one take its
/// place. Splicing survivors in place preserves the original relative
/// precedence of definitions that share a label. An edited subtree is
/// re-rendered canonically because its preserved source still contains the
/// removed definition.
fn retain_unreplaced_definitions(
    rescued: Vec<(Node, Option<String>)>,
    replacement_labels: &BTreeSet<String>,
) -> Vec<(Node, Option<String>)> {
    if replacement_labels.is_empty() {
        return rescued;
    }
    rescued
        .into_iter()
        .flat_map(|(node, source)| {
            let (retained, changed) = prune_replaced_definitions(node, replacement_labels);
            let retained_source = if changed { None } else { source };
            retained
                .into_iter()
                .map(move |retained_node| (retained_node, retained_source.clone()))
        })
        .collect()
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
fn splice_replacement<T>(
    collection: &mut Vec<T>,
    index: usize,
    replacements: Vec<T>,
    position: ItemPosition,
) -> Replacement {
    let count = replacements.len();
    collection.splice(index..=index, replacements);
    Replacement::new(position, count)
}

/// Replace one phase with the fragment's phases.
///
/// A definition held by the replaced phase is citation source at phase scope;
/// keep it so a citation in a surviving phase is not orphaned by the
/// replacement. It moves into the first replacement phase, or the following
/// phase when the fragment supplies none.
pub(super) fn replace_phase(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
    phases: Vec<PhaseSection>,
) -> RoadmapResult<Replacement> {
    let index = find_phase_index(roadmap, target)?;
    let replacement_labels = replacement_phase_labels(&phases);
    // `find_phase_index` proved the phase exists, so the lookup is total here.
    // `map_or_else` rather than `map_or_default` because the latter is still
    // unstable on the pinned lint toolchain.
    let rescued = roadmap
        .phases
        .get_mut(index)
        .map_or_else(Vec::new, take_phase_definitions);
    let retained = retain_unreplaced_definitions(rescued, &replacement_labels);
    let replacement = splice_replacement(
        &mut roadmap.phases,
        index,
        phases,
        ItemPosition::Phase(index),
    );
    place_phase_definitions(roadmap, index, retained);
    Ok(replacement)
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

/// Replace one phase and continue the identities that stay in place.
pub(super) fn replace_phase_with_continuity(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
    phases: Vec<PhaseSection>,
) -> RoadmapResult<ContinuityPlan> {
    let retired = RetiredSubtree::phase(find_phase(roadmap, target)?);
    let replacement = replace_phase(roadmap, target, phases)?;
    Ok(continuity_for(roadmap, &retired, replacement))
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
