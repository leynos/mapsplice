//! Model-boundary validation for parsed and staged roadmap documents.
//!
//! Parsing constructs the model, but construction alone cannot protect every
//! invariant: a target document can repeat a number, a fragment can repeat an
//! anchor, and a splice can leave a structural child marker without its
//! sub-task. The parser, the command entry point, the pre-commit boundary and
//! the renderer therefore validate the model they are about to trust.
//!
//! [`RoadmapDocument::validate_well_formed`] states the invariants that hold
//! for any accepted document: parent prefixes match, phase zero is unique and
//! first, identities are unique per source, structural child markers correspond
//! exactly to the sub-task vector, and every node collection stays aligned with
//! its preserved source blocks. [`RoadmapDocument::validate_canonical_numbering`]
//! is the stronger post-edit state: phases are contiguous from zero when the
//! first phase is zero and from one otherwise, while descendants are contiguous
//! from one. Input roadmaps may start at zero or at any positive number, so the
//! parser checks only the former invariants; the commit boundary checks both.
//!
//! Fragment validation additionally rejects empty fragments, `SourceId::Target`
//! identities, and siblings that do not share one parent. These are the
//! preconditions every splice operation relies on.

use std::collections::BTreeSet;

use super::{
    RoadmapAnchor,
    RoadmapDocument,
    SubTaskEntry,
    model::{
        ItemIdentity,
        MarkdownNodes,
        PhaseSection,
        SourceId,
        StepSection,
        TaskChild,
        TaskEntry,
    },
};
use crate::roadmap::error::{RoadmapError, RoadmapResult};

impl RoadmapDocument {
    /// Validate hierarchy, identity uniqueness, child correspondence and
    /// source alignment.
    ///
    /// # Errors
    ///
    /// Returns [`RoadmapError::InvalidRoadmap`] naming the first violated
    /// invariant.
    pub(crate) fn validate_well_formed(&self) -> RoadmapResult<()> {
        if self.phases.is_empty() {
            return Err(invalid("roadmap must contain at least one numbered phase"));
        }
        validate_phase_zero_placement(&self.phases)?;
        check_markdown(&self.preamble, "preamble")?;
        let mut identities = BTreeSet::new();
        for phase in &self.phases {
            validate_document_phase(phase, &mut identities)?;
        }
        Ok(())
    }

    /// Validate that every structural level is numbered contiguously.
    ///
    /// Phases start at zero when the first phase is zero and at one otherwise;
    /// steps, tasks, and sub-tasks always start at one.
    ///
    /// # Errors
    ///
    /// Returns [`RoadmapError::InvalidRoadmap`] at the first gap, duplicate
    /// or out-of-order number.
    pub(crate) fn validate_canonical_numbering(&self) -> RoadmapResult<()> {
        let first = usize::from(!self.starts_at_zero());
        for (phase_index, phase) in self.phases.iter().enumerate() {
            check_number(phase.number.get(), phase_index + first, "phase")?;
            phase.validate_children()?;
        }
        Ok(())
    }
}

impl RoadmapDocument {
    /// The first phase fixes the numbering origin for this document.
    pub(super) fn starts_at_zero(&self) -> bool {
        self.phases
            .first()
            .is_some_and(|phase| phase.number.get() == 0)
    }
}

/// Require phase 0, when present, to be unique and the first phase.
///
/// Documents and phase fragments share this boundary: a zero phase is an
/// explicit numbering origin, never an ordinary slot that renumbering could
/// silently normalize into phase 1 or move behind a positive phase.
pub(super) fn validate_phase_zero_placement(phases: &[PhaseSection]) -> RoadmapResult<()> {
    let zero_count = phases
        .iter()
        .filter(|phase| phase.number.get() == 0)
        .count();
    if zero_count > 1 {
        return Err(invalid("phase 0 may appear only once"));
    }
    if zero_count == 1 && phases.first().is_some_and(|phase| phase.number.get() != 0) {
        return Err(invalid("phase 0 must be the first phase"));
    }
    Ok(())
}

