//! Moving standalone definitions across merged task lists without rebinding.

use std::collections::BTreeSet;

use markdown::mdast::Node;

use super::labels::{collect_task_definition_labels, definition_label};
use crate::roadmap::{footnote::is_footnote_definition, model::StepSection};

/// One Markdown node with its preserved source when the node is unchanged.
type NodeWithSource = (Node, Option<String>);

/// A sequence of Markdown nodes with their preserved sources.
type NodesWithSource = Vec<NodeWithSource>;

/// Move trailing footnote definitions ahead of the task list.
///
/// A definition written between two task lists is citation source, not
/// trailing content, and it belongs before the tasks when the step renders.
/// Moving it into the body keeps its source order and its bytes; only
/// definitions move, so real trailing content still blocks a later list.
///
/// A body block renders before the task list, so a moved definition would
/// precede a definition of the same label nested inside an earlier task and
/// GFM's first-definition-wins rule would rebind that task's citation. Labels
/// already defined by the step's tasks therefore stay in `trailing`, which
/// renders after the tasks and cannot take the binding. Other labels move to
/// `body` so they precede a later task's definition of the same label, and a
/// mixed nested subtree is split so each label follows its own rule while
/// definitions sharing a label keep their source order.
pub(in crate::roadmap) fn move_definitions_to_body(step: &mut StepSection) {
    if !step.trailing.nodes().iter().any(is_footnote_definition) {
        return;
    }
    let excluded_labels = labels_defined_by_tasks(step);
    let nodes = step.trailing.take_nodes_with_source();
    let (body_nodes, trailing_nodes) = partition_definitions(nodes, &excluded_labels);
    step.body.append_nodes_with_source(body_nodes);
    step.trailing.append_nodes_with_source(trailing_nodes);
}

/// Return every footnote label defined inside this step's own tasks.
fn labels_defined_by_tasks(step: &StepSection) -> BTreeSet<String> {
    let mut labels = BTreeSet::new();
    collect_task_definition_labels(step.tasks(), &mut labels);
    labels
}

/// Split trailing nodes into body and trailing placements by label precedence.
///
/// Non-definition nodes stay in `trailing`. A definition moves to `body` when
/// its label is absent from `excluded_labels`, and stays in `trailing` when a
/// task already defines that label. Nested definitions are handled
/// independently so a conflicting descendant is extracted from a movably
/// placed ancestor, or a non-conflicting descendant is extracted from a
/// retained ancestor. A modified subtree loses preserved source because its
/// original bytes still contain the extracted definition.
fn partition_definitions(
    nodes: NodesWithSource,
    excluded_labels: &BTreeSet<String>,
) -> (NodesWithSource, NodesWithSource) {
    let mut split = SplitDefinitions::default();
    for (node, source) in nodes {
        let order = split.reserve_order();
        let (processed, changed, destination) = match definition_destination(&node, excluded_labels)
        {
            Some(target) => {
                let (processed_node, child_changed) =
                    split_node_children(node, target, excluded_labels, &mut split);
                (processed_node, child_changed, target)
            }
            None => (node, false, Destination::Trailing),
        };
        let preserved_source = if changed { None } else { source };
        split.place(
            destination,
            OrderedNode {
                order,
                node: processed,
                source: preserved_source,
            },
        );
    }
    split.finish()
}

/// Destination chosen for one definition node by its normalized label.
fn definition_destination(node: &Node, excluded_labels: &BTreeSet<String>) -> Option<Destination> {
    definition_label(node).map(|label| {
        if excluded_labels.contains(label) {
            Destination::Trailing
        } else {
            Destination::Body
        }
    })
}

/// Recursively split definition children according to their own destinations.
///
/// Returns the node and whether any descendant definition was extracted or
/// dropped. A non-definition container whose children were all extracted is
/// dropped instead of left empty.
fn split_node_children(
    mut node: Node,
    destination: Destination,
    excluded_labels: &BTreeSet<String>,
    split: &mut SplitDefinitions,
) -> (Node, bool) {
    let Some(children) = node.children_mut() else {
        return (node, false);
    };
    let mut retained = Vec::with_capacity(children.len());
    let mut changed = false;
    for child in std::mem::take(children) {
        let (maybe_child, child_changed) = split_child(child, destination, excluded_labels, split);
        changed |= child_changed;
        if let Some(retained_child) = maybe_child {
            retained.push(retained_child);
        }
    }
    *children = retained;
    (node, changed)
}

/// Process one child, returning the retained node (or `None` when extracted
/// or dropped) and whether the parent's content changed.
fn split_child(
    child: Node,
    destination: Destination,
    excluded_labels: &BTreeSet<String>,
    split: &mut SplitDefinitions,
) -> (Option<Node>, bool) {
    if let Some(child_destination) = definition_destination(&child, excluded_labels) {
        if child_destination == destination {
            let (retained_node, child_changed) =
                split_node_children(child, child_destination, excluded_labels, split);
            return (Some(retained_node), child_changed);
        }
        let order = split.reserve_order();
        let (extracted, _) = split_node_children(child, child_destination, excluded_labels, split);
        split.place(
            child_destination,
            OrderedNode {
                order,
                node: extracted,
                source: None,
            },
        );
        return (None, true);
    }

    let had_children = child.children().is_some_and(|nodes| !nodes.is_empty());
    let (processed, child_changed) =
        split_node_children(child, destination, excluded_labels, split);
    let is_empty_container = had_children && processed.children().is_some_and(Vec::is_empty);
    if is_empty_container {
        (None, true)
    } else {
        (Some(processed), child_changed)
    }
}

/// What to retain from a node whose children were processed.
///
/// [`Destination`] decides which collection receives each definition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Destination {
    /// Rendered before the task list.
    Body,
    /// Rendered after the task list.
    Trailing,
}

/// One node placed during a split, with its pre-order source position.
struct OrderedNode {
    /// Pre-order traversal position used to restore source order.
    order: usize,
    /// The placed node.
    node: Node,
    /// Preserved source, dropped when the subtree changed.
    source: Option<String>,
}

/// Collected placements for a sequence of trailing nodes.
#[derive(Default)]
struct SplitDefinitions {
    /// Next pre-order position to assign.
    next_order: usize,
    /// Definitions and nodes that belong in the step body.
    body: Vec<OrderedNode>,
    /// Definitions and nodes that stay in the step trailing blocks.
    trailing: Vec<OrderedNode>,
}

impl SplitDefinitions {
    /// Reserve the next pre-order position before descending into children.
    const fn reserve_order(&mut self) -> usize {
        let order = self.next_order;
        self.next_order += 1;
        order
    }

    /// Push one placed node into its destination collection.
    fn place(&mut self, destination: Destination, placed: OrderedNode) {
        match destination {
            Destination::Body => self.body.push(placed),
            Destination::Trailing => self.trailing.push(placed),
        }
    }

    /// Return body and trailing placements in source order.
    fn finish(self) -> (NodesWithSource, NodesWithSource) {
        (ordered_nodes(self.body), ordered_nodes(self.trailing))
    }
}

/// Sort placed nodes by their pre-order position and strip the ordering key.
fn ordered_nodes(mut nodes: Vec<OrderedNode>) -> NodesWithSource {
    nodes.sort_by_key(|item| item.order);
    nodes
        .into_iter()
        .map(|item| (item.node, item.source))
        .collect()
}

#[cfg(test)]
#[path = "move_to_body_tests.rs"]
mod tests;
