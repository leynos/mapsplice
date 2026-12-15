//! Deterministic renderer for the supported roadmap subset.

#[path = "render_inline.rs"]
pub(super) mod inline;
#[path = "render_preservation.rs"]
mod preservation;
#[cfg(test)]
#[path = "render_footnote_tests.rs"]
mod render_footnote_tests;
#[cfg(test)]
#[path = "render_mutation_tests.rs"]
mod render_mutation_tests;
#[cfg(test)]
#[path = "render_tests.rs"]
mod render_tests;
#[path = "render_table.rs"]
mod table;
#[path = "render_task.rs"]
mod task;
#[path = "render_text.rs"]
mod text;
use inline::{node_name, render_inline};
use markdown::mdast::{Code, FootnoteDefinition, Heading, List, ListItem, Node};
use preservation::render_preserved_or_canonical;
use table::render_table;
use text::{indent_block, render_code_block};

use super::{
    RoadmapDocument,
    model::{MarkdownNodes, StepSection, SubTaskEntry, TaskChild, TaskEntry},
    preservation_events::PreservationReport,
};
use crate::error::{MapspliceError, Result};
/// Render a parsed roadmap back to Markdown.
///
/// # Errors
///
/// Returns an error when the document contains unsupported Markdown or an
/// inconsistent task-child reference that cannot be rendered.
#[tracing::instrument(skip_all, fields(phases = roadmap.phases.len()))]
pub fn render_roadmap(roadmap: &RoadmapDocument) -> Result<String> {
    render_roadmap_with_report(roadmap).map(|(rendered, _)| rendered)
}

/// Render a roadmap and return local source-preservation outcomes.
///
/// The report records task and sub-task renderer decisions without mutating
/// process-wide observability. Errors leave the partial report unobserved.
pub(crate) fn render_roadmap_with_report(
    roadmap: &RoadmapDocument,
) -> Result<(String, PreservationReport)> {
    roadmap.validate_well_formed()?;
    let mut report = PreservationReport::default();
    let mut blocks = Vec::new();
    blocks.extend(render_markdown_nodes(&roadmap.preamble, 0)?);
    for phase in &roadmap.phases {
        blocks.push(format!(
            "## {}. {}",
            phase.number,
            render_inline(phase.title.nodes())?
        ));
        blocks.extend(render_markdown_nodes(&phase.body, 0)?);
        for step in &phase.steps {
            blocks.extend(render_step(step, &mut report)?);
        }
        blocks.extend(render_markdown_nodes(&phase.trailing, 0)?);
    }
    let assembled = blocks.join("\n\n");
    let rendered = if assembled.is_empty() {
        assembled
    } else {
        format!("{assembled}\n")
    };
    Ok((rendered, report))
}

/// Render one step, preserving its whole task-list source when available.
///
/// Returns an error when a task cannot be rendered or its structural child
/// sequence is invalid. Per-item render decisions are added to `report` only
/// when the whole task-list source is unavailable.
fn render_step(step: &StepSection, report: &mut PreservationReport) -> Result<Vec<String>> {
    let mut blocks = vec![format!(
        "### {}. {}",
        step.number,
        render_inline(step.title.nodes())?
    )];
    blocks.extend(render_markdown_nodes(&step.body, 0)?);
    if !step.tasks.is_empty() {
        blocks.push(render_step_tasks(step, report)?);
    }
    blocks.extend(render_markdown_nodes(&step.trailing, 0)?);
    Ok(blocks)
}

/// Render a step's tasks from whole-list source or individual task outcomes.
///
/// Returns an error when preserved source cannot be validated or a canonical
/// task render encounters invalid Markdown.
fn render_step_tasks(step: &StepSection, report: &mut PreservationReport) -> Result<String> {
    let tasks = step.tasks.iter().collect::<Vec<_>>();
    step.task_list_source().map_or_else(
        || render_tasks(&tasks, report),
        |source| {
            validate_tasks_for_render(&tasks)?;
            Ok(trim_preserved_task_source(source).to_owned())
        },
    )
}

/// Render task entries and join them as one canonical task-list body.
fn render_tasks(tasks: &[&TaskEntry], report: &mut PreservationReport) -> Result<String> {
    let mut rendered = String::new();
    for task in tasks {
        if !rendered.is_empty() && !rendered.ends_with('\n') {
            rendered.push('\n');
        }
        rendered.push_str(&task::render_task(task, report)?);
    }
    Ok(trim_preserved_task_source(&rendered).to_owned())
}
/// Validate every task before reusing a preserved task-list source.
fn validate_tasks_for_render(tasks: &[&TaskEntry]) -> Result<()> {
    tasks
        .iter()
        .try_for_each(|task| validate_task_for_render(task))
}
/// Validate one task's summary, body, and structural child references.
///
/// Returns an error when a child is not renderable or references a missing
/// sub-task.
fn validate_task_for_render(task: &TaskEntry) -> Result<()> {
    render_inline(task.summary.nodes())?;
    task.children().iter().try_for_each(|child| match child {
        TaskChild::Body(body) => render_nested_body(body, 2).map(drop),
        TaskChild::SubTask(identity) => {
            validate_sub_task_for_render(task::find_sub_task_for_child(task, *identity)?)
        }
    })
}
/// Check that a sub-task summary and body can render canonically.
fn validate_sub_task_for_render(sub_task: &SubTaskEntry) -> Result<()> {
    render_inline(sub_task.summary.nodes())?;
    render_nested_body(&sub_task.body, 4)?;
    Ok(())
}
/// Remove separator newlines outside a preserved task-list body.
fn trim_preserved_task_source(original: &str) -> &str { original.trim_end_matches('\n') }

