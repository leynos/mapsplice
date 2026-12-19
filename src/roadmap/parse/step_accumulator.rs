//! Shared active-step accumulation for document and fragment parsing.

use markdown::mdast::{List, Node};

use super::{SourceText, locate, parse_task_list, validate_tasks_belong_to_step};
use crate::roadmap::{
    StepNumber,
    error::{RoadmapError, RoadmapResult},
    footnote::is_footnote_definition,
    footnote_rules::move_definitions_to_body,
    model::{ItemIdentity, MarkdownNodes, SourceId, StepSection},
    source_preservation::original_position_source,
};

/// Hold an active step until the next step or end of input.
pub(super) struct StepAccumulator<'source> {
    /// Step receiving task lists and body nodes.
    current: Option<StepSection>,
    /// Distinguish target content from inserted fragment content.
    source: SourceId,
    /// Document used to preserve step content, shared with every node.
    source_text: &'source SourceText,
}

impl<'source> StepAccumulator<'source> {
    /// Create an empty accumulator for one source document or fragment.
    pub(super) const fn new(source: SourceId, source_text: &'source SourceText) -> Self {
        Self {
            current: None,
            source,
            source_text,
        }
    }

    /// Report whether a step is receiving parsed content.
    pub(super) const fn has_active_step(&self) -> bool { self.current.is_some() }

    /// Finish the previous step and begin accumulating a numbered step.
    pub(super) fn begin_step(
        &mut self,
        number: StepNumber,
        title: Vec<Node>,
        completed: &mut Vec<StepSection>,
    ) {
        self.flush_into(completed);
        self.current = Some(StepSection {
            identity: ItemIdentity {
                source: self.source,
                anchor: number.into(),
            },
            number,
            title: MarkdownNodes::from_nodes_in(title, self.source_text),
            body: MarkdownNodes::new(),
            tasks: Vec::new(),
            task_list_source: None,
            trailing: MarkdownNodes::new(),
        });
    }

    /// Append a task list before any trailing step content.
    pub(super) fn append_task_list(&mut self, list: &List) -> RoadmapResult<()> {
        let current = self.current.as_mut().ok_or_else(|| {
            locate(
                RoadmapError::InvalidRoadmap {
                    message: "task list appeared without a current step".to_owned(),
                    location: None,
                },
                list.position.as_ref(),
            )
        })?;
        if has_trailing_content(&current.trailing) {
            return Err(locate(
                RoadmapError::InvalidRoadmap {
                    message: format!(
                        "task list for step `{}` cannot appear after trailing step content",
                        current.number
                    ),
                    location: None,
                },
                list.position.as_ref(),
            ));
        }

        // A footnote definition that preceded this list is citation source, not
        // content: move it before the tasks so a definition written between two
        // lists neither blocks the second list nor jumps after it on render.
        move_definitions_to_body(current);

        let mut tasks = parse_task_list(list, self.source, self.source_text)?;
        validate_tasks_belong_to_step(current.number, &tasks, list)?;
        if current.tasks().is_empty() {
            current.set_task_list_source(
                list.position
                    .as_ref()
                    .and_then(|position| original_position_source(position, self.source_text)),
            );
        } else {
            current.clear_task_list_source();
        }
        current.tasks_mut().append(&mut tasks);
        Ok(())
    }

    /// Preserve a Markdown node in the step body or trailing content.
    pub(super) fn push_non_structural_node(&mut self, node: Node) -> RoadmapResult<()> {
        let current = self.current.as_mut().ok_or_else(|| {
            locate(
                RoadmapError::InvalidRoadmap {
                    message: "step fragments must contain only step sections".to_owned(),
                    location: None,
                },
                node.position(),
            )
        })?;
        if current.tasks().is_empty() {
            current.body.push_preserved(node, self.source_text);
        } else {
            current.trailing.push_preserved(node, self.source_text);
        }
        Ok(())
    }

    /// Move the active step into the completed collection, if present.
    pub(super) fn flush_into(&mut self, completed: &mut Vec<StepSection>) {
        if let Some(step) = self.current.take() {
            completed.push(step);
        }
    }
}

/// Return whether trailing nodes hold content that must follow every task.
///
/// A footnote definition is citation source rather than roadmap content, so a
/// definition after a task list must not stop a second task list from opening
/// the same step. Only real trailing blocks block that.
fn has_trailing_content(trailing: &MarkdownNodes) -> bool {
    trailing
        .nodes()
        .iter()
        .any(|node| !is_footnote_definition(node))
}
