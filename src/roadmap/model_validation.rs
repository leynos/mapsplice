//! Model-boundary validation for parsed and staged roadmap documents.
//!
//! Parsing constructs the model, but construction alone cannot protect every
//! invariant: a target document can repeat a number, a fragment can repeat an
//! anchor, and a splice can leave a structural child marker without its
//! sub-task. The parser, the command entry point, the pre-commit boundary and
//! the renderer therefore validate the model they are about to trust.
//!
//! [`RoadmapDocument::validate_well_formed`] states the invariants that hold
//! for any accepted document: parent prefixes match, identities are unique per
//! source, structural child markers correspond exactly to the sub-task vector,
//! and every node collection stays aligned with its preserved source blocks.
//! [`RoadmapDocument::validate_canonical_numbering`] is the stronger post-edit
//! state: each structural level is contiguous from one. Input roadmaps may
//! begin at any number, so the parser checks only the former; the commit
//! boundary checks both.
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
use crate::error::{MapspliceError, Result};

impl RoadmapDocument {
    /// Validate hierarchy, identity uniqueness, child correspondence and
    /// source alignment.
    ///
    /// # Errors
    ///
    /// Returns [`MapspliceError::InvalidRoadmap`] naming the first violated
    /// invariant.
    pub(crate) fn validate_well_formed(&self) -> Result<()> {
        if self.phases.is_empty() {
            return Err(invalid("roadmap must contain at least one numbered phase"));
        }
        check_markdown(&self.preamble, "preamble")?;
        let mut identities = BTreeSet::new();
        for phase in &self.phases {
            validate_document_phase(phase, &mut identities)?;
        }
        Ok(())
    }

    /// Validate that every structural level is numbered contiguously from one.
    ///
    /// # Errors
    ///
    /// Returns [`MapspliceError::InvalidRoadmap`] at the first gap, duplicate
    /// or out-of-order number.
    pub(crate) fn validate_canonical_numbering(&self) -> Result<()> {
        for (phase_index, phase) in self.phases.iter().enumerate() {
            check_number(phase.number.get(), phase_index + 1, "phase")?;
            validate_canonical_steps(phase)?;
        }
        Ok(())
    }
}

/// Validate contiguously numbered steps within one phase.
fn validate_canonical_steps(phase: &PhaseSection) -> Result<()> {
    for (step_index, step) in phase.steps.iter().enumerate() {
        check_number(step.number.step(), step_index + 1, "step")?;
        if step.number.phase() != phase.number {
            return Err(invalid(&format!(
                "step `{}` does not belong to phase `{}`",
                step.number, phase.number
            )));
        }
        validate_canonical_tasks(step)?;
    }
    Ok(())
}

/// Validate contiguously numbered tasks within one step.
fn validate_canonical_tasks(step: &StepSection) -> Result<()> {
    for (task_index, task) in step.tasks().iter().enumerate() {
        check_number(task.number().task(), task_index + 1, "task")?;
        if task.number().step_number() != step.number {
            return Err(invalid(&format!(
                "task `{}` does not belong to step `{}`",
                task.number(),
                step.number
            )));
        }
        validate_canonical_sub_tasks(task)?;
    }
    Ok(())
}

/// Validate contiguously numbered sub-tasks within one task.
fn validate_canonical_sub_tasks(task: &TaskEntry) -> Result<()> {
    for (sub_task_index, sub_task) in task.sub_tasks().iter().enumerate() {
        check_number(sub_task.number.sub_task(), sub_task_index + 1, "sub-task")?;
        if sub_task.number.task_number() != task.number() {
            return Err(invalid(&format!(
                "sub-task `{}` does not belong to task `{}`",
                sub_task.number,
                task.number()
            )));
        }
    }
    Ok(())
}