/// A structural level whose children can be checked for canonical numbering.
trait CanonicalNode {
    /// Return the rendered anchor used in parent-mismatch diagnostics.
    fn anchor_text(&self) -> String;

    /// Return the structural level name used in diagnostics.
    fn level_name() -> &'static str;

    /// Validate this node's direct children and their descendants.
    fn validate_children(&self) -> RoadmapResult<()>;
}

/// A numbered child that must be contiguous and belong to its parent.
trait CanonicalChild<Parent: CanonicalNode>: CanonicalNode {
    /// Return this child's one-based ordinal within its parent.
    fn ordinal(&self) -> u32;

    /// Return whether this child names the supplied parent.
    fn belongs_to(&self, parent: &Parent) -> bool;
}

/// Validate a contiguous child sequence and recurse into each child.
fn validate_child_sequence<Parent, Child>(
    parent: &Parent,
    children: &[Child],
    level: &str,
) -> RoadmapResult<()>
where
    Parent: CanonicalNode,
    Child: CanonicalChild<Parent>,
{
    for (index, child) in children.iter().enumerate() {
        check_number(child.ordinal(), index + 1, level)?;
        if !child.belongs_to(parent) {
            return Err(invalid(&format!(
                "{level} `{}` does not belong to {} `{}`",
                child.anchor_text(),
                Parent::level_name(),
                parent.anchor_text()
            )));
        }
        child.validate_children()?;
    }
    Ok(())
}

impl CanonicalNode for PhaseSection {
    fn anchor_text(&self) -> String { self.number.to_string() }

    fn level_name() -> &'static str { "phase" }

    fn validate_children(&self) -> RoadmapResult<()> {
        validate_child_sequence(self, &self.steps, "step")
    }
}

impl CanonicalNode for StepSection {
    fn anchor_text(&self) -> String { self.number.to_string() }

    fn level_name() -> &'static str { "step" }

    fn validate_children(&self) -> RoadmapResult<()> {
        validate_child_sequence(self, self.tasks(), "task")
    }
}

impl CanonicalNode for TaskEntry {
    fn anchor_text(&self) -> String { self.number().to_string() }

    fn level_name() -> &'static str { "task" }

    fn validate_children(&self) -> RoadmapResult<()> {
        validate_child_sequence(self, self.sub_tasks(), "sub-task")
    }
}

impl CanonicalNode for SubTaskEntry {
    fn anchor_text(&self) -> String { self.number.to_string() }

    fn level_name() -> &'static str { "sub-task" }

    fn validate_children(&self) -> RoadmapResult<()> { Ok(()) }
}

impl CanonicalChild<PhaseSection> for StepSection {
    fn ordinal(&self) -> u32 { self.number.step() }

    fn belongs_to(&self, parent: &PhaseSection) -> bool { self.number.phase() == parent.number }
}

impl CanonicalChild<StepSection> for TaskEntry {
    fn ordinal(&self) -> u32 { self.number().task() }

    fn belongs_to(&self, parent: &StepSection) -> bool {
        self.number().step_number() == parent.number
    }
}

impl CanonicalChild<TaskEntry> for SubTaskEntry {
    fn ordinal(&self) -> u32 { self.number.sub_task() }

    fn belongs_to(&self, parent: &TaskEntry) -> bool {
        self.number.task_number() == parent.number()
    }
}

