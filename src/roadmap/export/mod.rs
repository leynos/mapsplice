//! Pure adapter from the roadmap model to its versioned JSON contract.

mod blocks;
mod details;
mod diagnostics;
pub(crate) mod drift;
mod drift_report;
mod external;
mod invisible;
mod references;
mod requires;
mod requires_clause;
mod requires_scan;
mod schema;
mod tables;
mod text;

#[cfg(test)]
mod tests;

use std::collections::HashSet;

use markdown::mdast::{ListItem, Node};
pub(crate) use schema::{ExportDocument as RoadmapExport, FORMAT_VERSION};

use self::schema::{ExportDocument, ExportPhase, ExportState, ExportStep, ExportTask};
use super::{
    RoadmapAnchor,
    RoadmapDocument,
    RoadmapError,
    RoadmapResult,
    model::{StepSection, TaskEntry},
    numbered_detail::numbered_prefix,
};
use crate::roadmap::source_location::source_location;

/// Serialize one already validated export schema in its stable byte form.
///
/// The caller maps a serialization failure into its own export-contract error,
/// so this pure adapter does not depend on the export command's error type.
pub(crate) fn serialize(
    document: &ExportDocument,
) -> std::result::Result<String, serde_json::Error> {
    let mut output = serde_json::to_string_pretty(document)?;
    output.push('\n');
    Ok(output)
}

/// Adapt roadmap model values to the explicit schema without performing I/O.
///
/// Reference-style links are resolved to inline links on a clone of the model
/// before adapting, so the exported value reflects the link's destination
/// rather than its syntax. Definitions are excluded like the preamble.
pub(crate) fn to_schema(roadmap: &RoadmapDocument) -> RoadmapResult<ExportDocument> {
    let resolved = references::resolve_for_export(roadmap)?;
    let known_anchors = known_anchor_numbers(&resolved);
    let phases = resolved
        .phases
        .iter()
        .map(|phase| {
            let content = [&phase.body, &phase.trailing];
            let phase_requirements =
                requires::from_markdown(&phase.title, &content, &known_anchors)?;
            Ok(ExportPhase {
                number: phase.number.to_string(),
                title: text::render_text(phase.title.nodes())?,
                entries: blocks::entries(&phase.body)?,
                requires: phase_requirements.requires,
                design_document_requires: phase_requirements.design_document_requires,
                steps: phase
                    .steps
                    .iter()
                    .map(|step| export_step(step, &known_anchors))
                    .collect::<RoadmapResult<Vec<_>>>()?,
                trailing: blocks::entries(&phase.trailing)?,
            })
        })
        .collect::<RoadmapResult<Vec<_>>>()?;
    Ok(ExportDocument {
        format_version: FORMAT_VERSION,
        phases,
    })
}

/// Adapt one step with its first unlabelled paragraph separated as a question.
fn export_step(step: &StepSection, known_anchors: &HashSet<String>) -> RoadmapResult<ExportStep> {
    let content = [&step.body, &step.trailing];
    let (question, entries) = blocks::step_content(&step.body)?;
    let step_requirements = requires::from_markdown(&step.title, &content, known_anchors)?;
    Ok(ExportStep {
        number: step.number.to_string(),
        title: text::render_text(step.title.nodes())?,
        question,
        entries,
        requires: step_requirements.requires,
        design_document_requires: step_requirements.design_document_requires,
        tasks: step
            .tasks()
            .iter()
            .map(|task| export_task(task, known_anchors))
            .collect::<RoadmapResult<Vec<_>>>()?,
        trailing: blocks::entries(&step.trailing)?,
    })
}

/// Adapt one checked task and its source-ordered body content.
fn export_task(task: &TaskEntry, known_anchors: &HashSet<String>) -> RoadmapResult<ExportTask> {
    let location = task
        .summary
        .nodes()
        .first()
        .and_then(Node::position)
        .map(source_location);
    let state = task.checked.map_or_else(
        || {
            Err(RoadmapError::InvalidRoadmap {
                message: format!("task `{}` has no checkbox state", task.number()),
                location,
            })
        },
        |is_done| Ok(export_state(is_done)),
    )?;
    let (entries, details) = blocks::task_content(task, known_anchors)?;
    let task_requirements = requires::from_task(task, known_anchors)?;
    Ok(ExportTask {
        number: task.number().to_string(),
        title: text::render_text(task.summary.nodes())?,
        state,
        external_requires: external::requirements(&entries).map_err(|error| {
            RoadmapError::InvalidRoadmap {
                message: format!("invalid external dependency clause: {error}"),
                location,
            }
        })?,
        requires: task_requirements.requires,
        design_document_requires: task_requirements.design_document_requires,
        entries,
        details,
    })
}

/// Map a parser checkbox marker to its closed JSON state vocabulary.
const fn export_state(is_done: bool) -> ExportState {
    if is_done {
        ExportState::Done
    } else {
        ExportState::Open
    }
}

/// Gather all numbered roadmap items that may be dependency endpoints.
fn known_anchor_numbers(roadmap: &RoadmapDocument) -> HashSet<String> {
    let mut anchors = HashSet::new();
    for phase in &roadmap.phases {
        anchors.insert(phase.number.to_string());
        for step in &phase.steps {
            anchors.insert(step.number.to_string());
            for task in step.tasks() {
                add_task_anchor_numbers(task, &mut anchors);
            }
        }
    }
    anchors
}

/// Add anchors from parser-owned and mixed-list sub-tasks beneath one task.
fn add_task_anchor_numbers(task: &TaskEntry, anchors: &mut HashSet<String>) {
    anchors.insert(task.number().to_string());
    anchors.extend(
        task.sub_tasks()
            .iter()
            .map(|sub_task| sub_task.number.to_string()),
    );
    for child in task.children() {
        if let super::model::TaskChild::Body(body) = child {
            add_mixed_sub_task_anchors(body.nodes(), anchors);
        }
    }
}

/// Add numbered checkbox anchors that appear in mixed prose and sub-task lists.
fn add_mixed_sub_task_anchors(nodes: &[Node], anchors: &mut HashSet<String>) {
    for list in nodes.iter().filter_map(|node| match node {
        Node::List(list) => Some(list),
        _ => None,
    }) {
        for item in list.children.iter().filter_map(|child| match child {
            Node::ListItem(item) => Some(item),
            _ => None,
        }) {
            add_checkbox_sub_task_anchor(item, anchors);
            add_mixed_sub_task_anchors(&item.children, anchors);
        }
    }
}

/// Add a checked item's valid numbered sub-task prefix, when it has one.
fn add_checkbox_sub_task_anchor(item: &ListItem, anchors: &mut HashSet<String>) {
    if item.checked.is_none() {
        return;
    }
    let Some(Node::Paragraph(paragraph)) = item.children.first() else {
        return;
    };
    let Some(prefix) = numbered_prefix(paragraph) else {
        return;
    };
    if let Ok(RoadmapAnchor::SubTask(number)) = super::parse_anchor(prefix) {
        anchors.insert(number.to_string());
    }
}
