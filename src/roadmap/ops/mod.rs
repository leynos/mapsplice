//! Splice operations and anchor-aware mutation helpers.

mod complete;
mod complete_detail;
mod complete_selector;
mod complete_suffix;
mod complete_text;
mod complete_wrap;

mod continuity;

mod dependency_bytes;
mod dependency_clause;
mod dependency_containers;
mod dependency_external;
mod dependency_group;
mod dependency_locations;
mod dependency_paragraph;
mod dependency_projection;
mod dependency_text;
mod dependency_text_group;
mod dependency_visitor;
mod dependency_walker;
mod requires_scan;
#[cfg(test)]
mod requires_scan_property_tests;

mod edit_report;

mod level_edit;

mod lookup;

mod phase_edit;

mod remap_kernel;

mod rewrite;

mod sub_task;

pub(crate) use complete::complete_item;
pub(crate) use complete_selector::CompletionSelector;
use continuity::ContinuityPlan;
#[cfg(test)]
pub(crate) use dependency_paragraph::classify_paragraph;
pub(crate) use dependency_paragraph::{RequiresParagraph, classify_with_provenance};
pub(crate) use dependency_text::{DEPENDENCY_KEYWORD, clause_tokens};
pub(crate) use dependency_visitor::{CollectedToken, collect_clause_tokens};
pub(crate) use edit_report::AnchorlessClause;
use edit_report::EditReport;
use level_edit::{
    delete_step,
    delete_task,
    replace_step_with_continuity,
    replace_task_with_continuity,
};
use lookup::{find_phase_index, find_step_parent_mut, find_task_parent_mut};
use phase_edit::{delete_phase, replace_phase_with_continuity};
pub(crate) use remap_kernel::select_resolution;
use rewrite::{renumber_document, rewrite_dependencies};
use sub_task::{
    SubTaskInsertion,
    delete_sub_task,
    insert_sub_tasks,
    replace_sub_task_with_continuity,
};

use super::{
    PhaseNumber,
    RoadmapAnchor,
    RoadmapDocument,
    RoadmapFragment,
    RoadmapItemLevel,
    StepNumber,
    TaskNumber,
    model::{PhaseSection, StepSection, TaskEntry},
    model_validation::validate_phase_zero_placement,
    preservation_events::PreservationReport,
};
use crate::roadmap::error::{RoadmapError, RoadmapResult};

/// Library-level roadmap mutation request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoadmapOperation {
    /// Append one or more phases to the end of the roadmap.
    Append,
    /// Insert sibling items before or after the anchor.
    Insert {
        /// Anchor to insert around.
        anchor: RoadmapAnchor,
        /// Insert after the anchor when true.
        after: bool,
    },
    /// Delete the addressed item.
    Delete {
        /// Anchor to delete.
        anchor: RoadmapAnchor,
    },
    /// Replace the addressed item with fragment content.
    Replace {
        /// Anchor to replace.
        anchor: RoadmapAnchor,
    },
}

impl RoadmapOperation {
    /// Return the stable operation name used in logs and diagnostics.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Append => "append",
            Self::Insert { .. } => "insert",
            Self::Delete { .. } => "delete",
            Self::Replace { .. } => "replace",
        }
    }

    /// Return the operation anchor, when the operation addresses one.
    #[must_use]
    pub const fn anchor(self) -> Option<RoadmapAnchor> {
        match self {
            Self::Append => None,
            Self::Insert { anchor, .. } | Self::Delete { anchor } | Self::Replace { anchor } => {
                Some(anchor)
            }
        }
    }
}

/// Validated content and placement for one structural insertion.
///
/// The fragment remains optional until this request reaches the level-specific
/// insertion helper, where [`required_fragment`] reports a missing fragment.
struct InsertionRequest {
    /// Existing item used as the insertion boundary.
    anchor: RoadmapAnchor,
    /// Place new siblings after the anchor when true.
    after: bool,
    /// Content to insert, validated by the level-specific helper.
    fragment: Option<RoadmapFragment>,
}

/// Apply a roadmap operation to the parsed roadmap.
///
/// # Errors
///
/// Returns an error for missing or mismatched fragments, absent anchors, or
/// unresolved dependency references.
#[tracing::instrument(
    skip_all,
    fields(operation = operation.name(), anchor = operation.anchor().map(|anchor| anchor.to_string()).as_deref().unwrap_or(""))
)]
pub fn apply_command(
    roadmap: &mut RoadmapDocument,
    operation: RoadmapOperation,
    fragment: Option<RoadmapFragment>,
) -> RoadmapResult<u64> {
    apply_command_with_report(roadmap, operation, fragment).map(|report| report.dependency_rewrites)
}

