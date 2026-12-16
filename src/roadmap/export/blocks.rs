//! Strict mapping from roadmap Markdown blocks to ordered JSON entries.

use std::sync::Arc;

use markdown::mdast::{List, ListItem, Node, Paragraph};

pub(super) use super::diagnostics::{invalid_at, invalid_node};
use super::{
    details::{self, NumberedDetails},
    invisible::{is_comment_only_html, is_invisible_block},
    requires::paragraph_entry_or_clause,
    schema::{ExportDetail, ExportEntry},
    tables,
};
use crate::{
    error::Result,
    roadmap::model::{MarkdownNodes, TaskChild, TaskEntry},
};

/// Convert phase or trailing content into labelled entries.
pub(super) fn entries(nodes: &MarkdownNodes) -> Result<Vec<ExportEntry>> {
    let (_, entries) = region_content(nodes, false)?;
    Ok(entries)
}

/// Convert step body content into its first question and remaining entries.
pub(super) fn step_content(nodes: &MarkdownNodes) -> Result<(Option<String>, Vec<ExportEntry>)> {
    region_content(nodes, true)
}

/// Map a phase or step body while optionally capturing its first question.
fn region_content(
    nodes: &MarkdownNodes,
    allow_question: bool,
) -> Result<(Option<String>, Vec<ExportEntry>)> {
    let mut entries = Vec::new();
    let mut question = None;
    append_region_entries(
        nodes.nodes(),
        &mut RegionEntries {
            entries: &mut entries,
            allow_question,
            question: &mut question,
        },
    )?;
    Ok((question, entries))
}

/// Convert one task and its ordered structural and checkbox details.
pub(super) fn task_content(
    task: &TaskEntry,
    known_anchors: &std::collections::HashSet<String>,
) -> Result<(Vec<ExportEntry>, Vec<ExportDetail>)> {
    let source = task.children().iter().find_map(|child| match child {
        TaskChild::Body(body) => body.source(),
        TaskChild::SubTask(_) => None,
    });
    let mut content = TaskContentBuilder::for_task(task.number(), known_anchors, source);
    for child in task.children() {
        match child {
            TaskChild::Body(nodes) => append_task_blocks(nodes.nodes(), &mut content)?,
            TaskChild::SubTask(identity) => {
                let Some(sub_task) = task
                    .sub_tasks()
                    .iter()
                    .find(|item| item.identity == *identity)
                else {
                    return Err(invalid_at(
                        None,
                        format!("task `{}` has a detached sub-task child", task.number()),
                    ));
                };
                content.numbering.accept_existing(sub_task)?;
                let detail = details::structural_detail(sub_task, content.known_anchors)?;
                content.details.push(detail);
            }
        }
    }
    Ok((content.entries, content.details))
}

/// Accumulate task-body entries and checkbox details in source order.
pub(super) struct TaskContentBuilder<'a> {
    /// Ordered prose entries already mapped from task body blocks.
    pub(super) entries: Vec<ExportEntry>,
    /// Ordered checkbox details already mapped from task body blocks.
    pub(super) details: Vec<ExportDetail>,
    /// Known anchors used to validate each item's dependencies.
    pub(super) known_anchors: &'a std::collections::HashSet<String>,
    /// Numbering state shared by structural and mixed-list details.
    pub(super) numbering: NumberedDetails,
    /// Source document shared by the nodes this builder maps.
    pub(super) source: Option<Arc<str>>,
}

impl<'a> TaskContentBuilder<'a> {
    /// Start a task-level content builder over the task body's document.
    pub(super) const fn for_task(
        task_number: crate::roadmap::TaskNumber,
        known_anchors: &'a std::collections::HashSet<String>,
        source: Option<Arc<str>>,
    ) -> Self {
        Self::new(
            known_anchors,
            source,
            NumberedDetails::for_task(task_number),
        )
    }

    /// Start a nested-detail builder that cannot accept numbered sub-tasks.
    pub(super) const fn nested(
        known_anchors: &'a std::collections::HashSet<String>,
        source: Option<Arc<str>>,
    ) -> Self {
        Self::new(known_anchors, source, NumberedDetails::nested())
    }

    /// Share the builder's empty collections across the two numbering modes.
    const fn new(
        known_anchors: &'a std::collections::HashSet<String>,
        source: Option<Arc<str>>,
        numbering: NumberedDetails,
    ) -> Self {
        Self {
            entries: Vec::new(),
            details: Vec::new(),
            known_anchors,
            numbering,
            source,
        }
    }
}