/// Render a checklist marker or an empty prefix for a plain list item.
const fn checkbox_marker(checked: Option<bool>) -> &'static str {
    match checked {
        Some(true) => "[x] ",
        Some(false) => "[ ] ",
        None => "",
    }
}

/// Render task body blocks while retaining required blank separators.
fn render_nested_body(markdown: &MarkdownNodes, indent: usize) -> Result<Vec<String>> {
    let rendered_blocks = render_markdown_nodes(markdown, indent)?;
    let paragraph_count = markdown
        .nodes()
        .iter()
        .filter(|node| matches!(node, Node::Paragraph(_)))
        .count();
    let mut nested_blocks = Vec::new();
    for (node, rendered_block) in markdown.nodes().iter().zip(rendered_blocks) {
        if matches!(
            node,
            Node::Code(_) | Node::List(_) | Node::Table(_) | Node::FootnoteDefinition(_)
        ) {
            push_blank_separator(&mut nested_blocks);
            nested_blocks.push(rendered_block);
            if !nested_blocks
                .last()
                .is_some_and(|block| block.ends_with('\n'))
            {
                push_blank_separator(&mut nested_blocks);
            }
        } else if matches!(node, Node::Paragraph(_)) && paragraph_count > 1 {
            push_blank_separator(&mut nested_blocks);
            nested_blocks.push(rendered_block);
            push_blank_separator(&mut nested_blocks);
        } else {
            nested_blocks.push(rendered_block);
        }
    }
    Ok(nested_blocks)
}

/// Append one blank block unless the previous block is already blank.
fn push_blank_separator(blocks: &mut Vec<String>) {
    if !blocks.last().is_some_and(String::is_empty) {
        blocks.push(String::new());
    }
}

/// Indent continuation lines of a task or sub-task summary.
fn render_item_summary(summary: &str, continuation_indent: usize) -> String {
    let mut lines = summary.lines();
    let Some(first) = lines.next() else {
        return String::new();
    };
    let mut rendered = vec![first.to_owned()];
    rendered.extend(lines.map(|line| indent_block(line, continuation_indent)));
    rendered.join("\n")
}

/// Reuse preserved blocks where available and render the others canonically.
fn render_markdown_nodes(markdown: &MarkdownNodes, indent: usize) -> Result<Vec<String>> {
    markdown
        .nodes()
        .iter()
        .zip(markdown.original_blocks())
        .map(|(node, original)| {
            original.as_ref().map_or_else(
                || render_block(node, indent),
                |block| render_preserved_or_canonical(node, block, indent),
            )
        })
        .collect()
}

/// Render a sequence of Markdown block nodes at one indentation level.
fn render_blocks(nodes: &[Node], indent: usize) -> Result<Vec<String>> {
    nodes
        .iter()
        .map(|node| render_block(node, indent))
        .collect()
}

/// Render one supported Markdown block or reject an unsupported node.
fn render_block(node: &Node, indent: usize) -> Result<String> {
    match node {
        Node::Paragraph(paragraph) => {
            Ok(indent_block(&render_inline(&paragraph.children)?, indent))
        }
        Node::Heading(Heading {
            depth, children, ..
        }) => Ok(indent_block(
            &format!(
                "{} {}",
                "#".repeat((*depth).into()),
                render_inline(children)?
            ),
            indent,
        )),
        Node::List(list) => render_list(list, indent),
        Node::Blockquote(blockquote) => render_blocks(&blockquote.children, 0)
            .map(|parts| indent_block(&render_blockquote_parts(parts), indent)),
        Node::Code(Code {
            value, lang, meta, ..
        }) => Ok(render_code_block(
            value,
            lang.as_deref(),
            meta.as_deref(),
            indent,
        )),
        Node::Html(html) => Ok(indent_block(&html.value, indent)),
        Node::Table(table) => render_table(table, indent),
        Node::ThematicBreak(_) => Ok(indent_block("---", indent)),
        Node::FootnoteDefinition(definition) => render_footnote_definition(definition, indent),
        other => Err(MapspliceError::InvalidRoadmap {
            message: format!(
                "unsupported block node `{}` in rendered roadmap",
                node_name(other)
            ),
            location: None,
        }),
    }
}

