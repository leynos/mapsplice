//! Renumbering and dependency rewrite support.

use super::{
    super::{
        PhaseNumber,
        RoadmapAnchor,
        RoadmapDocument,
        StepNumber,
        SubTaskNumber,
        TaskNumber,
        model::{ItemIdentity, MarkdownNodes, RenumberPlan, SourceId, SubTaskEntry, TaskEntry},
        preservation_events::{PreservationInvalidationReason, PreservationReport},
    },
    dependency_visitor::{DependencyVisitMode, visit_dependency_nodes},
    edit_report::AnchorlessClause,
};
use crate::roadmap::{
    error::{RoadmapError, RoadmapResult},
    source_location::SourceLocation,
};

/// Mutable state shared by one dependency-rewrite traversal.
struct DependencyRewriteContext<'plan> {
    /// Completed anchor remapping plan for this traversal.
    plan: &'plan RenumberPlan,
    /// Count of dependency references changed so far.
    rewrite_count: u64,
    /// Referenced anchors with no mapping found so far.
    unresolved: Vec<RoadmapAnchor>,
    /// Source location of the first unresolved reference.
    unresolved_location: Option<SourceLocation>,
    /// Source location of the first unsupported internal-reference range.
    unsupported_range_location: Option<SourceLocation>,
    /// Anchorless clauses collected so far.
    anchorless: Vec<AnchorlessClause>,
}

impl<'plan> DependencyRewriteContext<'plan> {
    /// Create an empty traversal context for the supplied renumbering plan.
    const fn new(plan: &'plan RenumberPlan) -> Self {
        Self {
            plan,
            rewrite_count: 0,
            unresolved: Vec::new(),
            unresolved_location: None,
            unsupported_range_location: None,
            anchorless: Vec::new(),
        }
    }
}

/// Identity of the roadmap item whose dependency regions are being visited.
///
/// The preamble has no owning item, so its owner carries no identity or number
/// and is attributed to the target document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ClauseOwner {
    /// Containing item's identity, or `None` for the preamble.
    identity: Option<ItemIdentity>,
    /// Containing item's number after the edit, or `None` for the preamble.
    current: Option<RoadmapAnchor>,
}

impl ClauseOwner {
    /// Owner of the preamble, which has no numbered item.
    const fn preamble() -> Self {
        Self {
            identity: None,
            current: None,
        }
    }

    /// Owner of one numbered item parsed from its identity's source document.
    const fn item(identity: ItemIdentity, current: RoadmapAnchor) -> Self {
        Self {
            identity: Some(identity),
            current: Some(current),
        }
    }

    /// Source document used to resolve the plan and locate diagnostics.
    const fn source(self) -> SourceId {
        match self.identity {
            Some(identity) => identity.source,
            None => SourceId::Target,
        }
    }
}

/// Renumber every roadmap item and return the old-to-new mapping.
pub(super) fn renumber_document(
    roadmap: &mut RoadmapDocument,
    report: &mut PreservationReport,
) -> RoadmapResult<RenumberPlan> {
    let mut plan = RenumberPlan::default();

    for (phase_index, phase) in roadmap.phases.iter_mut().enumerate() {
        let new_phase = PhaseNumber::new(to_number(phase_index + 1, "phase")?)?;
        plan.record_mapping(
            phase.identity.source,
            phase.identity.anchor,
            new_phase.into(),
        )?;
        phase.number = new_phase;

        for (step_index, step) in phase.steps.iter_mut().enumerate() {
            let new_step = StepNumber::new(new_phase, to_number(step_index + 1, "step")?)?;
            plan.record_mapping(step.identity.source, step.identity.anchor, new_step.into())?;
            if step.number != new_step {
                step.clear_task_list_source();
            }
            step.number = new_step;
            renumber_step_tasks(&mut step.tasks, new_step, &mut plan, report)?;
        }
    }

    Ok(plan)
}

/// Renumber tasks in one step and invalidate only tasks whose own number changes.
///
/// Returns an error when the collection exceeds the supported roadmap number
/// range.
fn renumber_step_tasks(
    tasks: &mut [TaskEntry],
    new_step: StepNumber,
    plan: &mut RenumberPlan,
    report: &mut PreservationReport,
) -> RoadmapResult<()> {
    for (task_index, task) in tasks.iter_mut().enumerate() {
        let new_task = TaskNumber::new(new_step, to_number(task_index + 1, "task")?)?;
        plan.record_mapping(task.identity.source, task.identity.anchor, new_task.into())?;
        if task.number != new_task && task.set_number(new_task) {
            report.record_invalidation(PreservationInvalidationReason::Renumber);
        }
        renumber_sub_tasks(task, new_task, plan, report)?;
    }
    Ok(())
}

