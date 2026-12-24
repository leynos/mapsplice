//! Rescuing and placing standalone definitions when sections change.
//!
//! Deleting or replacing a phase or step must not orphan a citation in a
//! surviving section. These helpers collect a removed section's standalone
//! definitions in render order, prune those replaced by a fragment, and place
//! the survivors where first-definition-wins ordering keeps every citation
//! bound to its original definition.

use std::collections::BTreeSet;

use markdown::mdast::Node;

use super::{
    labels::{collect_definition_labels, collect_task_definition_labels},
    prune::prune_replaced_definitions,
};
use crate::roadmap::{
    RoadmapDocument,
    definition_source::DefinitionSources,
    footnote::is_footnote_definition,
    model::{MarkdownNodes, PhaseSection, StepSection},
};

/// Remove one phase at `index` and return its standalone definitions.
pub(in crate::roadmap) fn remove_phase_and_rescue(
    phases: &mut Vec<PhaseSection>,
    index: usize,
) -> Vec<(Node, Option<String>)> {
    let mut phase = phases.remove(index);
    take_phase_definitions(&mut phase)
}

/// Remove one step at `index` and return its standalone definitions.
pub(in crate::roadmap) fn remove_step_and_rescue(
    steps: &mut Vec<StepSection>,
    index: usize,
) -> Vec<(Node, Option<String>)> {
    let mut step = steps.remove(index);
    take_step_definitions(&mut step)
}

/// Remove and return every standalone definition a phase owns.
///
/// Both the phase's own body and trailing blocks and each step's body and
/// trailing blocks are citation source at phase scope. A definition inside a
/// task body belongs to that task and is not taken.
pub(in crate::roadmap) fn take_phase_definitions(
    phase: &mut PhaseSection,
) -> Vec<(Node, Option<String>)> {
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
pub(in crate::roadmap) fn take_step_definitions(
    step: &mut StepSection,
) -> Vec<(Node, Option<String>)> {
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
pub(in crate::roadmap) fn place_phase_definitions(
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

/// Move rescued definitions into the step now at the removed slot, else the
/// phase trailing when the removed step was the last one.
///
/// The slot holds the following step for a deletion and the first replacement
/// step for a replacement. Each definition carries its preserved source, so its
/// bytes are unchanged by the move. They are placed *before* the surviving
/// section's own definitions, because GFM resolves a citation to the first
/// definition with its label; the rescued definitions came from an earlier
/// position, so they must keep that precedence when labels collide.
pub(in crate::roadmap) fn place_rescued_definitions(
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

/// Drain a discarded section's blocks, retaining definitions in render order.
///
/// A definition owns its whole subtree. For example, a quoted definition
/// containing another definition is rescued once, without the quote prefix.
fn take_definitions_with_source(markdown: &mut MarkdownNodes) -> Vec<(Node, Option<String>)> {
    let document = markdown.source();
    let mut taken = Vec::new();
    for (node, source) in markdown.take_nodes_with_source() {
        if is_footnote_definition(&node) {
            taken.push((node, source));
        } else {
            rescue_nested_definitions(node, document.as_deref(), &mut taken);
        }
    }
    taken
}

/// Lift definitions out of discarded containers such as quotes and lists.
///
/// Only section blocks reach this walk. Task-owned definitions leave with
/// their tasks, even if a different task still cites the same label.
fn rescue_nested_definitions(
    mut container: Node,
    document: Option<&str>,
    taken: &mut Vec<(Node, Option<String>)>,
) {
    let Some(children) = container.children_mut() else {
        return;
    };
    for node in children.drain(..) {
        if is_footnote_definition(&node) {
            let source =
                crate::roadmap::definition_source::preserved_definition(&node, document, 0);
            taken.push((node, source));
        } else {
            rescue_nested_definitions(node, document, taken);
        }
    }
}

/// Collect every footnote label defined anywhere inside `step`.
fn collect_step_definition_labels(step: &StepSection, labels: &mut BTreeSet<String>) {
    collect_definition_labels(step.body.nodes(), labels);
    collect_definition_labels(step.trailing.nodes(), labels);
    collect_task_definition_labels(step.tasks(), labels);
}

/// Return every footnote label defined anywhere in `phases`.
pub(in crate::roadmap) fn replacement_phase_labels(phases: &[PhaseSection]) -> BTreeSet<String> {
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
pub(in crate::roadmap) fn replacement_step_labels(steps: &[StepSection]) -> BTreeSet<String> {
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
/// precedence of definitions that share a label. Surviving source lines follow the same
/// splice so that stale definition bytes cannot reappear.
pub(in crate::roadmap) fn retain_unreplaced_definitions(
    rescued: Vec<(Node, Option<String>)>,
    replacement_labels: &BTreeSet<String>,
) -> Vec<(Node, Option<String>)> {
    if replacement_labels.is_empty() {
        return rescued;
    }
    rescued
        .into_iter()
        .flat_map(|(node, source)| {
            let mut sources =
                DefinitionSources::prune(&node, source.as_deref(), replacement_labels);
            let (retained, changed) = prune_replaced_definitions(node, replacement_labels);
            let mut original = source;
            retained.into_iter().map(move |mut survivor| {
                let bytes = if changed {
                    sources.take_pruned(&mut survivor)
                } else {
                    original.take()
                };
                (survivor, bytes)
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "rescue_tests.rs"]
mod tests;
