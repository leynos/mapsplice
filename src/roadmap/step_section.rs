//! Behaviour for parsed roadmap step sections.

use std::collections::BTreeSet;

use markdown::mdast::Node;

use super::{
    footnote::is_footnote_definition,
    model::{StepSection, TaskEntry},
};

impl StepSection {
    /// Return the step's tasks in their current source order.
    #[must_use]
    pub fn tasks(&self) -> &[TaskEntry] { &self.tasks }

    /// Mutate task membership after invalidating the whole-list source cache.
    ///
    /// Callers changing an individual task must use that task's invalidating
    /// setters so its preserved source cannot outlive the semantic change.
    pub(crate) fn tasks_mut(&mut self) -> &mut Vec<TaskEntry> {
        self.clear_task_list_source();
        &mut self.tasks
    }

    /// Return the preserved source for an unchanged task list.
    #[must_use]
    pub(crate) fn task_list_source(&self) -> Option<&str> { self.task_list_source.as_deref() }

    /// Preserve the original task list source when parsing an unchanged step.
    pub(crate) fn set_task_list_source(&mut self, s: Option<String>) { self.task_list_source = s; }

    /// Clear preserved task list source after semantic task changes.
    pub(crate) fn clear_task_list_source(&mut self) { self.task_list_source = None; }

    /// Move trailing footnote definitions ahead of the task list.
    ///
    /// A definition written between two task lists is citation source, not
    /// trailing content, and it belongs before the tasks when the step renders.
    /// Moving it into the body keeps its source order and its bytes; only
    /// definitions move, so real trailing content still blocks a later list.
    ///
    /// A body block renders before the task list, so a moved definition would
    /// precede a definition of the same label nested inside an earlier task and
    /// GFM's first-definition-wins rule would rebind that task's citation. A
    /// label already defined by the step's own tasks is therefore left in
    /// `trailing`, which renders after the tasks and cannot take the binding.
    ///
    /// A definition left in `trailing` also keeps its own precedence over every
    /// later definition of the same label. `trailing` renders *after* the task
    /// list, so a later duplicate that moved into `body` would render first and
    /// take the binding the retained definition owns. Each retained subtree's
    /// labels therefore join the exclusion set before the next candidate is
    /// tested; a later definition sharing one stays behind it, exactly as both
    /// did in the source.
    pub(crate) fn move_definitions_to_body(&mut self) {
        if !self.trailing.nodes().iter().any(is_footnote_definition) {
            return;
        }
        let mut excluded_labels = self.labels_defined_by_tasks();
        for (node, source) in self.trailing.take_nodes_with_source() {
            // A definition can itself contain definitions, so the check covers
            // every label in the subtree. Moving a subtree whose *nested*
            // definition collides with a task's would rebind that citation,
            // even though the outer label does not clash.
            let mut subtree_labels = BTreeSet::new();
            if is_footnote_definition(&node) {
                collect_definition_labels(std::slice::from_ref(&node), &mut subtree_labels);
            }
            let is_movable =
                !subtree_labels.is_empty() && subtree_labels.is_disjoint(&excluded_labels);
            if is_movable {
                self.body.push_node_with_source(node, source);
            } else {
                excluded_labels.extend(subtree_labels);
                self.trailing.push_node_with_source(node, source);
            }
        }
    }

    /// Return every footnote label defined inside this step's own tasks.
    ///
    /// Sub-task bodies are included explicitly: [`TaskEntry::body_children`]
    /// yields only [`TaskChild::Body`] blocks and skips `TaskChild::SubTask`,
    /// so a definition nested under a sub-task would otherwise go unseen and
    /// the duplicate-label guard would fail open.
    fn labels_defined_by_tasks(&self) -> BTreeSet<String> {
        let mut labels = BTreeSet::new();
        for task in &self.tasks {
            for body in task.body_children() {
                collect_definition_labels(body.nodes(), &mut labels);
            }
            for sub_task in task.sub_tasks() {
                collect_definition_labels(sub_task.body.nodes(), &mut labels);
            }
        }
        labels
    }
}

