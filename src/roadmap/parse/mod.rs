//! Markdown-to-roadmap parsing and validation.

use std::sync::Arc;

mod block_events;
mod checklist;
mod classification;
mod document;
mod fragment;
mod headings;
mod nested_task_list;
mod numbered_prefix;
mod partition;
mod step_accumulator;
mod sub_task_body;
mod sub_task_fragment;
mod task_children;
mod task_item;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;

pub use fragment::parse_fragment;
use headings::{
    is_phase_heading,
    is_step_heading,
    parse_phase_heading,
    parse_step_heading,
    zero_heading_error,
};
use markdown::{
    ParseOptions,
    mdast::{List, Node, Paragraph, Root, Text},
    to_mdast,
    unist::Position,
};
use numbered_prefix::split_numbered_prefix;
use sub_task_fragment::parse_sub_task_fragment_list;
use task_item::parse_sub_task_item_unchecked;

use super::{
    RoadmapAnchor,
    RoadmapDocument,
    RoadmapItemLevel,
    StepNumber,
    SubTaskNumber,
    TaskNumber,
    model::{SourceId, TaskEntry},
    source_preservation::task_item_sources,
};
use crate::roadmap::{
    error::{RoadmapError, RoadmapResult},
    source_location::source_location,
};

/// Add a source location to a grammar error when the parser has one available.
pub(super) fn locate(error: RoadmapError, position: Option<&Position>) -> RoadmapError {
    let location = position.map(source_location);
    match error {
        RoadmapError::InvalidRoadmap {
            message,
            location: existing,
        } => RoadmapError::InvalidRoadmap {
            message,
            location: existing.or(location),
        },
        RoadmapError::DanglingDependency {
            anchor,
            location: existing,
        } => RoadmapError::DanglingDependency {
            anchor,
            location: existing.or(location),
        },
        other => other,
    }
}

/// Shared handle to the document a parse pass is reading.
///
/// The parser builds one [`super::model::MarkdownNodes`] per title, summary and
/// body. Handing each of them a clone of this handle keeps a single allocation
/// per document, so retaining the source for diagnostics costs a pointer bump
/// rather than another copy of the whole file.
pub(super) type SourceText = Arc<str>;

/// Source identity and text needed while parsing one roadmap item.
#[derive(Clone, Copy)]
pub(super) struct ParseContext<'source> {
    /// Distinguish target content from inserted fragment content.
    source: SourceId,
    /// Retain the original Markdown for source-preserving nodes.
    source_text: &'source SourceText,
}

/// Parse a target roadmap document.
///
/// # Examples
///
/// ```rust
/// # fn main() -> mapsplice::Result<()> {
/// let roadmap = mapsplice::parse_roadmap(
///     "## 1. Initial phase\n\n### 1.1. First step\n\n- [ ] 1.1.1. Ship the first task\n",
/// )?;
///
/// let task = &roadmap.phases[0].steps[0].tasks()[0];
/// assert_eq!(task.number().to_string(), "1.1.1");
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns an error when Markdown parsing or roadmap grammar validation fails.
#[tracing::instrument(skip_all, fields(bytes = markdown.len()))]
pub fn parse_roadmap(markdown: &str) -> RoadmapResult<RoadmapDocument> {
    let source_text: SourceText = Arc::from(markdown);
    let document =
        document::parse_document_root(parse_root(markdown)?, SourceId::Target, &source_text)?;
    document.validate_well_formed()?;
    Ok(document)
}

/// Parse the checklist items in a task list, preserving target source spans.
pub(super) fn parse_task_list(
    list: &List,
    source: SourceId,
    source_text: &SourceText,
) -> RoadmapResult<Vec<TaskEntry>> {
    let context = ParseContext {
        source,
        source_text,
    };
    if list.ordered {
        return Err(locate(
            RoadmapError::InvalidRoadmap {
                message: "roadmap task lists must be unordered checklist items".to_owned(),
                location: None,
            },
            list.position.as_ref(),
        ));
    }

    let items = list
        .children
        .iter()
        .map(|node| match node {
            Node::ListItem(item) => Ok(item),
            _ => Err(locate(
                RoadmapError::InvalidRoadmap {
                    message: "roadmap lists must contain only list items".to_owned(),
                    location: None,
                },
                node.position(),
            )),
        })
        .collect::<RoadmapResult<Vec<_>>>()?;
    let sources = if source == SourceId::Target {
        task_item_sources(list, &items, source_text)
    } else {
        vec![None; items.len()]
    };

    items
        .into_iter()
        .zip(sources)
        .map(|(item, original_source)| task_item::parse_task_item(item, context, original_source))
        .collect()
}

/// Reject tasks whose number names a different parent step.
pub(super) fn validate_tasks_belong_to_step(
    step_number: StepNumber,
    tasks: &[TaskEntry],
    list: &List,
) -> RoadmapResult<()> {
    for (index, task) in tasks.iter().enumerate() {
        if task.number().step_number() != step_number {
            return Err(locate(
                RoadmapError::InvalidRoadmap {
                    message: format!(
                        "task `{}` does not belong to step `{}`",
                        task.number(),
                        step_number
                    ),
                    location: None,
                },
                list.children.get(index).and_then(Node::position),
            ));
        }
    }
    Ok(())
}

