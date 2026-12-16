//! Unit tests for table-aware export drift reporting.

use rstest::rstest;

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
            design_document_requires: Vec::new(),
            steps: vec![ExportStep {
                number: "1.1".to_owned(),
                title: "Step".to_owned(),
                question: None,
                entries: Vec::new(),
                requires: Vec::new(),
                design_document_requires: Vec::new(),
                tasks: Vec::new(),
                trailing: Vec::new(),
            }],
            trailing: Vec::new(),
        }],
    }
}

/// One finite table-drift scenario and the complete report it must produce.
#[derive(Clone, Copy)]
enum Scenario {
    /// A single body cell changes value.
    CellChanged,
    /// A body row is appended.
    RowAdded,
    /// A body row is dropped.
    RowRemoved,
    /// A header cell changes value.
    HeaderChanged,
    /// An entry gains a table payload.
    TableAdded,
    /// An entry loses its table payload.
    TableRemoved,
}

/// Build the committed and fresh entries plus the expected complete report.
fn scenario(scenario: Scenario) -> (Vec<ExportEntry>, Vec<ExportEntry>, Vec<String>) {
    let table = || table_entry(&["Item", "Note"], &[&["A", "B"]]);
    match scenario {
        Scenario::CellChanged => (
            vec![table()],
            vec![table_entry(&["Item", "Note"], &[&["A", "C"]])],
            vec![r#"~ phase 1 entry 1 table row 1: ["A", "B"] -> ["A", "C"]"#.to_owned()],
        ),
        Scenario::RowAdded => (
            vec![table()],
            vec![table_entry(&["Item", "Note"], &[&["A", "B"], &["C", "D"]])],
            vec!["+ phase 1 entry 1 table row 2 added".to_owned()],
        ),
        Scenario::RowRemoved => (
            vec![table_entry(&["Item", "Note"], &[&["A", "B"], &["C", "D"]])],
            vec![table()],
            vec!["- phase 1 entry 1 table row 2 removed".to_owned()],
        ),
        Scenario::HeaderChanged => (
            vec![table()],
            vec![table_entry(&["Item", "Detail"], &[&["A", "B"]])],
            vec![
                "~ phase 1 entry 1 table header: [\"Item\", \"Note\"] -> [\"Item\", \"Detail\"]"
                    .to_owned(),
            ],
        ),
        Scenario::TableAdded => (
            vec![plain_entry("")],
            vec![table_entry(&["Item"], &[&["A"]])],
            vec!["+ phase 1 entry 1 table added".to_owned()],
        ),
        Scenario::TableRemoved => (
            vec![table_entry(&["Item"], &[&["A"]])],
            vec![plain_entry("")],
            vec!["- phase 1 entry 1 table removed".to_owned()],
        ),
    }
}

#[rstest]
#[case::cell_changed(Scenario::CellChanged)]
#[case::row_added(Scenario::RowAdded)]
#[case::row_removed(Scenario::RowRemoved)]
#[case::header_changed(Scenario::HeaderChanged)]
#[case::table_added(Scenario::TableAdded)]
#[case::table_removed(Scenario::TableRemoved)]
fn table_drift_reports_the_complete_expected_change(#[case] chosen: Scenario) {
    let (committed_entries, fresh_entries, expected) = scenario(chosen);

    let reported = differences(&document(committed_entries), &document(fresh_entries));

    assert_eq!(
        reported, expected,
        "each case must produce exactly the expected drift report"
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