/// Accumulate phase or step entries and the first unlabelled question.
struct RegionEntries<'a> {
    /// Ordered entries mapped from the region's blocks.
    entries: &'a mut Vec<ExportEntry>,
    /// Whether the first unlabelled paragraph becomes the step question.
    allow_question: bool,
    /// Question captured from that paragraph.
    question: &'a mut Option<String>,
}

impl RegionEntries<'_> {
    /// Record a paragraph as the step question or an ordinary entry.
    fn push(&mut self, key: Option<String>, value: String, before_list: bool) {
        if let (true, None, Some(label)) = (before_list, key.as_ref(), value.strip_suffix(':')) {
            self.entries
                .push(empty_entry(Some(label.to_owned()), String::new()));
            return;
        }
        if is_question_candidate(self.allow_question, self.question.is_some(), key.is_some()) {
            *self.question = Some(value);
        } else {
            self.entries.push(empty_entry(key, value));
        }
    }
}

/// Append phase or step prose, attaching lists to an immediately preceding empty label.
///
/// Footnote definitions are skipped: they are citation material with no export
/// value, and treating one as an entry would also make it a candidate for the
/// step question.
fn append_region_entries(nodes: &[Node], region: &mut RegionEntries<'_>) -> Result<()> {
    for (index, node) in nodes.iter().enumerate() {
        match node {
            Node::Paragraph(paragraph) => {
                if let Some((key, value)) = paragraph_entry_or_clause(paragraph)? {
                    region.push(
                        key,
                        value,
                        matches!(nodes.get(index + 1), Some(Node::List(_))),
                    );
                }
            }
            Node::List(list) => append_labelled_list(list, region.entries.as_mut_slice())?,
            Node::Table(table) => region.entries.push(tables::table_entry(table)?),
            Node::FootnoteDefinition(_) => {}
            other if is_invisible_block(other) => {}
            other => {
                return Err(invalid_node(
                    other,
                    "unsupported block in phase or step content",
                ));
            }
        }
    }
    Ok(())
}

/// Identify the first unlabelled paragraph in a step body.
const fn is_question_candidate(allow_question: bool, has_question: bool, has_label: bool) -> bool {
    allow_question && !has_question && !has_label
}

/// Append task-body blocks, separating checkbox items into recursive details.
///
/// Footnote definitions contribute no entry, matching the phase and step
/// regions and the checkbox-detail region.
fn append_task_blocks(nodes: &[Node], content: &mut TaskContentBuilder<'_>) -> Result<()> {
    for node in nodes {
        match node {
            Node::Paragraph(paragraph) => {
                if let Some((key, value)) = paragraph_entry_or_clause(paragraph)? {
                    content.entries.push(empty_entry(key, value));
                }
            }
            Node::List(list) => details::append_task_list(list, content)?,
            Node::Table(table) => return Err(tables::reject_task_table(table)),
            Node::FootnoteDefinition(_) => {}
            other if is_invisible_block(other) => {}
            other => return Err(invalid_node(other, "unsupported block in task body")),
        }
    }
    Ok(())
}

/// Append a following list to the preceding empty labelled entry.
fn append_labelled_list(list: &List, output: &mut [ExportEntry]) -> Result<()> {
    let Some(parent) = output
        .last_mut()
        .filter(|entry| entry.key.is_some() && entry.value.is_empty())
    else {
        return Err(invalid_node(
            &Node::List(list.clone()),
            "a phase or step list must follow an empty labelled paragraph",
        ));
    };
    for item in list_items(list)? {
        if item.checked.is_some() {
            return Err(invalid_node(
                &Node::ListItem(item.clone()),
                "checkbox details are only valid in task bodies",
            ));
        }
        parent.entries.extend(region_list_item_entries(item)?);
    }
    Ok(())
}

/// Where a nested block sits, which decides whether a table may appear in it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum BlockContext {
    /// Phase or step content, where a GFM table exports as a structured entry.
    Region,
    /// A task body or checkbox detail, where a table stays unsupported.
    Task,
}

/// Convert one non-checkbox list item and its nested non-checkbox bullets.
///
/// A dependency bullet contributes no entry of its own, but its children are
/// still inspected: supported blocks become entries and unsupported nesting is
/// rejected with its source location, so no content is silently discarded.
/// Prose after the clause is ordinary content and becomes an entry, so
/// `Requires 1.1.1. Success: keep this.` retains its `Success` entry.
pub(super) fn list_item_entries(item: &ListItem) -> Result<Vec<ExportEntry>> {
    list_item_entries_in(item, BlockContext::Task)
}

