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
    model::{ItemIdentity, MarkdownNodes, PhaseSection, SourceId, StepSection, TaskEntry},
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
    validate_phase_zero_placement(phases)?;
    validate_fragment_group(
        phases,
        FragmentGroupMessages {
            empty: "phase fragment must contain at least one phase",
            parent: "",
        },
        |_, _| true,
        validate_fragment_section,
    )
}

/// Fields shared by phase and step sections inside fragments.
trait FragmentSection {
    /// Return the section's identity in its declaring source.
    fn identity(&self) -> ItemIdentity;

    /// Return the structural level name used in diagnostics.
    fn level_name() -> &'static str;

    /// Return the title Markdown collection.
    fn title(&self) -> &MarkdownNodes;

    /// Return the body Markdown collection.
    fn body(&self) -> &MarkdownNodes;

    /// Return the trailing Markdown collection.
    fn trailing(&self) -> &MarkdownNodes;

    /// Validate the section's direct children.
    fn validate_children(
        &self,
        identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
    ) -> RoadmapResult<()>;
}

impl FragmentSection for PhaseSection {
    fn identity(&self) -> ItemIdentity { self.identity }

    fn level_name() -> &'static str { "phase" }

    fn title(&self) -> &MarkdownNodes { &self.title }

    fn body(&self) -> &MarkdownNodes { &self.body }

    fn trailing(&self) -> &MarkdownNodes { &self.trailing }

    fn validate_children(
        &self,
        identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
    ) -> RoadmapResult<()> {
        for step in &self.steps {
            validate_fragment_section(step, identities)?;
        }
        Ok(())
    }
}

impl FragmentSection for StepSection {
    fn identity(&self) -> ItemIdentity { self.identity }

    fn level_name() -> &'static str { "step" }

    fn title(&self) -> &MarkdownNodes { &self.title }

    fn body(&self) -> &MarkdownNodes { &self.body }

    fn trailing(&self) -> &MarkdownNodes { &self.trailing }

    fn validate_children(
        &self,
        identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
    ) -> RoadmapResult<()> {
        for task in self.tasks() {
            validate_fragment_task(task, identities)?;
        }
        Ok(())
    }
}

/// Validate one phase or step section inside a fragment.
fn validate_fragment_section<Section: FragmentSection>(
    section: &Section,
    identities: &mut BTreeSet<(SourceId, RoadmapAnchor)>,
) -> RoadmapResult<()> {
    let level = Section::level_name();
    check_fragment_identity(identities, section.identity(), level)?;
    check_markdown(section.title(), &format!("{level} title"))?;
    check_markdown(section.body(), &format!("{level} body"))?;
    check_markdown(section.trailing(), &format!("{level} trailing content"))?;
    section.validate_children(identities)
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

/// Diagnostic messages for one non-empty sibling group.
#[derive(Clone, Copy)]
struct FragmentGroupMessages<'a> {
    /// Error when the group is empty.
    empty: &'a str,
    /// Error when a member does not share the first member's parent.
    parent: &'a str,
}

/// Validate a non-empty sibling group that optionally shares one parent.
fn validate_fragment_group<T>(
    items: &[T],
    messages: FragmentGroupMessages<'_>,
    same_parent: impl Fn(&T, &T) -> bool,
    validate_item: impl Fn(&T, &mut BTreeSet<(SourceId, RoadmapAnchor)>) -> RoadmapResult<()>,
) -> RoadmapResult<()> {
    let Some(first) = items.first() else {
        return Err(invalid(messages.empty));
    };
    let mut identities = BTreeSet::new();
    for item in items {
        if !same_parent(item, first) {
            return Err(invalid(messages.parent));
        }
        validate_item(item, &mut identities)?;
    }
    Ok(())
}

/// Validate a step fragment.
fn validate_step_fragment(steps: &[StepSection]) -> RoadmapResult<()> {
    validate_fragment_group(
        steps,
        FragmentGroupMessages {
            empty: "step fragment must contain at least one step",
            parent: "step fragments must contain steps from one phase",
        },
        |step, first| step.number.phase() == first.number.phase(),
        validate_fragment_section,
    )
}

/// Validate a task fragment.
fn validate_task_fragment(tasks: &[TaskEntry]) -> RoadmapResult<()> {
    validate_fragment_group(
        tasks,
        FragmentGroupMessages {
            empty: "task fragment must contain at least one task",
            parent: "task fragments must contain tasks from one step",
        },
        |task, first| task.number().step_number() == first.number().step_number(),
        validate_fragment_task,
    )
}

/// Validate an addendum sub-task fragment.
fn validate_sub_task_fragment(sub_tasks: &[SubTaskEntry]) -> RoadmapResult<()> {
    validate_fragment_group(
        sub_tasks,
        FragmentGroupMessages {
            empty: "sub-task fragment must contain at least one sub-task",
            parent: "sub-task fragments must contain sub-tasks from one task",
        },
        |sub_task, first| sub_task.number.task_number() == first.number.task_number(),
        |sub_task, identities| {
            check_fragment_identity(identities, sub_task.identity, "sub-task")?;
            check_markdown(&sub_task.summary, "sub-task summary")?;
            check_markdown(&sub_task.body, "sub-task body")
        },
    )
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
