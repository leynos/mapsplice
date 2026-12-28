//! Group phase and step blocks into ordered export entries.
//!
//! The export adapter calls `entries` and `step_content` for preambles and
//! `trailing` for the stricter content after steps or tasks. Attach bullets to
//! their introduction or give a standalone list a null key and value. Select
//! the first eligible step question only after list ownership is known.
//!
//! The parent export module delegates task bodies to `blocks`. This module
//! reuses `blocks::list_items` and `blocks::region_list_item_entries` for bullets.
//! The `requires` and `invisible` modules identify clauses and blocks that
//! contribute no parent. The `tables` mapper supplies separate `ExportEntry`
//! values that break paragraph attachment. Trailing lists need an empty label.

use markdown::mdast::{List, ListItem, Node};

use super::{
    blocks::{leading_clause, list_items, region_list_item_entries},
    diagnostics::invalid_node,
    invisible::is_invisible_block,
    requires::paragraph_entry_or_clause,
    schema::{ExportEntry, empty_entry},
    tables,
};
use crate::roadmap::{
    anchor_kernel::split_numbered_prefix_source,
    error::RoadmapResult,
    model::MarkdownNodes,
};

/// Only body regions permit a list without an empty label.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Region {
    /// Preamble before the first step.
    Phase,
    /// Step content before numbered tasks.
    Step,
    /// Content after the last step or task.
    Trailing,
}

/// Convert the content preceding a phase's first step.
pub(super) fn entries(nodes: &MarkdownNodes) -> RoadmapResult<Vec<ExportEntry>> {
    Ok(map_region(nodes, Region::Phase)?.entries)
}

/// Keep the empty-label rule after the last step or task.
pub(super) fn trailing(nodes: &MarkdownNodes) -> RoadmapResult<Vec<ExportEntry>> {
    Ok(map_region(nodes, Region::Trailing)?.entries)
}

/// A list introduction must stay in the entry tree with its children.
pub(super) fn step_content(
    nodes: &MarkdownNodes,
) -> RoadmapResult<(Option<String>, Vec<ExportEntry>)> {
    let mut output = map_region(nodes, Region::Step)?;
    let question = output
        .question_index
        .and_then(|index| output.entries.remove(index).value);
    Ok((question, output.entries))
}

/// Retain source ownership until all lists have been processed.
#[derive(Default)]
struct RegionContent {
    /// Visible entries in source order, including any provisional question.
    entries: Vec<ExportEntry>,
    /// First unlabelled step paragraph that has not introduced a list.
    question_index: Option<usize>,
}

impl RegionContent {
    /// Defer extraction until a following list can claim its introduction.
    fn push_paragraph(&mut self, entry: ExportEntry, region: Region) {
        if region == Region::Step && entry.key.is_none() {
            self.question_index.get_or_insert(self.entries.len());
        }
        self.entries.push(entry);
    }

    /// Even a list containing only dependencies owns the preceding paragraph.
    fn attach_list(
        &mut self,
        list: &List,
        region: Region,
        source: Option<&str>,
    ) -> RoadmapResult<()> {
        if self
            .question_index
            .is_some_and(|index| index + 1 == self.entries.len())
        {
            self.question_index = None;
        }
        append_list(list, &mut self.entries, region, source)
    }
}

/// Map visible blocks in order. Skipped clauses cannot displace a list parent.
fn map_region(content: &MarkdownNodes, region: Region) -> RoadmapResult<RegionContent> {
    let mut output = RegionContent::default();
    let source = content.source();
    let nodes = content.nodes();
    for (index, node) in nodes.iter().enumerate() {
        match node {
            Node::Paragraph(paragraph) => {
                if let Some((key, value)) = paragraph_entry_or_clause(paragraph)? {
                    let before_list = matches!(nodes.get(index + 1), Some(Node::List(_)));
                    output.push_paragraph(paragraph_entry(key, value, before_list), region);
                }
            }
            Node::List(list) => output.attach_list(list, region, source.as_deref())?,
            Node::Table(table) => output.entries.push(tables::table_entry(table)?),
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
    Ok(output)
}

/// Preserve the established long introductory label in front of a list.
fn paragraph_entry(key: Option<String>, value: String, before_list: bool) -> ExportEntry {
    if let (true, None, Some(label)) = (before_list, key.as_ref(), value.strip_suffix(':')) {
        return empty_entry(Some(label.to_owned()), String::new());
    }
    empty_entry(key, value)
}

/// Share a parent across consecutive lists, but never attach bullets to a table.
fn append_list(
    list: &List,
    output: &mut Vec<ExportEntry>,
    region: Region,
    source: Option<&str>,
) -> RoadmapResult<()> {
    let parent = output.last_mut().filter(|entry| entry.table.is_none());
    let has_empty_label = parent
        .as_ref()
        .is_some_and(|entry| entry.key.is_some() && entry.value.as_deref() == Some(""));
    if region == Region::Trailing && !has_empty_label {
        return Err(invalid_node(
            &Node::List(list.clone()),
            "a phase or step list must follow an empty labelled paragraph",
        ));
    }
    let mut children = Vec::new();
    for item in list_items(list)? {
        validate_item(item, region, source)?;
        children.extend(region_list_item_entries(item)?);
    }
    if let Some(entry) = parent {
        entry.entries.extend(children);
    } else if !children.is_empty() {
        output.push(ExportEntry {
            key: None,
            value: None,
            entries: children,
            table: None,
        });
    }
    Ok(())
}

/// Reject misplaced tasks at the bullet, including a missing checkbox.
fn validate_item(item: &ListItem, region: Region, source: Option<&str>) -> RoadmapResult<()> {
    let reason = match region {
        Region::Step if item.checked.is_some() => {
            "step tasks must be numbered in N.N.N. form, for example 1.1.1."
        }
        _ if item.checked.is_some() => "checkbox details are only valid in task bodies",
        Region::Step if has_task_prefix(item, source)? => "numbered tasks require a checkbox",
        _ => return Ok(()),
    };
    Err(invalid_node(&Node::ListItem(item.clone()), reason))
}

/// Read source bytes so escaped dots and numeric entities remain ordinary prose.
fn has_task_prefix(item: &ListItem, source: Option<&str>) -> RoadmapResult<bool> {
    let (Some(markdown), Some((paragraph, _))) = (source, leading_clause(item)?) else {
        return Ok(false);
    };
    let Some(Node::Text(text)) = paragraph.children.first() else {
        return Ok(false);
    };
    Ok(text.position.as_ref().is_some_and(|position| {
        matches!(
            split_numbered_prefix_source(markdown, position.start.offset, position.end.offset),
            Ok(Some((parts, _))) if parts.count == 3
        )
    }))
}