/// Number type extracted from a roadmap paragraph at a structural level.
trait ParagraphNumber: Sized {
    /// Structural level expected for this number.
    const LEVEL: RoadmapItemLevel;

    /// Extract this number from a parsed anchor, if its level matches.
    fn from_anchor(anchor: RoadmapAnchor) -> Option<Self>;
}

impl ParagraphNumber for TaskNumber {
    const LEVEL: RoadmapItemLevel = RoadmapItemLevel::Task;

    fn from_anchor(anchor: RoadmapAnchor) -> Option<Self> {
        match anchor {
            RoadmapAnchor::Task(number) => Some(number),
            RoadmapAnchor::Phase(_) | RoadmapAnchor::Step(_) | RoadmapAnchor::SubTask(_) => None,
        }
    }
}

impl ParagraphNumber for SubTaskNumber {
    const LEVEL: RoadmapItemLevel = RoadmapItemLevel::SubTask;

    fn from_anchor(anchor: RoadmapAnchor) -> Option<Self> {
        match anchor {
            RoadmapAnchor::SubTask(number) => Some(number),
            RoadmapAnchor::Phase(_) | RoadmapAnchor::Step(_) | RoadmapAnchor::Task(_) => None,
        }
    }
}

/// Extract a task number and summary nodes from its opening paragraph.
fn parse_task_paragraph(
    paragraph: &Paragraph,
    source_text: &str,
) -> RoadmapResult<(TaskNumber, Vec<Node>)> {
    parse_paragraph_number::<TaskNumber>(paragraph, source_text)
}

/// Extract a sub-task number and summary nodes from its opening paragraph.
fn parse_sub_task_paragraph(
    paragraph: &Paragraph,
    source_text: &str,
) -> RoadmapResult<(SubTaskNumber, Vec<Node>)> {
    parse_paragraph_number::<SubTaskNumber>(paragraph, source_text)
}

/// Extract the paragraph anchor at the level expected by its number type.
fn parse_paragraph_number<T: ParagraphNumber>(
    paragraph: &Paragraph,
    source_text: &str,
) -> RoadmapResult<(T, Vec<Node>)> {
    let level = T::LEVEL;
    let level_name = level.to_string();
    let (anchor, summary) = parse_numbered_paragraph(paragraph, level, &level_name, source_text)?;
    let Some(number) = T::from_anchor(anchor) else {
        return Err(RoadmapError::InvalidRoadmap {
            message: format!("expected a {level_name} number"),
            location: None,
        });
    };
    Ok((number, summary))
}

/// Replace a paragraph's numbered prefix with its remaining summary text.
fn parse_numbered_paragraph(
    paragraph: &Paragraph,
    level: RoadmapItemLevel,
    item_name: &str,
    source_text: &str,
) -> RoadmapResult<(RoadmapAnchor, Vec<Node>)> {
    let Some(Node::Text(text)) = paragraph.children.first() else {
        return Err(RoadmapError::InvalidRoadmap {
            message: format!("{item_name} paragraphs must start with plain text"),
            location: None,
        });
    };
    let (anchor, remainder) = split_numbered_prefix(source_text, text, level)?;
    let removed = text
        .value
        .get(..text.value.len().saturating_sub(remainder.len()))
        .ok_or_else(|| RoadmapError::InvalidRoadmap {
            message: format!("{item_name} prefix does not align with its text"),
            location: None,
        })?;
    let removed_chars = removed.chars().count();
    let mut summary = paragraph.children.clone();
    if let Some(Node::Text(summary_text)) = summary.first_mut() {
        summary_text.value = remainder;
        advance_text_start(summary_text, removed.len(), removed_chars);
    }
    Ok((anchor, summary))
}

/// Move a text node's start past a prefix removed from its value.
///
/// The node keeps the span it had before the numbered prefix was replaced by
/// the summary. Dependency diagnostics derive coordinates from offsets inside
/// the value, so the start must move with it or every token would be reported
/// before its real column. Numbered prefixes never contain a line break, so
/// only the column changes.
const fn advance_text_start(text: &mut Text, removed_bytes: usize, removed_chars: usize) {
    let Some(position) = text.position.as_mut() else {
        return;
    };
    position.start.offset += removed_bytes;
    position.start.column += removed_chars;
}

/// Parse GFM Markdown and require an mdast root node.
pub(super) fn parse_root(markdown: &str) -> RoadmapResult<Root> {
    match to_mdast(markdown, &ParseOptions::gfm()).map_err(|error| RoadmapError::Markdown {
        message: error.to_string(),
    })? {
        Node::Root(root) => Ok(root),
        _ => Err(RoadmapError::InvalidRoadmap {
            message: "markdown parser did not return a root node".to_owned(),
            location: None,
        }),
    }
}