/// Return a bullet's leading paragraph and the blocks that follow it.
///
/// A comment-only HTML block may precede that paragraph; it renders nothing, so
/// it neither becomes the clause nor displaces the paragraph that does. A
/// bullet whose visible content is nothing but comments yields `None`, because
/// it has no clause and no content to export. Any other leading block is still
/// rejected: skipping it would drop rendered content without a diagnostic.
fn leading_clause(item: &ListItem) -> Result<Option<(&Paragraph, &[Node])>> {
    let Some(start) = item
        .children
        .iter()
        .position(|node| !is_comment_only_html(node))
    else {
        return Ok(None);
    };
    let Some(Node::Paragraph(paragraph)) = item.children.get(start) else {
        return Err(invalid_node(
            &Node::ListItem(item.clone()),
            "list items must begin with a paragraph",
        ));
    };
    Ok(Some((
        paragraph,
        item.children.get(start + 1..).unwrap_or_default(),
    )))
}

/// Convert a phase or step list item, where nested tables are roadmap content.
fn region_list_item_entries(item: &ListItem) -> Result<Vec<ExportEntry>> {
    list_item_entries_in(item, BlockContext::Region)
}

/// Convert one list item for the given content context.
fn list_item_entries_in(item: &ListItem, context: BlockContext) -> Result<Vec<ExportEntry>> {
    let Some((paragraph, rest)) = leading_clause(item)? else {
        // A bullet that holds only comments renders nothing, so it becomes no
        // entry at all rather than an empty one.
        return Ok(Vec::new());
    };
    entries_from_clause(paragraph_entry_or_clause(paragraph)?, rest, context)
}

/// Build the entries for a list item from its leading clause and its remaining blocks.
///
/// A bare dependency clause (`None`) contributes no entry of its own, so the nested
/// blocks become siblings; otherwise they become children of the clause's entry.
fn entries_from_clause(
    clause: Option<(Option<String>, String)>,
    rest: &[Node],
    context: BlockContext,
) -> Result<Vec<ExportEntry>> {
    let Some((key, value)) = clause else {
        let mut entries = Vec::new();
        append_entry_children(rest, &mut entries, context)?;
        return Ok(entries);
    };
    let mut entry = empty_entry(key, value);
    append_entry_children(rest, &mut entry.entries, context)?;
    Ok(vec![entry])
}

/// Map nested blocks beneath an entry, rejecting blocks that cannot be represented there.
fn append_entry_children(
    nodes: &[Node],
    entries: &mut Vec<ExportEntry>,
    context: BlockContext,
) -> Result<()> {
    for node in nodes {
        match node {
            Node::Paragraph(paragraph) => {
                if let Some((key, value)) = paragraph_entry_or_clause(paragraph)? {
                    entries.push(empty_entry(key, value));
                }
            }
            Node::List(list) => {
                if list.ordered {
                    return Err(invalid_node(
                        &Node::List(list.clone()),
                        "ordered lists are not supported in task entries",
                    ));
                }
                for item in list_items(list)? {
                    append_non_checkbox_entry(item, entries, context)?;
                }
            }
            Node::Table(table) if context == BlockContext::Region => {
                entries.push(tables::table_entry(table)?);
            }
            Node::Table(table) => return Err(tables::reject_task_table(table)),
            Node::FootnoteDefinition(_) => {}
            other if is_invisible_block(other) => {}
            other => return Err(invalid_node(other, "unsupported nested task entry block")),
        }
    }
    Ok(())
}

/// Append one non-checkbox entry or reject a nested checkbox detail.
fn append_non_checkbox_entry(
    item: &ListItem,
    entries: &mut Vec<ExportEntry>,
    context: BlockContext,
) -> Result<()> {
    if item.checked.is_some() {
        return Err(invalid_node(
            &Node::ListItem(item.clone()),
            "checkbox detail cannot be nested beneath a non-checkbox entry",
        ));
    }
    entries.extend(list_item_entries_in(item, context)?);
    Ok(())
}

/// Convert list children to typed list-item references.
pub(super) fn list_items(list: &List) -> Result<Vec<&ListItem>> {
    if list.ordered {
        return Err(invalid_node(
            &Node::List(list.clone()),
            "ordered lists are not supported in roadmap entries",
        ));
    }
    list.children
        .iter()
        .map(|node| match node {
            Node::ListItem(item) => Ok(item),
            other => Err(invalid_node(other, "list must contain only list items")),
        })
        .collect()
}

/// Construct a plain export entry.
pub(super) const fn empty_entry(key: Option<String>, value: String) -> ExportEntry {
    ExportEntry {
        key,
        value,
        entries: Vec::new(),
        table: None,
    }
}
