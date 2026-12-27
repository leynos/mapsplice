//! GFM table mapping for phase and step content.
//!
//! A table outside a task is roadmap content, so it becomes one ordered
//! `ExportEntry` carrying structured cells instead of stopping the export.
//! Cells reuse the paragraph inline rules: code spans and emphasis keep their
//! Markdown delimiters, plain text stays literal, and whitespace collapses.
//!
//! Tables inside task bodies remain unsupported. The export adapter rejects
//! them with a diagnostic that names the block and suggests a list, because a
//! list is the supported way to record structured detail inside a task.

use markdown::mdast::{Node, Table};

use super::{
    blocks::{invalid_at, invalid_node},
    schema::{ExportEntry, ExportTable},
    text::render_text,
};
use crate::roadmap::error::{RoadmapError, RoadmapResult};

/// Build the located diagnostic for a table inside a task body or detail.
///
/// Both the task-body and checkbox-detail mappers call this so the suggestion
/// is stated once. The position comes from the table itself, so the diagnostic
/// points at the table rather than at its parent list item.
pub(super) fn reject_task_table(table: &Table) -> RoadmapError {
    invalid_at(
        table.position.as_ref(),
        "tables are not supported in task bodies; express the rows as a list".to_owned(),
    )
}

/// Convert a GFM table into an export entry with structured rows.
///
/// The first mdast table row is the header; every later row becomes one body
/// row. Body rows are normalized to the header width so a ragged source table
/// still satisfies the documented one-value-per-column contract: short rows are
/// padded with empty cells and cells beyond the header width are dropped, which
/// matches GitHub-flavoured Markdown rendering.
pub(super) fn table_entry(table: &Table) -> RoadmapResult<ExportEntry> {
    let payload = export_table(table)?;
    Ok(ExportEntry {
        key: None,
        value: Some(String::new()),
        entries: Vec::new(),
        table: Some(payload),
    })
}

/// Map an mdast table to rendered header and body rows.
fn export_table(table: &Table) -> RoadmapResult<ExportTable> {
    let rendered = table
        .children
        .iter()
        .map(table_row)
        .collect::<RoadmapResult<Vec<_>>>()?;
    let mut rows = rendered.into_iter();
    let Some(header) = rows.next() else {
        return Err(invalid_at(
            table.position.as_ref(),
            "tables must contain a header row".to_owned(),
        ));
    };
    let width = header.len();
    Ok(ExportTable {
        header,
        rows: rows.map(|row| normalize_row(row, width)).collect(),
    })
}

/// Resize one body row to exactly `width` cells, padding or truncating as needed.
fn normalize_row(mut row: Vec<String>, width: usize) -> Vec<String> {
    row.resize(width, String::new());
    row
}

/// Render one mdast table row into its cell strings.
fn table_row(node: &Node) -> RoadmapResult<Vec<String>> {
    let Node::TableRow(row) = node else {
        return Err(invalid_node(node, "tables must contain only table rows"));
    };
    row.children.iter().map(table_cell).collect()
}

/// Render one mdast table cell with the export inline rules.
fn table_cell(node: &Node) -> RoadmapResult<String> {
    let Node::TableCell(cell) = node else {
        return Err(invalid_node(
            node,
            "table rows must contain only table cells",
        ));
    };
    render_text(&cell.children)
}
