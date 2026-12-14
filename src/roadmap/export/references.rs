//! Link-reference resolution for the read-only JSON export.
//!
//! CommonMark lets a link take three reference forms — full (`[text][label]`),
//! collapsed (`[text][]`) and shortcut (`[label]`) — whose destination lives
//! once in a link reference definition such as `[label]: docs/design.md`. The
//! mdast tree keeps those as `LinkReference` nodes, which the shared inline
//! renderer deliberately rejects because a rewritten roadmap must not lose the
//! definition that makes the reference valid.
//!
//! The export is data, not Markdown source, and it excludes the preamble and
//! every other non-content block. Resolving references against the document's
//! own definitions therefore makes the exported value depend on the link's
//! destination rather than on the syntax that happened to express it: an
//! inline link and a reference link with the same destination export
//! identically, and `export --check` reports no drift when one is written as
//! the other.
//!
//! Resolution runs on a clone of the model so parsing, rendering and every
//! edit operation keep their existing behaviour.

use std::collections::HashMap;

use markdown::mdast::{Definition, Link, LinkReference, Node};

use super::super::{
    RoadmapDocument,
    model::{MarkdownNodes, PhaseSection, StepSection, TaskChild, TaskEntry},
    source_location::source_location,
};
use crate::error::{MapspliceError, Result};

/// Destination and title a reference definition supplies.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Resource {
    /// Destination the reference resolves to.
    url: String,
    /// Advisory title, when the definition carries one.
    title: Option<String>,
}

/// Link reference definitions keyed by their parser-normalized identifier.
///
/// `markdown` normalizes and case-folds both the definition label and the
/// reference label, so the identifiers compare equal without further work.
/// CommonMark keeps the first definition when a label repeats, so later
/// definitions are ignored.
#[derive(Debug, Default)]
pub(super) struct Definitions {
    /// Resolved resource per normalized identifier.
    by_identifier: HashMap<String, Resource>,
}

impl Definitions {
    /// Create an empty definition table.
    pub(super) fn new() -> Self { Self::default() }

    /// Collect definitions from a node slice and everything beneath it.
    ///
    /// This lets the adapter's tests build a table from handwritten syntax
    /// nodes without going through a parsed roadmap.
    pub(super) fn collect_from(&mut self, nodes: &[Node]) {
        for node in nodes {
            if let Node::Definition(definition) = node {
                self.insert(definition);
            }
            if let Some(children) = node.children() {
                self.collect_from(children);
            }
        }
    }

    /// Record one definition unless its identifier was already defined.
    fn insert(&mut self, definition: &Definition) {
        self.by_identifier
            .entry(definition.identifier.clone())
            .or_insert_with(|| Resource {
                url: definition.url.clone(),
                title: definition.title.clone(),
            });
    }

    /// Return the resource a normalized identifier names, when defined.
    fn resolve(&self, identifier: &str) -> Option<&Resource> { self.by_identifier.get(identifier) }
}

/// Clone a roadmap and replace every reference link with its inline form.
///
/// Definitions are removed from the clone, so no definition block reaches the
/// strict export block allow-list and none contributes a JSON value. The
/// original document is untouched.
///
/// # Errors
///
/// Returns [`MapspliceError::InvalidRoadmap`] at the reference's source
/// location when a reference has no definition. The parser only emits a
/// reference node for a defined identifier, so this is a defensive check that
/// fails closed rather than silently exporting the label as literal text.
pub(super) fn resolve_for_export(roadmap: &RoadmapDocument) -> Result<RoadmapDocument> {
    let definitions = collect_definitions(roadmap);
    let mut resolved = roadmap.clone();
    resolve_collection(&mut resolved.preamble, &definitions)?;
    for phase in &mut resolved.phases {
        resolve_phase(phase, &definitions)?;
    }
    Ok(resolved)
}

/// Resolve a phase's own sections and the steps beneath it.
fn resolve_phase(phase: &mut PhaseSection, definitions: &Definitions) -> Result<()> {
    for section in [&mut phase.title, &mut phase.body, &mut phase.trailing] {
        resolve_collection(section, definitions)?;
    }
    for step in &mut phase.steps {
        resolve_step(step, definitions)?;
    }
    Ok(())
}

/// Resolve a step's own sections and the tasks beneath it.
fn resolve_step(step: &mut StepSection, definitions: &Definitions) -> Result<()> {
    for section in [&mut step.title, &mut step.body, &mut step.trailing] {
        resolve_collection(section, definitions)?;
    }
    for task in step.tasks_mut() {
        resolve_task(task, definitions)?;
    }
    Ok(())
}

/// Resolve one task, its body blocks and its structural sub-tasks.
fn resolve_task(task: &mut TaskEntry, definitions: &Definitions) -> Result<()> {
    resolve_collection(&mut task.summary, definitions)?;
    for body in task.body_children_mut() {
        resolve_collection(body, definitions)?;
    }
    for sub_task in task.sub_tasks_mut() {
        resolve_collection(&mut sub_task.summary, definitions)?;
        resolve_collection(&mut sub_task.body, definitions)?;
    }
    Ok(())
}

/// Collect every definition in a document, in source order.
fn collect_definitions(roadmap: &RoadmapDocument) -> Definitions {
    let mut definitions = Definitions::new();
    definitions.collect_from(roadmap.preamble.nodes());
    for phase in &roadmap.phases {
        collect_phase(&mut definitions, phase);
    }
    definitions
}

