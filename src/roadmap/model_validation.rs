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
    RoadmapFragment,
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
            check_markdown(&phase.title, "phase title")?;
            check_markdown(&phase.body, "phase body")?;
            check_markdown(&phase.trailing, "phase trailing content")?;
            check_identity(&mut identities, phase.identity, "phase")?;
            for step in &phase.steps {
                validate_step(step, phase, &mut identities)?;
            }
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
            for (step_index, step) in phase.steps.iter().enumerate() {
                check_number(step.number.step(), step_index + 1, "step")?;
                if step.number.phase() != phase.number {
                    return Err(invalid(&format!(
                        "step `{}` does not belong to phase `{}`",
                        step.number, phase.number
                    )));
                }
                for (task_index, task) in step.tasks().iter().enumerate() {
                    check_number(task.number().task(), task_index + 1, "task")?;
                    if task.number().step_number() != step.number {
                        return Err(invalid(&format!(
                            "task `{}` does not belong to step `{}`",
                            task.number(),
                            step.number
                        )));
                    }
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
                }
            }
        }
        Ok(())
    }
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
fn validate_child_correspondence(task: &TaskEntry) -> Result<()> {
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

impl RoadmapFragment {
    /// Validate a fragment's level, parentage, uniqueness and source scope.
    ///
    /// # Errors
    ///
    /// Returns [`MapspliceError::InvalidRoadmap`] for an empty fragment,
    /// duplicate anchors, a `Target` identity, mixed parents or unaligned
    /// Markdown collections.
    pub(crate) fn validate_well_formed(&self) -> Result<()> {
        match self {
            Self::Phase(phases) => validate_phase_fragment(phases),
            Self::Step(steps) => validate_step_fragment(steps),
            Self::Task(tasks) => validate_task_fragment(tasks),
            Self::SubTask(sub_tasks) => validate_sub_task_fragment(sub_tasks),
        }
    }
}

/// Validate a phase fragment.
fn validate_phase_fragment(phases: &[PhaseSection]) -> Result<()> {
    if phases.is_empty() {
        return Err(invalid("phase fragment must contain at least one phase"));
    }
    let mut identities = BTreeSet::new();
    for phase in phases {
        check_fragment_identity(&mut identities, phase.identity, "phase")?;
        check_markdown(&phase.title, "phase title")?;
        check_markdown(&phase.body, "phase body")?;
        check_markdown(&phase.trailing, "phase trailing content")?;
        for step in &phase.steps {
            validate_fragment_step(step, &mut identities)?;
        }
    }
    Ok(())
}

/// Validate one step inside a phase fragment.
fn validate_fragment_step(
    step: &StepSection,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> Result<()> {
    check_fragment_identity(identities, step.identity, "step")?;
    check_markdown(&step.title, "step title")?;
    check_markdown(&step.body, "step body")?;
    check_markdown(&step.trailing, "step trailing content")?;
    for task in step.tasks() {
        validate_fragment_task(task, identities)?;
    }
    Ok(())
}

/// Validate one task inside a fragment.
fn validate_fragment_task(
    task: &TaskEntry,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> Result<()> {
    check_fragment_identity(identities, task.identity, "task")?;
    check_markdown(&task.summary, "task summary")?;
    for body in task.body_children() {
        check_markdown(body, "task body")?;
    }
    for sub_task in task.sub_tasks() {
        check_fragment_identity(identities, sub_task.identity, "sub-task")?;
        check_markdown(&sub_task.summary, "sub-task summary")?;
        check_markdown(&sub_task.body, "sub-task body")?;
    }
    validate_child_correspondence(task)
}

/// Validate a step fragment.
fn validate_step_fragment(steps: &[StepSection]) -> Result<()> {
    let Some(first) = steps.first() else {
        return Err(invalid("step fragment must contain at least one step"));
    };
    let mut identities = BTreeSet::new();
    for step in steps {
        if step.number.phase() != first.number.phase() {
            return Err(invalid("step fragments must contain steps from one phase"));
        }
        validate_fragment_step(step, &mut identities)?;
    }
    Ok(())
}

/// Validate a task fragment.
fn validate_task_fragment(tasks: &[TaskEntry]) -> Result<()> {
    let Some(first) = tasks.first() else {
        return Err(invalid("task fragment must contain at least one task"));
    };
    let mut identities = BTreeSet::new();
    for task in tasks {
        if task.number().step_number() != first.number().step_number() {
            return Err(invalid("task fragments must contain tasks from one step"));
        }
        validate_fragment_task(task, &mut identities)?;
    }
    Ok(())
}

/// Validate an addendum sub-task fragment.
fn validate_sub_task_fragment(sub_tasks: &[SubTaskEntry]) -> Result<()> {
    let Some(first) = sub_tasks.first() else {
        return Err(invalid(
            "sub-task fragment must contain at least one sub-task",
        ));
    };
    let mut identities = BTreeSet::new();
    for sub_task in sub_tasks {
        if sub_task.number.task_number() != first.number.task_number() {
            return Err(invalid(
                "sub-task fragments must contain sub-tasks from one task",
            ));
        }
        check_fragment_identity(&mut identities, sub_task.identity, "sub-task")?;
        check_markdown(&sub_task.summary, "sub-task summary")?;
        check_markdown(&sub_task.body, "sub-task body")?;
    }
    Ok(())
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

/// Insert one fragment identity and reject a duplicate or target identity.
fn check_fragment_identity(
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
    identity: ItemIdentity,
    level: &str,
) -> Result<()> {
    if identity.source != SourceId::Fragment {
        return Err(invalid(&format!(
            "fragment {level} `{}` must carry a fragment identity",
            identity.anchor
        )));
    }
    if !identities.insert((identity.source, identity.anchor)) {
        return Err(invalid(&format!(
            "duplicate {level} anchor `{}` in one fragment",
            identity.anchor
        )));
    }
    Ok(())
}

/// Require a number to equal its one-based position.
fn check_number(actual: u32, expected: usize, level: &str) -> Result<()> {
    let expected = u32::try_from(expected).map_err(|_| {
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
fn check_markdown(markdown: &MarkdownNodes, what: &str) -> Result<()> {
    if markdown.is_aligned() {
        Ok(())
    } else {
        Err(invalid(&format!(
            "{what} has misaligned nodes and original source blocks"
        )))
    }
}

/// Construct a roadmap validation error.
fn invalid(message: &str) -> MapspliceError {
    MapspliceError::InvalidRoadmap {
        message: message.to_owned(),
        location: None,
    }
}
