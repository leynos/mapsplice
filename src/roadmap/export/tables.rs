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
use crate::error::{MapspliceError, Result};

/// Build the located diagnostic for a table inside a task body or detail.
///
/// Both the task-body and checkbox-detail mappers call this so the suggestion
/// is stated once. The position comes from the table itself, so the diagnostic
/// points at the table rather than at its parent list item.
pub(super) fn reject_task_table(table: &Table) -> MapspliceError {
    invalid_at(
        table.position.as_ref(),
        "tables are not supported in task bodies; express the rows as a list".to_owned(),
    )
}

/// Convert a GFM table into an export entry with structured rows.
///
/// The first mdast table row is the header; every later row becomes one body
/// row. Rows are emitted even when they contain no cells, so a malformed table
/// is visible in the export rather than silently shortened.
pub(super) fn table_entry(table: &Table) -> Result<ExportEntry> {
    let payload = export_table(table)?;
    Ok(ExportEntry {
        key: None,
        value: String::new(),
        entries: Vec::new(),
        table: Some(payload),
    })
}

/// Map an mdast table to rendered header and body rows.
fn export_table(table: &Table) -> Result<ExportTable> {
    let rendered = table
        .children
        .iter()
        .map(table_row)
        .collect::<Result<Vec<_>>>()?;
    let mut rows = rendered.into_iter();
    let Some(header) = rows.next() else {
        return Err(invalid_at(
            table.position.as_ref(),
            "tables must contain a header row".to_owned(),
        ));
    };
    Ok(ExportTable {
        header,
        rows: rows.collect(),
    })
}

/// Render one mdast table row into its cell strings.
fn table_row(node: &Node) -> Result<Vec<String>> {
    let Node::TableRow(row) = node else {
        return Err(invalid_node(node, "tables must contain only table rows"));
    };
    row.children.iter().map(table_cell).collect()
}

/// Render one mdast table cell with the export inline rules.
fn table_cell(node: &Node) -> Result<String> {
    let Node::TableCell(cell) = node else {
        return Err(invalid_node(
            node,
            "table rows must contain only table cells",
        ));
    };
    render_text(&cell.children)
}