/// Apply a roadmap operation and return its rewrite and preservation outcomes.
///
/// The returned report describes only successful staged mutations. Callers can
/// defer process-wide observability until rendering and output writing also
/// succeed. Errors preserve the original roadmap because mutation occurs on a
/// cloned staging document.
pub(crate) fn apply_command_with_report(
    roadmap: &mut RoadmapDocument,
    operation: RoadmapOperation,
    fragment: Option<RoadmapFragment>,
) -> RoadmapResult<EditReport> {
    roadmap.validate_well_formed()?;
    let mut staged = roadmap.clone();
    let mut report = PreservationReport::default();
    let continuity = match operation {
        RoadmapOperation::Append => {
            append_fragment(&mut staged, fragment)?;
            ContinuityPlan::default()
        }
        RoadmapOperation::Insert { anchor, after } => {
            insert_fragment(
                &mut staged,
                InsertionRequest {
                    anchor,
                    after,
                    fragment,
                },
                &mut report,
            )?;
            ContinuityPlan::default()
        }
        RoadmapOperation::Delete { anchor } => {
            delete_anchor(&mut staged, anchor, &mut report)?;
            ContinuityPlan::default()
        }
        RoadmapOperation::Replace { anchor } => {
            replace_anchor(&mut staged, anchor, fragment, &mut report)?
        }
    };

    validate_phase_zero_placement(&staged.phases)?;
    let first_phase = usize::from(!staged.starts_at_zero());
    let mut plan = renumber_document(&mut staged, &mut report, first_phase)?;
    continuity.apply(&staged, &mut plan);
    let (dependency_rewrites, anchorless) = rewrite_dependencies(&mut staged, &plan, &mut report)?;
    staged.reanchor_identities();
    staged.validate_well_formed()?;
    staged.validate_canonical_numbering()?;
    *roadmap = staged;
    Ok(EditReport::new(dependency_rewrites, report, anchorless))
}

/// Append phase-level fragment content to the roadmap.
fn append_fragment(
    roadmap: &mut RoadmapDocument,
    fragment: Option<RoadmapFragment>,
) -> RoadmapResult<()> {
    let fragment_document = required_fragment("append", fragment)?;
    let found = fragment_document.level();
    let RoadmapFragment::Phase(phases) = fragment_document else {
        return Err(RoadmapError::AppendLevelMismatch {
            expected: RoadmapItemLevel::Phase,
            found,
        });
    };
    roadmap.phases.extend(phases);
    Ok(())
}

/// Insert a validated fragment around an anchor and report sub-task invalidation.
///
/// Returns an error when the fragment level differs from the anchor or the
/// anchor is absent. Only sub-task insertion can invalidate a preserved parent
/// source before the common renumbering pass.
fn insert_fragment(
    roadmap: &mut RoadmapDocument,
    request: InsertionRequest,
    report: &mut PreservationReport,
) -> RoadmapResult<()> {
    let InsertionRequest {
        anchor,
        after,
        fragment,
    } = request;
    let fragment_document = required_fragment("insert", fragment)?;
    let found = fragment_document.level();
    validate_fragment_level(anchor, found)?;

    match (anchor, fragment_document) {
        (RoadmapAnchor::Phase(target), RoadmapFragment::Phase(phases)) => {
            insert_phases(roadmap, target, after, phases)
        }
        (RoadmapAnchor::Step(target), RoadmapFragment::Step(steps)) => {
            insert_steps(roadmap, target, after, steps)
        }
        (RoadmapAnchor::Task(target), RoadmapFragment::Task(tasks)) => {
            insert_tasks(roadmap, target, after, tasks)
        }
        (RoadmapAnchor::SubTask(target), RoadmapFragment::SubTask(sub_tasks)) => insert_sub_tasks(
            roadmap,
            target,
            SubTaskInsertion { after, sub_tasks },
            report,
        ),
        _ => Err(RoadmapError::LevelMismatch {
            anchor,
            expected: anchor.level(),
            found,
        }),
    }
}