/// Renumber a task's sub-tasks and invalidate changed descendants and parents.
///
/// Returns an error when the sub-task collection exceeds the supported number
/// range.
fn renumber_sub_tasks(
    task: &mut TaskEntry,
    new_task: TaskNumber,
    plan: &mut RenumberPlan,
    report: &mut PreservationReport,
) -> RoadmapResult<()> {
    let mut descendants_changed = false;
    for (sub_task_index, sub_task) in task.sub_tasks_mut().iter_mut().enumerate() {
        let new_sub_task =
            SubTaskNumber::new(new_task, to_number(sub_task_index + 1, "sub-task")?)?;
        plan.record_mapping(
            sub_task.identity.source,
            sub_task.identity.anchor,
            new_sub_task.into(),
        )?;
        if sub_task.number != new_sub_task && sub_task.clear_original_source() {
            report.record_invalidation(PreservationInvalidationReason::Renumber);
            descendants_changed = true;
        }
        sub_task.number = new_sub_task;
    }
    if descendants_changed && task.clear_original_source() {
        report.record_invalidation(PreservationInvalidationReason::Renumber);
    }
    Ok(())
}

/// Rewrite anchor-like text references using a completed renumbering plan.
///
/// Every region this traversal visits is also diagnosed: anchorless `Requires`
/// keywords are collected in the same pass, so a region added to rewriting is
/// automatically in scope for warnings. Returns the rewrite count together with
/// the anchorless clauses in D7 document order.
pub(super) fn rewrite_dependencies(
    roadmap: &mut RoadmapDocument,
    plan: &RenumberPlan,
    report: &mut PreservationReport,
) -> RoadmapResult<(u64, Vec<AnchorlessClause>)> {
    let mut context = DependencyRewriteContext::new(plan);
    rewrite_markdown_nodes(&mut roadmap.preamble, ClauseOwner::preamble(), &mut context);

    for phase in &mut roadmap.phases {
        let phase_owner = ClauseOwner::item(phase.identity, phase.number.into());
        rewrite_markdown_nodes(&mut phase.title, phase_owner, &mut context);
        rewrite_markdown_nodes(&mut phase.body, phase_owner, &mut context);
        rewrite_markdown_nodes(&mut phase.trailing, phase_owner, &mut context);
        for step in &mut phase.steps {
            let step_owner = ClauseOwner::item(step.identity, step.number.into());
            rewrite_markdown_nodes(&mut step.title, step_owner, &mut context);
            rewrite_markdown_nodes(&mut step.body, step_owner, &mut context);
            rewrite_markdown_nodes(&mut step.trailing, step_owner, &mut context);
            let before_tasks = context.rewrite_count;
            for task in &mut step.tasks {
                rewrite_task_entry(task, &mut context, report);
            }
            if context.rewrite_count > before_tasks {
                step.clear_task_list_source();
            }
        }
    }
    if let Some(location) = context.unsupported_range_location {
        return Err(RoadmapError::InvalidRoadmap {
            message: concat!(
                "an internal reference range such as `H4-H5` is not supported; name each ",
                "reference separately"
            )
            .to_owned(),
            location: Some(location),
        });
    }
    if let Some(anchor) = context.unresolved.into_iter().next() {
        return Err(RoadmapError::DanglingDependency {
            anchor,
            location: context.unresolved_location,
        });
    }
    let mut anchorless = context.anchorless;
    anchorless.sort_by_key(anchorless_order_key);
    Ok((context.rewrite_count, anchorless))
}

/// Order anchorless clauses by the D7 key: preamble first, then post-edit
/// numeric components, then source line and column.
fn anchorless_order_key(clause: &AnchorlessClause) -> (u8, [u32; 4], usize, usize) {
    let preamble = u8::from(clause.current.is_some());
    let components = clause.current.map_or([0; 4], anchor_components);
    let (line, column) = clause
        .location
        .map_or((usize::MAX, usize::MAX), |location| {
            (location.line, location.column)
        });
    (preamble, components, line, column)
}

/// Return the numeric components of an anchor padded to four levels.
const fn anchor_components(anchor: RoadmapAnchor) -> [u32; 4] {
    match anchor {
        RoadmapAnchor::Phase(phase) => [phase.get(), 0, 0, 0],
        RoadmapAnchor::Step(step) => [step.phase().get(), step.step(), 0, 0],
        RoadmapAnchor::Task(task) => {
            let step = task.step_number();
            [step.phase().get(), step.step(), task.task(), 0]
        }
        RoadmapAnchor::SubTask(sub_task) => {
            let task = sub_task.task_number();
            let step = task.step_number();
            [
                step.phase().get(),
                step.step(),
                task.task(),
                sub_task.sub_task(),
            ]
        }
    }
}