/// Return the normalized label a definition node declares, if it declares one.
///
/// `identifier` is the case-folded, whitespace-collapsed form GFM uses to match
/// a definition to its citations, so it is the right key for asking whether two
/// definitions would compete for the same citation.
pub(crate) const fn definition_label(node: &Node) -> Option<&str> {
    match node {
        Node::FootnoteDefinition(definition) => Some(definition.identifier.as_str()),
        _ => None,
    }
}

/// Collect every footnote label defined anywhere beneath `nodes`.
pub(crate) fn collect_definition_labels(nodes: &[Node], labels: &mut BTreeSet<String>) {
    for node in nodes {
        if let Some(label) = definition_label(node) {
            labels.insert(label.to_owned());
        }
        if let Some(children) = child_nodes(node) {
            collect_definition_labels(children, labels);
        }
    }
}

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
pub(crate) fn prune_replaced_definitions(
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
    let Some(children) = child_nodes_mut(&mut node) else {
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
        } else if let Some(children) = child_nodes_mut(&mut node) {
            let taken = std::mem::take(children);
            surviving.extend(harvest_surviving_definitions(taken, replacement_labels));
        }
    }
    surviving
}

/// Return a node's child nodes, for every container a definition can nest in.
///
/// This deliberately differs from `export::requires::node_children`, which
/// treats a footnote definition as a leaf so a bold `Requires` inside citation
/// text is not read as roadmap content. Here the opposite is required: a
/// definition can contain further definitions, and a label nested inside one
/// still competes for the same citation, so the walk must descend into
/// `FootnoteDefinition` rather than stopping at its outer label. The two walks
/// are not interchangeable, which is why they are separate rather than shared.
fn child_nodes(node: &Node) -> Option<&[Node]> {
    match node {
        Node::Root(value) => Some(&value.children),
        Node::Paragraph(value) => Some(&value.children),
        Node::Heading(value) => Some(&value.children),
        Node::Blockquote(value) => Some(&value.children),
        Node::List(value) => Some(&value.children),
        Node::ListItem(value) => Some(&value.children),
        Node::Emphasis(value) => Some(&value.children),
        Node::Strong(value) => Some(&value.children),
        Node::Delete(value) => Some(&value.children),
        Node::Link(value) => Some(&value.children),
        Node::LinkReference(value) => Some(&value.children),
        Node::Table(value) => Some(&value.children),
        Node::TableRow(value) => Some(&value.children),
        Node::TableCell(value) => Some(&value.children),
        Node::MdxJsxFlowElement(value) => Some(&value.children),
        Node::MdxJsxTextElement(value) => Some(&value.children),
        // A definition may itself contain definitions, so the scan has to
        // descend into it rather than stopping at its outer label.
        Node::FootnoteDefinition(value) => Some(&value.children),
        _ => None,
    }
}

/// Return a node's mutable children for the containers [`child_nodes`] walks.
const fn child_nodes_mut(node: &mut Node) -> Option<&mut Vec<Node>> {
    match node {
        Node::Root(value) => Some(&mut value.children),
        Node::Paragraph(value) => Some(&mut value.children),
        Node::Heading(value) => Some(&mut value.children),
        Node::Blockquote(value) => Some(&mut value.children),
        Node::List(value) => Some(&mut value.children),
        Node::ListItem(value) => Some(&mut value.children),
        Node::Emphasis(value) => Some(&mut value.children),
        Node::Strong(value) => Some(&mut value.children),
        Node::Delete(value) => Some(&mut value.children),
        Node::Link(value) => Some(&mut value.children),
        Node::LinkReference(value) => Some(&mut value.children),
        Node::Table(value) => Some(&mut value.children),
        Node::TableRow(value) => Some(&mut value.children),
        Node::TableCell(value) => Some(&mut value.children),
        Node::MdxJsxFlowElement(value) => Some(&mut value.children),
        Node::MdxJsxTextElement(value) => Some(&mut value.children),
        Node::FootnoteDefinition(value) => Some(&mut value.children),
        _ => None,
    }
}
