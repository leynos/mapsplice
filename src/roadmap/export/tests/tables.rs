//! Unit tests for GFM table mapping in phase and step content.

use std::collections::HashSet;

use proptest::prelude::*;
use rstest::rstest;

use super::{at, markdown_nodes, roadmap, task};
use crate::roadmap::export::{
    blocks::task_content,
    region::{entries, step_content},
    schema::{ExportEntry, ExportTable},
};

/// A phase preamble table followed by one step and one task.
const PHASE_PREAMBLE_TABLE: &str = concat!(
    "## 1. Phase\n\n",
    "| Item | Note |\n",
    "| ---- | ---- |\n",
    "| A    | B    |\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. Task.\n",
);

/// A table after the last task of the final phase.
const TRAILING_TABLE: &str = concat!(
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. Task.\n\n",
    "The following boundaries remain explicit after this phase.\n\n",
    "| Deferred scope | Reopening evidence |\n",
    "| -------------- | ------------------ |\n",
    "| Zoom           | Real fixtures      |\n",
);

/// A step whose body holds a table before the task list.
const STEP_BODY_TABLE: &str = concat!(
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "| Goal | Evidence |\n",
    "| ---- | -------- |\n",
    "| Ship | Tests    |\n\n",
    "- [ ] 1.1.1. Task.\n",
);

/// Assert the first entry's table has `header` and the single `row`.
fn assert_first_table(exported: &[ExportEntry], header: &[&str], row: &[&str]) {
    let table = at(exported, 0)
        .table
        .as_ref()
        .expect("the table should export structured rows");
    assert_eq!(table.header, header, "the header cells must match");
    assert_eq!(
        table.rows,
        vec![
            row.iter()
                .map(|cell| (*cell).to_owned())
                .collect::<Vec<_>>()
        ],
        "the body row must match"
    );
}

#[rstest]
#[case::phase_preamble(PHASE_PREAMBLE_TABLE, &["Item", "Note"], &["A", "B"])]
#[case::step_body(STEP_BODY_TABLE, &["Goal", "Evidence"], &["Ship", "Tests"])]
fn phase_and_step_tables_export_their_cells(
    #[case] source: &str,
    #[case] header: &[&str],
    #[case] row: &[&str],
) {
    let document = roadmap(source);
    let phase = document
        .phases
        .first()
        .expect("fixture should have a phase");
    let exported = if source == PHASE_PREAMBLE_TABLE {
        entries(&phase.body).expect("phase preamble table should export")
    } else {
        let step = phase.steps.first().expect("fixture should have a step");
        let (question, exported) = step_content(&step.body).expect("step content should export");
        assert_eq!(question, None, "a table is not a step question");
        exported
    };

    assert_first_table(&exported, header, row);
}

#[test]
fn trailing_table_after_the_last_task_exports_header_and_rows() {
    let document = roadmap(TRAILING_TABLE);
    let step = document
        .phases
        .first()
        .and_then(|phase| phase.steps.first())
        .expect("fixture should have a step");
    let exported = entries(&step.trailing).expect("trailing content should export");

    assert_eq!(
        at(&exported, 0).value.as_deref(),
        Some("The following boundaries remain explicit after this phase."),
        "the paragraph before the table must still export"
    );
    let table = at(&exported, 1)
        .table
        .as_ref()
        .expect("the trailing table should export structured rows");
    assert_eq!(
        table.header,
        ["Deferred scope", "Reopening evidence"],
        "the trailing table header must match"
    );
    assert_eq!(
        table.rows,
        vec![vec!["Zoom".to_owned(), "Real fixtures".to_owned()]],
        "the trailing table body row must match"
    );
}

#[test]
fn ragged_body_rows_are_normalized_to_the_header_width() {
    let exported = entries(&markdown_nodes(concat!(
        "| A | B |\n",
        "| - | - |\n",
        "| X |\n",
        "| Y | Z | W |\n",
    )))
    .expect("a ragged table should export");
    let table = at(&exported, 0)
        .table
        .as_ref()
        .expect("the table should export structured rows");

    assert_eq!(
        table.rows,
        vec![
            vec!["X".to_owned(), String::new()],
            vec!["Y".to_owned(), "Z".to_owned()],
        ],
        "short rows must be padded and excess cells dropped to the header width"
    );
}

#[test]
fn table_cells_follow_the_inline_rendering_rules() {
    let exported = entries(&markdown_nodes(concat!(
        "| Style | Value |\n",
        "| ----- | ----- |\n",
        "| **bold** | `code` |\n",
    )))
    .expect("a table should export");
    let table = at(&exported, 0)
        .table
        .as_ref()
        .expect("the table should export structured rows");

    assert_eq!(table.header, ["Style", "Value"], "the header must match");
    assert_eq!(
        table.rows,
        vec![vec!["**bold**".to_owned(), "`code`".to_owned()]],
        "cells must render with the inline rules, keeping Markdown delimiters"
    );
}

