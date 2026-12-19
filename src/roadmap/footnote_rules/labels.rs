//! Normalized GFM footnote labels used for first-definition-wins precedence.

use std::collections::BTreeSet;

use markdown::mdast::Node;

use crate::roadmap::model::TaskEntry;

/// Return the normalized label a definition node declares, if it declares one.
///
/// `identifier` is the case-folded, whitespace-collapsed form GFM uses to match
/// a definition to its citations, so it is the right key for asking whether two
/// definitions would compete for the same citation.
pub(super) const fn definition_label(node: &Node) -> Option<&str> {
    match node {
        Node::FootnoteDefinition(definition) => Some(definition.identifier.as_str()),
        _ => None,
    }
}

/// Collect every footnote label defined anywhere beneath `nodes`.
///
/// The walk descends into footnote definitions themselves because a nested
/// definition still competes for the same citation label. That differs from
/// `export::requires::node_children`, which treats definitions as leaves.
pub(super) fn collect_definition_labels(nodes: &[Node], labels: &mut BTreeSet<String>) {
    for node in nodes {
        if let Some(label) = definition_label(node) {
            labels.insert(label.to_owned());
        }
        if let Some(children) = node.children() {
            collect_definition_labels(children, labels);
        }
    }
}

/// Collect every footnote label defined inside task or sub-task bodies.
///
/// Sub-task bodies are inspected explicitly because `TaskEntry::body_children`
/// yields only body blocks and skips sub-tasks; missing a sub-task definition
/// would let a standalone duplicate move ahead of it and rebind a citation.
pub(super) fn collect_task_definition_labels(tasks: &[TaskEntry], labels: &mut BTreeSet<String>) {
    for task in tasks {
        for body in task.body_children() {
            collect_definition_labels(body.nodes(), labels);
        }
        for sub_task in task.sub_tasks() {
            collect_definition_labels(sub_task.body.nodes(), labels);
        }
    }
}
