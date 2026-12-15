//! Behaviour for parsed roadmap step sections.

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
    pub(crate) fn move_definitions_to_body(&mut self) {
        if !self.trailing.nodes().iter().any(is_footnote_definition) {
            return;
        }
        for (node, source) in self.trailing.take_nodes_with_source() {
            if is_footnote_definition(&node) {
                self.body.push_node_with_source(node, source);
            } else {
                self.trailing.push_node_with_source(node, source);
            }
        }
    }
}
