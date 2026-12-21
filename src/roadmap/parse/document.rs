//! Document-level roadmap parsing.

use markdown::mdast::{Heading, List, Node, Root};

use super::{
    SourceText,
    classification::{ListClass, classify_step_list},
    is_phase_heading,
    is_step_heading,
    locate,
    parse_phase_heading,
    parse_step_heading,
    step_accumulator::StepAccumulator,
};
use crate::roadmap::{
    RoadmapAnchor,
    RoadmapDocument,
    error::{RoadmapError, RoadmapResult},
    model::{ItemIdentity, MarkdownNodes, PhaseSection, SourceId},
};

/// Parse an mdast root into a roadmap document for the given source.
pub(crate) fn parse_document_root(
    root: Root,
    source: SourceId,
    source_text: &SourceText,
) -> RoadmapResult<RoadmapDocument> {
    let mut parser = DocumentParser::new(source, source_text);
    for node in root.children {
        parser.parse_node(node)?;
    }
    parser.finish()
}

/// Accumulate phases and steps while walking one Markdown document.
struct DocumentParser<'source> {
    /// Completed roadmap content, including the preamble.
    document: RoadmapDocument,
    /// Phase receiving the current step and body nodes.
    current_phase: Option<PhaseSection>,
    /// Current step and any completed steps awaiting the phase.
    steps: StepAccumulator<'source>,
    /// Distinguish target content from inserted fragment content.
    source: SourceId,
    /// Document used to preserve source spans, shared with every node.
    source_text: &'source SourceText,
}

impl<'source> DocumentParser<'source> {
    /// Create a parser for one source document.
    const fn new(source: SourceId, source_text: &'source SourceText) -> Self {
        Self {
            document: RoadmapDocument::new(),
            current_phase: None,
            steps: StepAccumulator::new(source, source_text),
            source,
            source_text,
        }
    }

    /// Route one top-level Markdown node into roadmap structure or body text.
    fn parse_node(&mut self, node: Node) -> RoadmapResult<()> {
        match node {
            Node::Heading(heading) if is_phase_heading(&heading, self.source_text) => {
                self.begin_phase(&heading)
            }
            Node::Heading(heading) if is_step_heading(&heading, self.source_text) => {
                self.begin_step(&heading)
            }
            Node::Heading(heading) => self.handle_non_roadmap_heading(heading),
            Node::List(list) => {
                let class = classify_step_list(&list, self.source_text)
                    .map_err(|error| locate(error, list.position.as_ref()))?;
                match class {
                    ListClass::Structural => self.append_task_list(&list),
                    ListClass::Body => self.push_non_structural_node(Node::List(list)),
                }
            }
            other => self.push_non_structural_node(other),
        }
    }

    /// Start a new phase, flushing any previous phase state.
    fn begin_phase(&mut self, heading: &Heading) -> RoadmapResult<()> {
        self.flush_step()?;
        if let Some(phase) = self.current_phase.take() {
            self.document.phases.push(phase);
        }
        let (number, title) = parse_phase_heading(heading, self.source_text)
            .map_err(|error| locate(error, heading.position.as_ref()))?;
        self.current_phase = Some(PhaseSection {
            identity: ItemIdentity {
                source: self.source,
                anchor: RoadmapAnchor::Phase(number),
            },
            number,
            title: MarkdownNodes::from_nodes_in(title, self.source_text),
            body: MarkdownNodes::new(),
            steps: Vec::new(),
            trailing: MarkdownNodes::new(),
        });
        Ok(())
    }

    /// Start a new step inside the current phase.
    fn begin_step(&mut self, heading: &Heading) -> RoadmapResult<()> {
        let phase = self
            .current_phase
            .as_ref()
            .ok_or_else(|| RoadmapError::InvalidRoadmap {
                message: "step heading appeared before the first phase heading".to_owned(),
                location: heading
                    .position
                    .as_ref()
                    .map(crate::roadmap::source_location::source_location),
            })?;
        let (number, title) = parse_step_heading(heading, self.source_text)
            .map_err(|error| locate(error, heading.position.as_ref()))?;
        if number.phase() != phase.number {
            return Err(locate(
                RoadmapError::InvalidRoadmap {
                    message: format!(
                        "step heading `{number}` does not belong to phase `{}`",
                        phase.number
                    ),
                    location: None,
                },
                heading.position.as_ref(),
            ));
        }
        let current_phase = self.current_phase.as_mut().ok_or_else(|| {
            locate(
                RoadmapError::InvalidRoadmap {
                    message: "step heading appeared before the first phase heading".to_owned(),
                    location: None,
                },
                heading.position.as_ref(),
            )
        })?;
        self.steps
            .begin_step(number, title, &mut current_phase.steps);
        Ok(())
    }

    /// Reject unsupported headings once roadmap parsing has started.
    fn handle_non_roadmap_heading(&mut self, heading: Heading) -> RoadmapResult<()> {
        if self.current_phase.is_none() {
            self.document
                .preamble
                .push_preserved(Node::Heading(heading), self.source_text);
            return Ok(());
        }

        let location = heading
            .position
            .as_ref()
            .map(crate::roadmap::source_location::source_location);
        let heading_text = Node::Heading(heading).to_string();
        if let Some(level) = super::numbered_prefix::zero_component(&heading_text) {
            return Err(RoadmapError::InvalidRoadmap {
                message: format!("{level} number 0 is invalid in `{heading_text}`"),
                location,
            });
        }
        Err(RoadmapError::InvalidRoadmap {
            message: format!(
                "unsupported non-roadmap heading `{heading_text}` inside the roadmap body"
            ),
            location,
        })
    }

    /// Append a validated checklist task list to the current step.
    fn append_task_list(&mut self, list: &List) -> RoadmapResult<()> {
        self.steps.append_task_list(list)
    }

    /// Move the current step into its parent phase.
    fn flush_step(&mut self) -> RoadmapResult<()> {
        if self.steps.has_active_step() {
            let phase =
                self.current_phase
                    .as_mut()
                    .ok_or_else(|| RoadmapError::InvalidRoadmap {
                        message: "step flush attempted without a phase".to_owned(),
                        location: None,
                    })?;
            self.steps.flush_into(&mut phase.steps);
        }
        Ok(())
    }

    /// Preserve non-structural Markdown in the nearest roadmap body.
    fn push_non_structural_node(&mut self, node: Node) -> RoadmapResult<()> {
        if self.steps.has_active_step() {
            self.steps.push_non_structural_node(node)?;
        } else if let Some(phase) = self.current_phase.as_mut() {
            if phase.steps.is_empty() {
                phase.body.push_preserved(node, self.source_text);
            } else {
                phase.trailing.push_preserved(node, self.source_text);
            }
        } else {
            self.document
                .preamble
                .push_preserved(node, self.source_text);
        }
        Ok(())
    }

    /// Finish parsing and return a validated roadmap document.
    fn finish(mut self) -> RoadmapResult<RoadmapDocument> {
        self.flush_step()?;
        if let Some(phase) = self.current_phase.take() {
            self.document.phases.push(phase);
        }

        if self.document.phases.is_empty() {
            return Err(RoadmapError::InvalidRoadmap {
                message: "roadmap must contain at least one numbered phase".to_owned(),
                location: None,
            });
        }

        Ok(self.document)
    }
}