/// Splice phase siblings before or after the addressed phase.
fn insert_phases(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
    after: bool,
    phases: Vec<PhaseSection>,
) -> RoadmapResult<()> {
    let index = find_phase_index(roadmap, target)?;
    if target.get() == 0 && !after {
        return Err(RoadmapError::InvalidRoadmap {
            message: "cannot insert before phase 0; insert after phase 0 instead".to_owned(),
            location: None,
        });
    }
    splice_at(&mut roadmap.phases, index, after, phases);
    Ok(())
}

/// Insert siblings into a vector immediately before or after one index.
fn splice_at<T>(items: &mut Vec<T>, index: usize, after: bool, inserted: Vec<T>) {
    let position = index + usize::from(after);
    items.splice(position..position, inserted);
}

/// Splice step siblings within the addressed step's parent phase.
fn insert_steps(
    roadmap: &mut RoadmapDocument,
    target: StepNumber,
    after: bool,
    steps: Vec<StepSection>,
) -> RoadmapResult<()> {
    let (_, phase, step_index) = find_step_parent_mut(roadmap, target)?;
    splice_at(&mut phase.steps, step_index, after, steps);
    Ok(())
}

/// Splice task siblings and invalidate the parent's preserved list source.
fn insert_tasks(
    roadmap: &mut RoadmapDocument,
    target: TaskNumber,
    after: bool,
    tasks: Vec<TaskEntry>,
) -> RoadmapResult<()> {
    let (_, _, step, task_index) = find_task_parent_mut(roadmap, target)?;
    step.clear_task_list_source();
    splice_at(&mut step.tasks, task_index, after, tasks);
    Ok(())
}

/// Delete one addressed item and report a preserved parent source invalidation.
///
/// Returns an error when the anchor is absent. Only sub-task deletion clears a
/// retained parent source before the common renumbering pass.
fn delete_anchor(
    roadmap: &mut RoadmapDocument,
    anchor: RoadmapAnchor,
    report: &mut PreservationReport,
) -> RoadmapResult<()> {
    match anchor {
        RoadmapAnchor::Phase(target) => delete_phase(roadmap, target),
        RoadmapAnchor::Step(target) => delete_step(roadmap, target),
        RoadmapAnchor::Task(target) => delete_task(roadmap, target),
        RoadmapAnchor::SubTask(target) => delete_sub_task(roadmap, target, report),
    }
}

/// Replace one addressed item and report a preserved parent source invalidation.
///
/// Returns an error for a missing fragment, an anchor-level mismatch, or an
/// absent anchor. Only sub-task replacement clears a retained parent source
/// before the common renumbering pass.
fn replace_anchor(
    roadmap: &mut RoadmapDocument,
    anchor: RoadmapAnchor,
    fragment: Option<RoadmapFragment>,
    report: &mut PreservationReport,
) -> RoadmapResult<ContinuityPlan> {
    let fragment_document = required_fragment("replace", fragment)?;
    let found = fragment_document.level();
    validate_fragment_level(anchor, found)?;

    match (anchor, fragment_document) {
        (RoadmapAnchor::Phase(target), RoadmapFragment::Phase(phases)) => {
            replace_phase_with_continuity(roadmap, target, phases)
        }
        (RoadmapAnchor::Step(target), RoadmapFragment::Step(steps)) => {
            replace_step_with_continuity(roadmap, target, steps)
        }
        (RoadmapAnchor::Task(target), RoadmapFragment::Task(tasks)) => {
            replace_task_with_continuity(roadmap, target, tasks)
        }
        (RoadmapAnchor::SubTask(target), RoadmapFragment::SubTask(sub_tasks)) => {
            replace_sub_task_with_continuity(roadmap, target, sub_tasks, report)
        }
        _ => Err(RoadmapError::LevelMismatch {
            anchor,
            expected: anchor.level(),
            found,
        }),
    }
}

/// Return required fragment content or report the missing operation input.
fn required_fragment(
    command: &'static str,
    fragment: Option<RoadmapFragment>,
) -> RoadmapResult<RoadmapFragment> {
    fragment.ok_or(RoadmapError::MissingFragment { command })
}

/// Reject fragment content at a different roadmap level from the anchor.
fn validate_fragment_level(anchor: RoadmapAnchor, found: RoadmapItemLevel) -> RoadmapResult<()> {
    let expected = anchor.level();
    if expected == found {
        Ok(())
    } else {
        Err(RoadmapError::LevelMismatch {
            anchor,
            expected,
            found,
        })
    }
}
