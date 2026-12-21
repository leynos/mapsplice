//! Canonical Markdown list rendering with retained citation source.

use markdown::mdast::{List, ListItem, Node};

use super::{
    checkbox_marker,
    inline,
    render_block_in,
    text::{indent_block, render_item_summary},
};
use crate::roadmap::error::{RoadmapError, RoadmapResult};

/// Render an ordered or unordered Markdown list.
pub(super) fn render_list(
    list: &List,
    indent: usize,
    source: Option<&str>,
) -> RoadmapResult<String> {
    let mut rendered = Vec::new();
    for (index, node) in list.children.iter().enumerate() {
        let Node::ListItem(item) = node else {
            return Err(RoadmapError::InvalidRoadmap {
                message: "lists must contain only list items".to_owned(),
                location: None,
            });
        };
        rendered.push(render_list_item(
            item,
            indent,
            &list_item_prefix(
                item,
                list.ordered,
                list.start.unwrap_or(1) + list_offset(index)?,
            ),
            source,
        )?);
    }
    Ok(rendered.join("\n"))
}

/// Render one list item with the given marker state.
fn render_list_item(
    item: &ListItem,
    indent: usize,
    prefix: &str,
    source: Option<&str>,
) -> RoadmapResult<String> {
    let first = item
        .children
        .first()
        .ok_or_else(|| RoadmapError::InvalidRoadmap {
            message: "list items must contain at least one child block".to_owned(),
            location: None,
        })?;
    let mut lines = vec![render_first_item_block(first, prefix, source)?];
    for child in item.children.iter().skip(1) {
        lines.push(indent_block(
            &render_block_in(child, 0, source)?,
            prefix.len(),
        ));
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
fn render_first_item_block(
    first: &Node,
    prefix: &str,
    source: Option<&str>,
) -> RoadmapResult<String> {
    let body = match first {
        Node::Paragraph(paragraph) => inline::render_inline_in(&paragraph.children, source)?,
        other => render_item_summary(&render_block_in(other, 0, source)?, prefix.len()),
    };
    Ok(format!("{prefix}{body}"))
}

/// Convert a zero-based list index into a renderable ordinal offset.
fn list_offset(index: usize) -> RoadmapResult<u32> {
    u32::try_from(index).map_err(|_| RoadmapError::InvalidRoadmap {
        message: "list item count exceeds supported numbering range".to_owned(),
        location: None,
    })
}
