//! GitHub-flavoured Markdown table rendering.

use markdown::mdast::{AlignKind, Node, Table};

use super::{indent_block, inline::render_inline_in};
use crate::roadmap::error::{RoadmapError, RoadmapResult};

/// Render a GitHub-flavoured Markdown table.
pub(super) fn render_table(
    table: &Table,
    indent: usize,
    source: Option<&str>,
) -> RoadmapResult<String> {
    let rows = table
        .children
        .iter()
        .map(|row| render_table_row(row, source))
        .collect::<RoadmapResult<Vec<_>>>()?;
    let header = rows.first().ok_or_else(|| RoadmapError::InvalidRoadmap {
        message: "tables must contain at least one row".to_owned(),
        location: None,
    })?;
    validate_table_widths(&rows, header.len())?;
    let mut lines = vec![
        render_table_line(header),
        render_table_line(&render_table_delimiter(&table.align, header.len())),
    ];
    lines.extend(rows.iter().skip(1).map(|row| render_table_line(row)));
    Ok(indent_block(&lines.join("\n"), indent))
}

/// Ensure table rows all have the same cell count as the header.
fn validate_table_widths(rows: &[Vec<String>], width: usize) -> RoadmapResult<()> {
    for row in rows.iter().skip(1) {
        if row.len() != width {
            return Err(RoadmapError::InvalidRoadmap {
                message: "table rows must have the same width as the header".to_owned(),
                location: None,
            });
        }
    }
    Ok(())
}

/// Render one mdast table row into cell text.
fn render_table_row(node: &Node, source: Option<&str>) -> RoadmapResult<Vec<String>> {
    let Node::TableRow(row) = node else {
        return Err(RoadmapError::InvalidRoadmap {
            message: "tables must contain only table rows".to_owned(),
            location: None,
        });
    };
    row.children
        .iter()
        .map(|cell| render_table_cell(cell, source))
        .collect::<RoadmapResult<Vec<_>>>()
}

/// Render one mdast table cell.
fn render_table_cell(node: &Node, source: Option<&str>) -> RoadmapResult<String> {
    let Node::TableCell(cell) = node else {
        return Err(RoadmapError::InvalidRoadmap {
            message: "table rows must contain only table cells".to_owned(),
            location: None,
        });
    };
    render_inline_in(&cell.children, source)
}

/// Render table delimiters for the declared alignments.
fn render_table_delimiter(align: &[AlignKind], width: usize) -> Vec<String> {
    (0..width)
        .map(
            |index| match align.get(index).copied().unwrap_or(AlignKind::None) {
                AlignKind::Left => ":---".to_owned(),
                AlignKind::Right => "---:".to_owned(),
                AlignKind::Center => ":---:".to_owned(),
                AlignKind::None => "---".to_owned(),
            },
        )
        .collect()
}

/// Render a full table row line.
fn render_table_line(cells: &[String]) -> String { format!("| {} |", cells.join(" | ")) }