/// Validate one phase of a document.
fn validate_document_phase(
    phase: &PhaseSection,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> RoadmapResult<()> {
    check_markdown(&phase.title, "phase title")?;
    check_markdown(&phase.body, "phase body")?;
    check_markdown(&phase.trailing, "phase trailing content")?;
    check_identity(identities, phase.identity, "phase")?;
    for step in &phase.steps {
        validate_step(step, phase, identities)?;
    }
    Ok(())
}

/// Validate one step, its tasks and their children.
fn validate_step(
    step: &StepSection,
    phase: &PhaseSection,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> RoadmapResult<()> {
    check_markdown(&step.title, "step title")?;
    check_markdown(&step.body, "step body")?;
    check_markdown(&step.trailing, "step trailing content")?;
    check_identity(identities, step.identity, "step")?;
    if step.number.phase() != phase.number {
        return Err(invalid(&format!(
            "step `{}` does not belong to phase `{}`",
            step.number, phase.number
        )));
    }
    for task in step.tasks() {
        validate_task(task, step, identities)?;
    }
    Ok(())
}

/// Validate one task, its sub-tasks and the structural child sequence.
fn validate_task(
    task: &TaskEntry,
    step: &StepSection,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> RoadmapResult<()> {
    check_markdown(&task.summary, "task summary")?;
    check_identity(identities, task.identity, "task")?;
    if task.number().step_number() != step.number {
        return Err(invalid(&format!(
            "task `{}` does not belong to step `{}`",
            task.number(),
            step.number
        )));
    }
    for body in task.body_children() {
        check_markdown(body, "task body")?;
    }
    for sub_task in task.sub_tasks() {
        validate_sub_task(sub_task, task, identities)?;
    }
    validate_child_correspondence(task)
}

/// Validate one sub-task's identity, parent and node alignment.
fn validate_sub_task(
    sub_task: &SubTaskEntry,
    task: &TaskEntry,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> RoadmapResult<()> {
    check_markdown(&sub_task.summary, "sub-task summary")?;
    check_markdown(&sub_task.body, "sub-task body")?;
    check_identity(identities, sub_task.identity, "sub-task")?;
    if sub_task.number.task_number() != task.number() {
        return Err(invalid(&format!(
            "sub-task `{}` does not belong to task `{}`",
            sub_task.number,
            task.number()
        )));
    }
    Ok(())
}

/// Require exactly one structural marker per sub-task, in the same order.
pub(super) fn validate_child_correspondence(task: &TaskEntry) -> RoadmapResult<()> {
    let markers = task
        .children()
        .iter()
        .filter_map(|child| match child {
            TaskChild::Body(_) => None,
            TaskChild::SubTask(identity) => Some(*identity),
        })
        .collect::<Vec<_>>();
    let sub_tasks = task
        .sub_tasks()
        .iter()
        .map(|sub_task| sub_task.identity)
        .collect::<Vec<_>>();
    if markers == sub_tasks {
        Ok(())
    } else {
        Err(invalid(&format!(
            "task `{}` has inconsistent structural sub-task children",
            task.number()
        )))
    }
}

/// Insert one document identity and reject a duplicate.
fn check_identity(
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
    identity: ItemIdentity,
    level: &str,
) -> RoadmapResult<()> {
    if identity.source != SourceId::Target {
        return Err(invalid(&format!(
            "document {level} `{}` must carry a target identity",
            identity.anchor
        )));
    }
    if !identities.insert((identity.source, identity.anchor)) {
        return Err(invalid(&format!(
            "duplicate {level} identity `{}` in one source",
            identity.anchor
        )));
    }
    Ok(())
}

/// Require a number to equal its one-based position.
fn check_number(actual: u32, expected_index: usize, level: &str) -> RoadmapResult<()> {
    let expected = u32::try_from(expected_index).map_err(|_| {
        invalid(&format!(
            "{level} count exceeds the supported numbering range"
        ))
    })?;
    if actual == expected {
        Ok(())
    } else {
        Err(invalid(&format!(
            "{level} `{actual}` is not the expected canonical number `{expected}`"
        )))
    }
}

/// Require a node collection and its preserved-source collection to align.
pub(super) fn check_markdown(markdown: &MarkdownNodes, what: &str) -> RoadmapResult<()> {
    if markdown.is_aligned() {
        Ok(())
    } else {
        Err(invalid(&format!(
            "{what} has misaligned nodes and original source blocks"
        )))
    }
}

/// Construct a roadmap validation error.
pub(super) fn invalid(message: &str) -> RoadmapError {
    RoadmapError::InvalidRoadmap {
        message: message.to_owned(),
        location: None,
    }
}

#[cfg(test)]
#[path = "model_validation_tests.rs"]
mod tests;
