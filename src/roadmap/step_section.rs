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
/// Returns `None` when `node` itself is a definition the fragment replaces,
/// because the fragment's copy wins. Otherwise returns the surviving node and
/// whether a nested definition was removed; callers must discard preserved
/// source bytes when that flag is set, because the source still contains the
/// removed definition. A non-conflicting outer definition survives even when
/// one of its nested definitions is replaced.
pub(crate) fn prune_replaced_definitions(
    node: Node,
    replacement_labels: &BTreeSet<String>,
) -> Option<(Node, bool)> {
    if definition_label(&node).is_some_and(|label| replacement_labels.contains(label)) {
        return None;
    }
    Some(remove_replaced_children(node, replacement_labels))
}

/// Recursively strip replaced definitions from a node's descendants.
fn remove_replaced_children(mut node: Node, replacement_labels: &BTreeSet<String>) -> (Node, bool) {
    let Some(children) = child_nodes_mut(&mut node) else {
        return (node, false);
    };
    let mut retained = Vec::with_capacity(children.len());
    let mut changed = false;
    for child in std::mem::take(children) {
        match prune_replaced_definitions(child, replacement_labels) {
            Some((retained_child, child_changed)) => {
                changed |= child_changed;
                retained.push(retained_child);
            }
            None => changed = true,
        }
    }
    *children = retained;
    (node, changed)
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
