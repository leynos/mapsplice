//! Deterministic renderer for the supported roadmap subset.

#[path = "render_definition_source.rs"]
mod definition_source;
#[path = "render_inline.rs"]
pub(super) mod inline;
#[path = "render_list.rs"]
mod list;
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
use list::render_list;
use markdown::mdast::{Code, FootnoteDefinition, Heading, Node};
use preservation::render_preserved_or_canonical;
use table::render_table;
use text::{indent_block, push_blank_separator, render_code_block};

use super::{
    RoadmapDocument,
    model::{MarkdownNodes, StepSection, SubTaskEntry, TaskChild, TaskEntry},
    preservation_events::PreservationReport,
};
use crate::roadmap::error::{RoadmapError, RoadmapResult};
/// Render a parsed roadmap back to Markdown.
///
/// # Errors
///
/// Returns an error when the document contains unsupported Markdown or an
/// inconsistent task-child reference that cannot be rendered.
#[tracing::instrument(skip_all, fields(phases = roadmap.phases.len()))]
pub fn render_roadmap(roadmap: &RoadmapDocument) -> RoadmapResult<String> {
    render_roadmap_with_report(roadmap).map(|(rendered, _)| rendered)
}

/// Render a roadmap and return local source-preservation outcomes.
///
/// The report records task and sub-task renderer decisions without mutating
/// process-wide observability. Errors leave the partial report unobserved.
pub(crate) fn render_roadmap_with_report(
    roadmap: &RoadmapDocument,
) -> RoadmapResult<(String, PreservationReport)> {
    roadmap.validate_well_formed()?;
    let mut report = PreservationReport::default();
    let mut blocks = Vec::new();
    blocks.extend(render_markdown_nodes(&roadmap.preamble, 0)?);
    for phase in &roadmap.phases {
        blocks.push(format!(
            "## {}. {}",
            phase.number,
            inline::render_inline_in(phase.title.nodes(), phase.title.source().as_deref())?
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
fn render_step(step: &StepSection, report: &mut PreservationReport) -> RoadmapResult<Vec<String>> {
    let mut blocks = vec![format!(
        "### {}. {}",
        step.number,
        inline::render_inline_in(step.title.nodes(), step.title.source().as_deref())?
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
fn render_step_tasks(step: &StepSection, report: &mut PreservationReport) -> RoadmapResult<String> {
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
fn render_tasks(tasks: &[&TaskEntry], report: &mut PreservationReport) -> RoadmapResult<String> {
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
fn validate_tasks_for_render(tasks: &[&TaskEntry]) -> RoadmapResult<()> {
    tasks
        .iter()
        .try_for_each(|task| validate_task_for_render(task))
}
/// Validate one task's summary, body, and structural child references.
///
/// Returns an error when a child is not renderable or references a missing
/// sub-task.
fn validate_task_for_render(task: &TaskEntry) -> RoadmapResult<()> {
    render_inline(task.summary.nodes())?;
    task.children().iter().try_for_each(|child| match child {
        TaskChild::Body(body) => render_nested_body(body, 2).map(drop),
        TaskChild::SubTask(identity) => {
            validate_sub_task_for_render(task::find_sub_task_for_child(task, *identity)?)
        }
    })
}
/// Check that a sub-task summary and body can render canonically.
fn validate_sub_task_for_render(sub_task: &SubTaskEntry) -> RoadmapResult<()> {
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
fn render_nested_body(markdown: &MarkdownNodes, indent: usize) -> RoadmapResult<Vec<String>> {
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

/// Reuse preserved blocks where available and render the others canonically.
fn render_markdown_nodes(markdown: &MarkdownNodes, indent: usize) -> RoadmapResult<Vec<String>> {
    let document = markdown.source();
    markdown
        .nodes()
        .iter()
        .zip(markdown.original_blocks())
        .map(|(node, original)| {
            let source = definition_source::container_source(node, document.as_deref());
            original.as_ref().map_or_else(
                || render_block_in(node, indent, source),
                |block| render_preserved_or_canonical(node, block, indent, source),
            )
        })
        .collect()
}

/// Render a sequence of Markdown block nodes at one indentation level.
fn render_blocks(
    nodes: &[Node],
    indent: usize,
    source: Option<&str>,
) -> RoadmapResult<Vec<String>> {
    nodes
        .iter()
        .map(|node| render_block_in(node, indent, source))
        .collect()
}

/// Render one supported Markdown block or reject an unsupported node.
#[cfg(test)]
fn render_block(node: &Node, indent: usize) -> RoadmapResult<String> {
    render_block_in(node, indent, None)
}

/// Render a block with provenance restricted to an unchanged container.
fn render_block_in(node: &Node, indent: usize, source: Option<&str>) -> RoadmapResult<String> {
    if let Some(raw) = definition_source::preserved_definition(node, source, indent) {
        return Ok(raw);
    }
    match node {
        Node::Paragraph(paragraph) => Ok(indent_block(
            &inline::render_inline_in(&paragraph.children, source)?,
            indent,
        )),
        Node::Heading(Heading {
            depth, children, ..
        }) => Ok(indent_block(
            &format!(
                "{} {}",
                "#".repeat((*depth).into()),
                inline::render_inline_in(children, source)?
            ),
            indent,
        )),
        Node::List(list) => render_list(list, indent, source),
        Node::Blockquote(blockquote) => render_blocks(&blockquote.children, 0, source)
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
        Node::Table(table) => render_table(table, indent, source),
        Node::ThematicBreak(_) => Ok(indent_block("---", indent)),
        Node::FootnoteDefinition(definition) => {
            render_footnote_definition(definition, indent, source)
        }
        other => Err(RoadmapError::InvalidRoadmap {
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
            part.split_terminator('\n')
                .map(|line| format!("> {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n>\n")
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
fn render_footnote_definition(
    definition: &FootnoteDefinition,
    indent: usize,
    source: Option<&str>,
) -> RoadmapResult<String> {
    let FootnoteDefinition {
        children,
        identifier,
        label,
        ..
    } = definition;
    let name = inline::markdown_footnote_label(identifier.as_str(), label.as_deref());
    let blocks = render_blocks(children, 0, source)?;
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
