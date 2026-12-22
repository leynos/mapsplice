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
    SubTaskEntry,
    model::{ItemIdentity, PhaseSection, SourceId, StepSection, TaskEntry},
    model_validation::{
        check_markdown,
        invalid,
        validate_child_correspondence,
        validate_phase_zero_placement,
    },
};
use crate::roadmap::error::RoadmapResult;

impl RoadmapFragment {
    /// Validate a fragment's level, parentage, uniqueness and source scope.
    ///
    /// # Errors
    ///
    /// Returns [`crate::RoadmapError::InvalidRoadmap`] for an empty fragment,
    /// duplicate anchors, a `Target` identity, mixed parents or unaligned
    /// Markdown collections.
    pub(crate) fn validate_well_formed(&self) -> RoadmapResult<()> {
        match self {
            Self::Phase(phases) => validate_phase_fragment(phases),
            Self::Step(steps) => validate_step_fragment(steps),
            Self::Task(tasks) => validate_task_fragment(tasks),
            Self::SubTask(sub_tasks) => validate_sub_task_fragment(sub_tasks),
        }
    }
}

/// Validate a phase fragment.
fn validate_phase_fragment(phases: &[PhaseSection]) -> RoadmapResult<()> {
    if phases.is_empty() {
        return Err(invalid("phase fragment must contain at least one phase"));
    }
    validate_phase_zero_placement(phases)?;
    let mut identities = BTreeSet::new();
    for phase in phases {
        validate_fragment_phase(phase, &mut identities)?;
    }
    Ok(())
}

/// Validate one phase inside a phase fragment.
fn validate_fragment_phase(
    phase: &PhaseSection,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> RoadmapResult<()> {
    check_fragment_identity(identities, phase.identity, "phase")?;
    check_markdown(&phase.title, "phase title")?;
    check_markdown(&phase.body, "phase body")?;
    check_markdown(&phase.trailing, "phase trailing content")?;
    for step in &phase.steps {
        validate_fragment_step(step, identities)?;
    }
    Ok(())
}

/// Validate one step inside a phase fragment.
fn validate_fragment_step(
    step: &StepSection,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> RoadmapResult<()> {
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
) -> RoadmapResult<()> {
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
fn validate_step_fragment(steps: &[StepSection]) -> RoadmapResult<()> {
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
fn validate_task_fragment(tasks: &[TaskEntry]) -> RoadmapResult<()> {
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
fn validate_sub_task_fragment(sub_tasks: &[SubTaskEntry]) -> RoadmapResult<()> {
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

/// Insert one fragment identity and reject a duplicate or target identity.
fn check_fragment_identity(
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
    identity: ItemIdentity,
    level: &str,
) -> RoadmapResult<()> {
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

#[cfg(test)]
mod tests {
    //! Error-path coverage for the fragment boundary validator.

    use super::*;
    use crate::roadmap::{TaskNumber, parse_anchor, parse_fragment};

    #[test]
    fn empty_fragments_are_rejected() {
        for fragment in [
            RoadmapFragment::Phase(Vec::new()),
            RoadmapFragment::Step(Vec::new()),
            RoadmapFragment::Task(Vec::new()),
            RoadmapFragment::SubTask(Vec::new()),
        ] {
            let error = fragment
                .validate_well_formed()
                .expect_err("an empty fragment is not well formed");
            assert!(
                error.to_string().contains("at least one"),
                "unexpected error: {error}"
            );
        }
    }

    #[test]
    #[expect(
        clippy::indexing_slicing,
        reason = "the validation fixture has an exact known shape"
    )]
    fn a_target_identity_in_a_fragment_is_rejected() {
        let mut fragment = parse_fragment("- [ ] 1.1.1. Task.\n").expect("the fixture parses");
        let RoadmapFragment::Task(tasks) = &mut fragment else {
            panic!("the fixture is a task fragment");
        };
        tasks[0].identity.source = SourceId::Target;
        let error = fragment
            .validate_well_formed()
            .expect_err("a fragment may not carry a target identity");

        assert!(
            error.to_string().contains("must carry a fragment identity"),
            "unexpected error: {error}"
        );
    }

    #[test]
    #[expect(
        clippy::indexing_slicing,
        reason = "the validation fixture has an exact known shape"
    )]
    fn duplicate_fragment_anchors_are_rejected() {
        let mut fragment = parse_fragment(concat!("- [ ] 1.1.1. One.\n", "- [ ] 1.1.2. Two.\n",))
            .expect("the fixture parses");
        let RoadmapFragment::Task(tasks) = &mut fragment else {
            panic!("the fixture is a task fragment");
        };
        tasks[1].identity.anchor = tasks[0].identity.anchor;
        let error = fragment
            .validate_well_formed()
            .expect_err("two fragment items may not share one anchor");

        assert!(
            error.to_string().contains("duplicate task anchor"),
            "unexpected error: {error}"
        );
    }

    #[test]
    #[expect(
        clippy::indexing_slicing,
        reason = "the validation fixture has an exact known shape"
    )]
    fn mixed_task_fragment_parents_are_rejected() {
        let mut fragment = parse_fragment(concat!("- [ ] 1.1.1. One.\n", "- [ ] 1.1.2. Two.\n",))
            .expect("the fixture parses");
        let RoadmapFragment::Task(tasks) = &mut fragment else {
            panic!("the fixture is a task fragment");
        };
        let other_step: TaskNumber = match parse_anchor("1.2.1").expect("anchor") {
            RoadmapAnchor::Task(number) => number,
            other => panic!("expected a task anchor, got {other:?}"),
        };
        tasks[1].set_number(other_step);
        let error = fragment
            .validate_well_formed()
            .expect_err("task fragments must share one step");

        assert!(
            error.to_string().contains("tasks from one step"),
            "unexpected error: {error}"
        );
    }
}