/// Prefix rendered blockquote lines and preserve separators between parts.
fn render_blockquote_parts(parts: Vec<String>) -> String {
    parts
        .into_iter()
        .map(|part| {
            part.lines()
                .map(|line| format!("> {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n>\n")
}

/// Render an ordered or unordered Markdown list.
fn render_list(list: &List, indent: usize) -> Result<String> {
    let mut rendered = Vec::new();
    for (index, node) in list.children.iter().enumerate() {
        let Node::ListItem(item) = node else {
            return Err(MapspliceError::InvalidRoadmap {
                message: "lists must contain only list items".to_owned(),
                location: None,
            });
        };
        rendered.push(render_list_item(
            item,
            indent,
            list.ordered,
            list.start.unwrap_or(1) + list_offset(index)?,
        )?);
    }
    Ok(rendered.join("\n"))
}

/// Render one list item with the given marker state.
fn render_list_item(item: &ListItem, indent: usize, ordered: bool, ordinal: u32) -> Result<String> {
    let prefix = list_item_prefix(item, ordered, ordinal);
    let first = item
        .children
        .first()
        .ok_or_else(|| MapspliceError::InvalidRoadmap {
            message: "list items must contain at least one child block".to_owned(),
            location: None,
        })?;
    let mut lines = vec![render_first_item_block(first, &prefix)?];
    for child in item.children.iter().skip(1) {
        lines.push(indent_block(&render_block(child, 0)?, prefix.len()));
    }

    Ok(indent_block(&lines.join("\n\n"), indent))
}

/// Build a list item's marker: its ordinal when ordered, otherwise a bullet and any checkbox.
fn list_item_prefix(item: &ListItem, ordered: bool, ordinal: u32) -> String {
    if ordered {
        format!("{ordinal}. ")
    } else {
        format!("- {}", checkbox_marker(item.checked))
    }
}

/// Render a list item's first block after its marker, inlining a leading paragraph.
///
/// A leading paragraph becomes one line after the marker. Any other first block
/// may render over several lines — a footnote definition is the current case —
/// so its continuation lines are indented by the marker width to stay inside
/// the list item rather than returning to column zero. The first line keeps the
/// block's own indentation, because the marker already sits before it.
fn render_first_item_block(first: &Node, prefix: &str) -> Result<String> {
    let body = match first {
        Node::Paragraph(paragraph) => render_inline(&paragraph.children)?,
        other => render_item_summary(&render_block(other, 0)?, prefix.len()),
    };
    Ok(format!("{prefix}{body}"))
}

/// Render a footnote definition canonically as the `[^label]:` opener and its
/// indented child blocks.
///
/// The opener uses [`inline::markdown_footnote_label`], the same spelling the
/// reference renderer chooses, emitted verbatim. That keeps a mixed-case
/// `[^Background]:` and an entity-bearing `[^a&amp;b]:` matched to their own
/// references without re-escaping source the identifier already escapes.
///
/// A single inline paragraph follows the opener on the same line, so a
/// one-paragraph definition keeps the compact `[^note]: Background.` form the
/// author likely wrote and that stays formatter-stable. Every other shape puts
/// each block on its own continuation line, indented four spaces, with a blank
/// line between them: `CommonMark` reads an indented line directly after a
/// paragraph as a lazy continuation of it, so omitting the blank line would
/// merge two paragraphs into one on reparse. Nothing in the roadmap model
/// renumbers or resolves footnote labels, so the label is copied, not derived: a
/// definition is content, and renumbering it would rewrite a citation the
/// author owns.
fn render_footnote_definition(definition: &FootnoteDefinition, indent: usize) -> Result<String> {
    let FootnoteDefinition {
        children,
        identifier,
        label,
        ..
    } = definition;
    let name = inline::markdown_footnote_label(identifier.as_str(), label.as_deref());
    let blocks = render_blocks(children, 0)?;
    let rendered = match blocks.as_slice() {
        [] => format!("[^{name}]:"),
        [only] if !only.contains('\n') => format!("[^{name}]: {only}"),
        several => {
            let mut rendered = format!("[^{name}]:");
            for (index, block) in several.iter().enumerate() {
                // The first block follows the opener on a continuation line;
                // each later block adds a separating blank line.
                rendered.push_str(if index == 0 { "\n" } else { "\n\n" });
                rendered.push_str(&indent_block(block, 4));
            }
            rendered
        }
    };
    Ok(indent_block(&rendered, indent))
}

/// Convert a zero-based list index into a renderable ordinal offset.
fn list_offset(index: usize) -> Result<u32> {
    u32::try_from(index).map_err(|_| MapspliceError::InvalidRoadmap {
        message: "list item count exceeds supported numbering range".to_owned(),
        location: None,
    })
}