/// Rewrite dependency references in a task and its structural descendants.
///
/// The task's preserved source is cleared when its own text or a descendant
/// changes. Errors report unresolved dependency anchors.
fn rewrite_task_entry(
    task: &mut TaskEntry,
    context: &mut DependencyRewriteContext<'_>,
    report: &mut PreservationReport,
) {
    let owner = ClauseOwner::item(task.identity, task.number().into());
    let summary_changed = rewrite_markdown_nodes(&mut task.summary, owner, context);
    let children_changed = rewrite_task_body_children(task, context);
    let task_text_changed = summary_changed || children_changed;
    if task_text_changed && task.clear_original_source() {
        report.record_invalidation(PreservationInvalidationReason::DependencyRewrite);
    }
    let mut descendant_changed = false;
    for sub_task in task.sub_tasks_mut() {
        if rewrite_sub_task_entry(sub_task, context, report) {
            descendant_changed = true;
        }
    }
    if descendant_changed && task.clear_original_source() {
        report.record_invalidation(PreservationInvalidationReason::DependencyRewrite);
    }
}

/// Rewrite nested task-body blocks, leaving structural sub-tasks untouched.
///
/// Body-child blocks carry all of a task's nested body Markdown, so a
/// dependency clause inside a body bullet is only reachable here. Sub-task
/// children are skipped because [`TaskEntry::sub_tasks_mut`] rewrites the same
/// content and visiting both would double-process it.
///
/// Returns whether any body block changed, and reports unresolved dependency
/// anchors through `context`.
fn rewrite_task_body_children(
    task: &mut TaskEntry,
    context: &mut DependencyRewriteContext<'_>,
) -> bool {
    let owner = ClauseOwner::item(task.identity, task.number().into());
    let mut changed = false;
    for body in task.body_children_mut() {
        changed |= rewrite_markdown_nodes(body, owner, context);
    }
    changed
}

/// Rewrite dependency references in one sub-task and report whether it changed.
///
/// Errors report unresolved dependency anchors encountered in the sub-task.
fn rewrite_sub_task_entry(
    sub_task: &mut SubTaskEntry,
    context: &mut DependencyRewriteContext<'_>,
    report: &mut PreservationReport,
) -> bool {
    let owner = ClauseOwner::item(sub_task.identity, sub_task.number.into());
    let summary_changed = rewrite_markdown_nodes(&mut sub_task.summary, owner, context);
    let body_changed = rewrite_markdown_nodes(&mut sub_task.body, owner, context);
    let changed = summary_changed || body_changed;
    if changed && sub_task.clear_original_source() {
        report.record_invalidation(PreservationInvalidationReason::DependencyRewrite);
    }
    changed
}

/// Rewrite dependency references in Markdown nodes and report whether they changed.
///
/// Changed nodes lose their preserved block source; errors report unresolved
/// dependency anchors.
fn rewrite_markdown_nodes(
    markdown: &mut MarkdownNodes,
    owner: ClauseOwner,
    context: &mut DependencyRewriteContext<'_>,
) -> bool {
    let before = context.rewrite_count;
    let source_text = markdown.source();
    let mut anchorless = Vec::new();
    visit_dependency_nodes(
        markdown.nodes_mut(),
        &mut DependencyVisitMode::Rewrite {
            source: owner.source(),
            source_text: source_text.as_deref(),
            plan: context.plan,
            rewrite_count: &mut context.rewrite_count,
            unresolved: &mut context.unresolved,
            unresolved_location: &mut context.unresolved_location,
            unsupported_range_location: &mut context.unsupported_range_location,
            anchorless: &mut anchorless,
        },
    );
    context
        .anchorless
        .extend(anchorless.into_iter().map(|location| AnchorlessClause {
            identity: owner.identity,
            current: owner.current,
            location,
        }));
    if context.rewrite_count > before {
        markdown.clear_original_blocks();
    }
    context.rewrite_count > before
}

/// Convert a collection index to a supported roadmap number.
///
/// Returns [`RoadmapError::InvalidRoadmap`] when `value` cannot fit in a
/// `u32`.
fn to_number(value: usize, label: &str) -> RoadmapResult<u32> {
    u32::try_from(value).map_err(|_| RoadmapError::InvalidRoadmap {
        message: format!("{label} count exceeds supported numbering range"),
        location: None,
    })
}

#[cfg(test)]
#[path = "rewrite_anchorless_tests.rs"]
mod rewrite_anchorless_tests;