/// Collect definitions from one phase in document order.
///
/// A phase's trailing content follows its last step in the source, so it is
/// visited after the steps. Visiting it earlier would let a later duplicate
/// definition win over an earlier one, because [`Definitions::insert`] keeps
/// the first identifier it sees.
fn collect_phase(definitions: &mut Definitions, phase: &PhaseSection) {
    for section in [&phase.title, &phase.body] {
        definitions.collect_from(section.nodes());
    }
    for step in &phase.steps {
        collect_step(definitions, step);
    }
    definitions.collect_from(phase.trailing.nodes());
}

/// Collect definitions from one step in document order.
///
/// Like [`collect_phase`], a step's trailing content follows its tasks in the
/// source, so it is visited last to preserve first-definition-wins.
fn collect_step(definitions: &mut Definitions, step: &StepSection) {
    for section in [&step.title, &step.body] {
        definitions.collect_from(section.nodes());
    }
    for task in step.tasks() {
        collect_task(definitions, task);
    }
    definitions.collect_from(step.trailing.nodes());
}

/// Collect definitions from one task in document order.
///
/// A task's body runs and structural sub-tasks interleave in the source, so
/// the ordered child sequence is walked rather than the two separate vectors.
/// Collecting the body runs first would reorder a sub-task's definition ahead
/// of an earlier body definition and break first-definition-wins.
fn collect_task(definitions: &mut Definitions, task: &TaskEntry) {
    definitions.collect_from(task.summary.nodes());
    for child in task.children() {
        match child {
            TaskChild::Body(body) => definitions.collect_from(body.nodes()),
            TaskChild::SubTask(identity) => {
                let Some(sub_task) = task
                    .sub_tasks()
                    .iter()
                    .find(|sub_task| sub_task.identity == *identity)
                else {
                    continue;
                };
                definitions.collect_from(sub_task.summary.nodes());
                definitions.collect_from(sub_task.body.nodes());
            }
        }
    }
}

/// Resolve one node collection, dropping definitions it holds directly.
///
/// A top-level node that resolution emptied is removed as well, so a
/// definition-only bullet at a collection boundary never reaches the strict
/// block mapper. A collection boundary cannot hold a bare `ListItem` in the
/// roadmap grammar, so only emptied lists can occur here.
fn resolve_collection(nodes: &mut MarkdownNodes, definitions: &Definitions) -> Result<()> {
    let mut keep = Vec::with_capacity(nodes.len());
    for node in nodes.nodes_mut() {
        let is_definition = matches!(node, Node::Definition(_));
        let emptied = if is_definition {
            false
        } else {
            resolve_node(node, definitions)?
        };
        keep.push(!is_definition && !emptied);
    }
    let mut position = 0;
    nodes.retain_nodes(|_| {
        let should_keep = keep.get(position).copied().unwrap_or(true);
        position += 1;
        should_keep
    });
    Ok(())
}

/// Resolve a node, then drop definitions and resolve references beneath it.
///
/// Returns whether the caller should remove this node because resolution
/// emptied it. Only structure that resolution emptied is reported, so a bullet
/// that was already empty in the source still reaches the strict block mapper
/// and is rejected exactly as before. A definition may be a nested bullet's
/// only child, as in a bullet holding nothing but `[note]: docs/note.md`;
/// removing it would leave an item the mapper rejects with "list items must
/// begin with a paragraph", even though the definition contributes no JSON
/// value.
fn resolve_node(node: &mut Node, definitions: &Definitions) -> Result<bool> {
    resolve_reference(node, definitions)?;
    let mut removed = 0_usize;
    if let Some(children) = node.children_mut() {
        let mut kept = Vec::with_capacity(children.len());
        for mut child in std::mem::take(children) {
            if matches!(child, Node::Definition(_)) || resolve_node(&mut child, definitions)? {
                removed += 1;
            } else {
                kept.push(child);
            }
        }
        *children = kept;
    }
    let is_empty = node.children().is_some_and(Vec::is_empty);
    Ok(removed > 0 && is_empty && matches!(node, Node::ListItem(_) | Node::List(_)))
}

/// Replace one reference link with an inline link, when the node is one.
///
/// A node that is not a reference is left untouched, so an inline link keeps
/// its destination exactly as written.
///
/// # Errors
///
/// Returns [`MapspliceError::InvalidRoadmap`] when the reference names an
/// identifier the definition table does not hold.
pub(super) fn resolve_reference(node: &mut Node, definitions: &Definitions) -> Result<()> {
    let Node::LinkReference(reference) = node else {
        return Ok(());
    };
    let Some(resource) = definitions.resolve(&reference.identifier) else {
        return Err(unresolved(reference));
    };
    let link = Link {
        children: reference.children.clone(),
        position: reference.position.clone(),
        url: resource.url.clone(),
        title: resource.title.clone(),
    };
    *node = Node::Link(link);
    Ok(())
}

/// Build the located diagnostic for a reference with no definition.
fn unresolved(reference: &LinkReference) -> MapspliceError {
    let label = reference.label.as_deref().unwrap_or(&reference.identifier);
    MapspliceError::InvalidRoadmap {
        message: format!("link reference `{label}` has no definition in the roadmap"),
        location: reference.position.as_ref().map(source_location),
    }
}
