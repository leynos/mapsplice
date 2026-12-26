//! Pruning replaced definitions while keeping non-conflicting descendants.
//!
//! Section rescue calls this traversal to remove replaced labels without
//! discarding surviving definitions nested inside them.

use std::collections::BTreeSet;

use markdown::mdast::Node;

use super::labels::definition_label;
use crate::roadmap::footnote::is_footnote_definition;

/// Remove definitions whose labels the replacement fragment defines.
///
/// Returns the top-level nodes that survive pruning and whether any definition
/// was removed. A non-conflicting node survives as itself, with any replaced
/// nested definition removed from its descendants; surviving definitions from
/// a removed nested definition are spliced where it stood, preserving their
/// original relative precedence. A replaced top-level definition is dropped,
/// and its surviving non-conflicting descendants are returned in their
/// original order to replace it. Callers must discard preserved source bytes
/// when the flag is set, because the source still contains the removed
/// definition.
pub(super) fn prune_replaced_definitions(
    node: Node,
    replacement_labels: &BTreeSet<String>,
) -> (Vec<Node>, bool) {
    if is_replaced_definition(&node, replacement_labels) {
        return (harvest_replaced_definition(node, replacement_labels), true);
    }
    let (pruned, changed) = prune_children(node, replacement_labels);
    (vec![pruned], changed)
}

/// Return whether `node` is a definition the fragment replaces.
fn is_replaced_definition(node: &Node, replacement_labels: &BTreeSet<String>) -> bool {
    definition_label(node).is_some_and(|label| replacement_labels.contains(label))
}

/// Harvest the surviving definitions from one replaced definition node.
///
/// The replaced wrapper is gone, so its surviving descendants become siblings
/// at the wrapper's position in the enclosing list.
fn harvest_replaced_definition(node: Node, replacement_labels: &BTreeSet<String>) -> Vec<Node> {
    let Node::FootnoteDefinition(definition) = node else {
        return Vec::new();
    };
    harvest_surviving_definitions(definition.children, replacement_labels)
}

/// Recursively remove replaced definitions from a node's descendants.
///
/// Returns the pruned node and whether anything was removed. Surviving
/// definitions from a removed nested definition are spliced in place so a
/// duplicate label keeps its original precedence.
fn prune_children(mut node: Node, replacement_labels: &BTreeSet<String>) -> (Node, bool) {
    let Some(children) = node.children_mut() else {
        return (node, false);
    };
    let (retained, changed) = prune_node_list(std::mem::take(children), replacement_labels);
    *children = retained;
    (node, changed)
}

/// Prune a sibling list, splicing survivors into the slot of a removed definition.
fn prune_node_list(nodes: Vec<Node>, replacement_labels: &BTreeSet<String>) -> (Vec<Node>, bool) {
    let mut retained = Vec::with_capacity(nodes.len());
    let mut changed = false;
    for node in nodes {
        if is_replaced_definition(&node, replacement_labels) {
            retained.extend(harvest_replaced_definition(node, replacement_labels));
            changed = true;
        } else {
            let (pruned, child_changed) = prune_children(node, replacement_labels);
            retained.push(pruned);
            changed |= child_changed;
        }
    }
    (retained, changed)
}

/// Collect non-conflicting definitions found beneath a replaced definition.
///
/// The replaced wrapper and its ordinary content disappear, but any nested
/// definition that the fragment does not replace is returned so surviving
/// citations keep their source. Order follows the source so definitions that
/// share a label retain first-definition-wins precedence. Non-definition
/// containers are searched because a parser may nest definitions inside them.
fn harvest_surviving_definitions(
    nodes: Vec<Node>,
    replacement_labels: &BTreeSet<String>,
) -> Vec<Node> {
    let mut surviving = Vec::new();
    for mut node in nodes {
        if is_replaced_definition(&node, replacement_labels) {
            surviving.extend(harvest_replaced_definition(node, replacement_labels));
        } else if is_footnote_definition(&node) {
            let (pruned, _) = prune_children(node, replacement_labels);
            surviving.push(pruned);
        } else if let Some(children) = node.children_mut() {
            let taken = std::mem::take(children);
            surviving.extend(harvest_surviving_definitions(taken, replacement_labels));
        }
    }
    surviving
}