#[test]
fn a_non_table_entry_has_no_table_payload() {
    let exported = entries(&markdown_nodes("Plain paragraph.\n")).expect("prose should export");

    assert!(
        at(&exported, 0).table.is_none(),
        "a paragraph entry must not carry a table"
    );
}

#[test]
fn table_rows_are_ordered_and_keep_every_row() {
    let exported = entries(&markdown_nodes(concat!(
        "| Item | Note |\n",
        "| ---- | ---- |\n",
        "| A    | B    |\n",
        "| C    | D    |\n",
    )))
    .expect("a multi-row table should export");
    let table = at(&exported, 0)
        .table
        .as_ref()
        .expect("the table should export structured rows");

    assert_eq!(
        table.rows,
        vec![
            vec!["A".to_owned(), "B".to_owned()],
            vec!["C".to_owned(), "D".to_owned()],
        ],
        "rows must stay in source order"
    );
}

#[test]
fn a_table_after_an_empty_label_attaches_nothing_to_that_label() {
    let exported = entries(&markdown_nodes(concat!(
        "See:\n\n",
        "| Item | Note |\n",
        "| ---- | ---- |\n",
        "| A    | B    |\n",
    )))
    .expect("a labelled paragraph followed by a table should export");

    assert_eq!(
        at(&exported, 0).key.as_deref(),
        Some("See"),
        "the empty labelled paragraph keeps its entry"
    );
    assert!(
        at(&exported, 0).table.is_none(),
        "the table must not be folded into the labelled entry"
    );
    assert!(
        at(&exported, 1).table.is_some(),
        "the table must be an entry of its own"
    );
}

#[test]
fn a_table_under_a_phase_bullet_exports_as_a_nested_entry() {
    let exported = entries(&markdown_nodes(concat!(
        "See:\n\n",
        "- A bullet with a table.\n\n",
        "  | Item | Note |\n",
        "  | ---- | ---- |\n",
        "  | A    | B    |\n",
    )))
    .expect("a bullet-nested phase table should export");

    let nested = at(&at(&exported, 0).entries, 0);
    let table = nested
        .entries
        .first()
        .and_then(|entry| entry.table.as_ref())
        .expect("the nested table should export structured rows");
    assert_eq!(table.header, ["Item", "Note"], "the header must match");
}

#[test]
fn task_body_tables_fail_with_a_list_suggestion() {
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n\n",
        "  | Item | Note |\n",
        "  | ---- | ---- |\n",
        "  | A    | B    |\n",
    );
    let error = task_content(&task(source), &HashSet::new())
        .expect_err("a task-body table must be rejected");
    let diagnostic = error.to_string();

    assert!(
        diagnostic.contains("tables are not supported in task bodies; express the rows as a list"),
        "the diagnostic should suggest a list: {diagnostic}"
    );
    assert!(
        diagnostic.contains("line 7, column 3"),
        "the diagnostic should carry the table's location: {diagnostic}"
    );
}

/// Render a two-column table whose cells are padded by `padding` spaces.
///
/// The delimiter row is always at least two dashes wide, as GFM requires, and
/// the padding around each cell is cosmetic. Export must ignore it.
fn padded_table(header: &(String, String), row: &(String, String), padding: usize) -> String {
    let pad = " ".repeat(padding);
    let dashes = "-".repeat(4 + padding);
    format!(
        "|{pad}{} |{} {} |\n| {dashes} | {dashes} |\n|{pad}{} |{} {} |\n",
        header.0, pad, header.1, row.0, pad, row.1
    )
}

proptest! {
    /// Table export ignores cosmetic cell padding and column spacing, so the
    /// same cells always map to the same structured payload.
    #[test]
    fn table_export_is_independent_of_cell_padding(
        first in "[a-z]{2,6}",
        second in "[a-z]{2,6}",
        padding in 0usize..4,
    ) {
        let header = (first.clone(), second.clone());
        let row = (second, first);
        let compact = padded_table(&header, &row, 0);
        let padded = padded_table(&header, &row, padding);

        let compact_payload = table_of(&compact);
        let padded_payload = table_of(&padded);

        prop_assert_eq!(
            compact_payload,
            padded_payload,
            "padding must not change the exported cells"
        );
    }
}

/// Export a Markdown fixture and return its first table payload.
fn table_of(source: &str) -> ExportTable {
    entries(&markdown_nodes(source))
        .expect("table fixture should export")
        .first()
        .and_then(|entry| entry.table.clone())
        .expect("fixture should export a table")
}
