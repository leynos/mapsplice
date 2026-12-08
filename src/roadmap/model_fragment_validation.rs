//! Fragment-boundary validation for roadmap splices.
//!
//! A fragment must be non-empty, use one structural level with one parent,
//! carry fragment-scoped identities and keep every Markdown collection aligned
//! with its preserved source. These are the preconditions the splice
//! operations rely on before they stage a document.

use std::collections::BTreeSet;

use super::{
    RoadmapAnchor,
    RoadmapFragment,
    SourceId,
    SubTaskEntry,
    TaskEntry,
    model::{ItemIdentity, PhaseSection, StepSection},
    model_validation::{check_markdown, invalid},
};
use crate::error::{MapspliceError, Result};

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