/// Validate one phase of a document.
fn validate_document_phase(
    phase: &PhaseSection,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> Result<()> {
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
) -> Result<()> {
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
) -> Result<()> {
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
) -> Result<()> {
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
pub(super) fn validate_child_correspondence(task: &TaskEntry) -> Result<()> {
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
) -> Result<()> {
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
fn check_number(actual: u32, expected_index: usize, level: &str) -> Result<()> {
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
pub(super) fn check_markdown(markdown: &MarkdownNodes, what: &str) -> Result<()> {
    if markdown.is_aligned() {
        Ok(())
    } else {
        Err(invalid(&format!(
            "{what} has misaligned nodes and original source blocks"
        )))
    }
}

/// Construct a roadmap validation error.
pub(super) fn invalid(message: &str) -> MapspliceError {
    MapspliceError::InvalidRoadmap {
        message: message.to_owned(),
        location: None,
    }
}

#[cfg(test)]
mod tests {
    //! Error-path coverage for the document boundary validator.

    use super::*;
    use crate::roadmap::{PhaseNumber, StepNumber, TaskNumber, parse_roadmap};

    /// A valid document with one task and one sub-task.
    fn document() -> RoadmapDocument {
        parse_roadmap(concat!(
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task.\n",
            "  - [ ] 1.1.1.1. Sub-task.\n",
        ))
        .expect("the fixture should parse")
    }

    #[test]
    fn an_empty_document_is_rejected() {
        let error = RoadmapDocument::new()
            .validate_well_formed()
            .expect_err("an empty document is not well formed");

        assert!(
            error.to_string().contains("at least one numbered phase"),
            "unexpected error: {error}"
        );
    }

    #[test]
    #[expect(
        clippy::indexing_slicing,
        reason = "the validation fixture has an exact known shape"
    )]
    fn a_mismatched_step_parent_is_rejected() {
        let mut roadmap = document();
        roadmap.phases[0].steps[0].number =
            StepNumber::new(PhaseNumber::new(2).expect("positive phase"), 1)
                .expect("positive step");
        let error = roadmap
            .validate_well_formed()
            .expect_err("a step under the wrong phase is not well formed");

        assert!(
            error.to_string().contains("does not belong to phase"),
            "unexpected error: {error}"
        );
    }

    #[test]
    #[expect(
        clippy::indexing_slicing,
        reason = "the validation fixture has an exact known shape"
    )]
    fn a_mismatched_task_parent_is_rejected() {
        let mut roadmap = document();
        let step = StepNumber::new(PhaseNumber::new(2).expect("positive phase"), 1)
            .expect("positive step");
        roadmap.phases[0].steps[0].tasks_mut()[0].number =
            TaskNumber::new(step, 1).expect("positive task");
        let error = roadmap
            .validate_well_formed()
            .expect_err("a task under the wrong step is not well formed");

        assert!(
            error.to_string().contains("does not belong to step"),
            "unexpected error: {error}"
        );
    }

    #[test]
    #[expect(
        clippy::indexing_slicing,
        reason = "the validation fixture has an exact known shape"
    )]
    fn a_duplicate_task_identity_is_rejected() {
        let mut roadmap = document();
        let duplicate = roadmap.phases[0].steps[0].tasks()[0].clone();
        roadmap.phases[0].steps[0].tasks_mut().push(duplicate);
        let error = roadmap
            .validate_well_formed()
            .expect_err("two tasks may not share one identity");

        assert!(
            error.to_string().contains("duplicate task identity"),
            "unexpected error: {error}"
        );
    }

    #[test]
    #[expect(
        clippy::indexing_slicing,
        reason = "the validation fixture has an exact known shape"
    )]
    fn an_orphaned_structural_child_is_rejected() {
        let mut roadmap = document();
        roadmap.phases[0].steps[0].tasks_mut()[0].remove_sub_task_without_child_update_for_test(0);
        let error = roadmap
            .validate_well_formed()
            .expect_err("the child marker outlives its sub-task");

        assert!(
            error
                .to_string()
                .contains("inconsistent structural sub-task children"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn canonical_numbering_rejects_a_non_contiguous_document() {
        let roadmap = parse_roadmap(concat!(
            "## 8. Phase\n\n",
            "### 8.2. Step\n\n",
            "- [ ] 8.2.3. Task.\n",
        ))
        .expect("a non-canonical input may parse");

        let error = roadmap
            .validate_canonical_numbering()
            .expect_err("the input numbering is not canonical");

        assert!(
            error
                .to_string()
                .contains("not the expected canonical number"),
            "unexpected error: {error}"
        );
    }
}
