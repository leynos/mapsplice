//! Unit tests for table-aware export drift reporting.

use crate::roadmap::export::{
    drift::differences,
    schema::{ExportDocument, ExportEntry, ExportPhase, ExportStep, ExportTable, FORMAT_VERSION},
};

/// Build a table entry from rendered header and body rows.
fn table_entry(header: &[&str], rows: &[&[&str]]) -> ExportEntry {
    ExportEntry {
        key: None,
        value: String::new(),
        entries: Vec::new(),
        table: Some(ExportTable {
            header: header.iter().map(|cell| (*cell).to_owned()).collect(),
            rows: rows
                .iter()
                .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
                .collect(),
        }),
    }
}

/// Build a plain entry with no table payload.
fn plain_entry(value: &str) -> ExportEntry {
    ExportEntry {
        key: None,
        value: value.to_owned(),
        entries: Vec::new(),
        table: None,
    }
}

/// Wrap entries in a document with one phase, one step and no tasks.
fn document(entries: Vec<ExportEntry>) -> ExportDocument {
    ExportDocument {
        format_version: FORMAT_VERSION,
        phases: vec![ExportPhase {
            number: "1".to_owned(),
            title: "Phase".to_owned(),
            entries,
            requires: Vec::new(),
            steps: vec![ExportStep {
                number: "1.1".to_owned(),
                title: "Step".to_owned(),
                question: None,
                entries: Vec::new(),
                requires: Vec::new(),
                tasks: Vec::new(),
                trailing: Vec::new(),
            }],
            trailing: Vec::new(),
        }],
    }
}

#[test]
fn a_new_table_is_reported_as_an_added_entry() {
    let committed = document(vec![plain_entry("Prose.")]);
    let fresh = document(vec![
        plain_entry("Prose."),
        table_entry(&["Item"], &[&["A"]]),
    ]);

    let reported = differences(&committed, &fresh);

    assert!(
        reported.contains(&"+ phase 1 entry 2 added".to_owned()),
        "unexpected drift report: {reported:?}"
    );
}

#[test]
fn a_changed_table_cell_is_reported_by_row() {
    let committed = document(vec![table_entry(&["Item", "Note"], &[&["A", "B"]])]);
    let fresh = document(vec![table_entry(&["Item", "Note"], &[&["A", "C"]])]);

    let reported = differences(&committed, &fresh);

    assert!(
        reported.contains(&"~ phase 1 entry 1 table row 1: \"A | B\" -> \"A | C\"".to_owned()),
        "unexpected drift report: {reported:?}"
    );
}

#[test]
fn an_added_table_row_is_reported() {
    let committed = document(vec![table_entry(&["Item", "Note"], &[&["A", "B"]])]);
    let fresh = document(vec![table_entry(
        &["Item", "Note"],
        &[&["A", "B"], &["C", "D"]],
    )]);

    let reported = differences(&committed, &fresh);

    assert!(
        reported.contains(&"+ phase 1 entry 1 table row 2 added".to_owned()),
        "unexpected drift report: {reported:?}"
    );
}

#[test]
fn a_removed_table_row_is_reported() {
    let committed = document(vec![table_entry(
        &["Item", "Note"],
        &[&["A", "B"], &["C", "D"]],
    )]);
    let fresh = document(vec![table_entry(&["Item", "Note"], &[&["A", "B"]])]);

    let reported = differences(&committed, &fresh);

    assert!(
        reported.contains(&"- phase 1 entry 1 table row 2 removed".to_owned()),
        "unexpected drift report: {reported:?}"
    );
}

#[test]
fn a_changed_table_header_is_reported() {
    let committed = document(vec![table_entry(&["Item", "Note"], &[&["A", "B"]])]);
    let fresh = document(vec![table_entry(&["Item", "Detail"], &[&["A", "B"]])]);

    let reported = differences(&committed, &fresh);

    assert!(
        reported.contains(
            &"~ phase 1 entry 1 table header: [\"Item\", \"Note\"] -> [\"Item\", \"Detail\"]"
                .to_owned()
        ),
        "unexpected drift report: {reported:?}"
    );
}

#[test]
fn a_table_appearing_or_disappearing_is_reported() {
    let with_table = document(vec![table_entry(&["Item"], &[&["A"]])]);
    let without_table = document(vec![plain_entry("")]);

    let added = differences(&without_table, &with_table);
    let removed = differences(&with_table, &without_table);

    assert!(
        added.contains(&"+ phase 1 entry 1 table added".to_owned()),
        "unexpected drift report: {added:?}"
    );
    assert!(
        removed.contains(&"- phase 1 entry 1 table removed".to_owned()),
        "unexpected drift report: {removed:?}"
    );
}

#[test]
fn an_unchanged_table_reports_no_differences() {
    let committed = document(vec![table_entry(&["Item", "Note"], &[&["A", "B"]])]);
    let fresh = committed.clone();

    assert_eq!(
        differences(&committed, &fresh),
        Vec::<String>::new(),
        "an unchanged table must not report drift"
    );
}
