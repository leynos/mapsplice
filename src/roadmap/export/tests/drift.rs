//! Unit tests for semantic export drift reporting.

use rstest::rstest;

use crate::roadmap::export::{
    drift::differences,
    schema::{
        ExportDetail,
        ExportDocument,
        ExportEntry,
        ExportExternalRequirement,
        ExportPhase,
        ExportState,
        ExportStep,
        ExportTask,
        ExternalRequirement,
        FORMAT_VERSION,
    },
};

/// Construct a plain export entry with nested entries.
fn entry(key: Option<&str>, value: &str, nested: Vec<ExportEntry>) -> ExportEntry {
    ExportEntry {
        key: key.map(str::to_owned),
        value: value.to_owned(),
        entries: nested,
        table: None,
    }
}

/// Construct an export detail.
fn detail(
    number: Option<&str>,
    title: &str,
    entries: Vec<ExportEntry>,
    nested: Vec<ExportDetail>,
) -> ExportDetail {
    ExportDetail {
        number: number.map(str::to_owned),
        title: title.to_owned(),
        state: ExportState::Open,
        requires: Vec::new(),
        design_document_requires: Vec::new(),
        entries,
        details: nested,
    }
}

/// Construct a task with one entry and one structural detail.
fn task(number: &str) -> ExportTask {
    ExportTask {
        number: number.to_owned(),
        title: "Task title".to_owned(),
        external_requires: Vec::new(),
        state: ExportState::Open,
        requires: Vec::new(),
        design_document_requires: Vec::new(),
        entries: vec![entry(None, "Task entry", Vec::new())],
        details: vec![detail(Some("1.1.1.1"), "Detail", Vec::new(), Vec::new())],
    }
}
/// Construct a step with one task.
fn step(number: &str) -> ExportStep {
    ExportStep {
        number: number.to_owned(),
        title: "Step title".to_owned(),
        question: Some("Question?".to_owned()),
        entries: Vec::new(),
        requires: Vec::new(),
        design_document_requires: Vec::new(),
        tasks: vec![task("1.1.1")],
        trailing: Vec::new(),
    }
}

/// Construct a phase with one step.
fn phase(number: &str) -> ExportPhase {
    ExportPhase {
        number: number.to_owned(),
        title: "Phase title".to_owned(),
        entries: Vec::new(),
        requires: Vec::new(),
        design_document_requires: Vec::new(),
        steps: vec![step("1.1")],
        trailing: Vec::new(),
    }
}

/// Construct a document with the supplied phases.
fn document(phases: Vec<ExportPhase>) -> ExportDocument {
    ExportDocument {
        format_version: FORMAT_VERSION,
        phases,
    }
}

/// Compare every reported line, preserving the order of the drift report.
fn assert_report(actual: &[String], expected: &[&str]) {
    let lines: Vec<&str> = actual.iter().map(String::as_str).collect();
    assert_eq!(
        lines, expected,
        "drift lines should match the expected ordered report"
    );
}

/// Borrow the first phase of a fixture document.
fn phase_mut(document: &mut ExportDocument) -> &mut ExportPhase {
    document
        .phases
        .first_mut()
        .expect("fixture should have a phase")
}

/// Borrow the first step of the first phase.
fn step_mut(document: &mut ExportDocument) -> &mut ExportStep {
    phase_mut(document)
        .steps
        .first_mut()
        .expect("fixture should have a step")
}

/// Borrow the first task of the first step.
fn task_mut(document: &mut ExportDocument) -> &mut ExportTask {
    step_mut(document)
        .tasks
        .first_mut()
        .expect("fixture should have a task")
}

/// Borrow the first detail of the first task.
fn detail_mut(document: &mut ExportDocument) -> &mut ExportDetail {
    task_mut(document)
        .details
        .first_mut()
        .expect("fixture should have a detail")
}

/// Borrow the first nested detail of the first task detail.
fn nested_detail_mut(document: &mut ExportDocument) -> &mut ExportDetail {
    detail_mut(document)
        .details
        .first_mut()
        .expect("fixture should have a nested detail")
}

#[test]
fn identical_documents_have_no_differences() {
    let committed = document(vec![phase("1")]);
    let fresh = committed.clone();

    assert_eq!(differences(&committed, &fresh), Vec::<String>::new());
}

#[test]
fn a_format_version_change_is_reported_first() {
    let committed = document(vec![phase("1")]);
    let mut fresh = committed.clone();
    fresh.format_version = FORMAT_VERSION + 1;

    let reported = differences(&committed, &fresh);

    assert_eq!(
        reported,
        vec![format!(
            "~ format_version: {FORMAT_VERSION} -> {}",
            FORMAT_VERSION + 1
        )],
        "a version-only change should report exactly the version transition"
    );
}

#[test]
fn phase_additions_removals_and_order_changes_are_reported() {
    let committed = document(vec![phase("1"), phase("2")]);
    let mut fresh = document(vec![phase("2"), phase("3")]);
    phase_mut(&mut fresh).title = "Renamed".to_owned();

    let reported = differences(&committed, &fresh);

    assert_report(
        &reported,
        &[
            "~ roadmap phases order: [\"1\", \"2\"] -> [\"2\", \"3\"]",
            "~ phase 2 title: \"Phase title\" -> \"Renamed\"",
            "+ phase 3 added",
            "- phase 1 removed",
        ],
    );
}

#[test]
fn step_additions_removals_and_field_changes_are_reported() {
    let mut committed = document(vec![phase("1")]);
    let mut extra_step = step_mut(&mut committed).clone();
    extra_step.number = "1.2".to_owned();
    phase_mut(&mut committed).steps.push(extra_step);
    let mut fresh = committed.clone();
    phase_mut(&mut fresh)
        .steps
        .last_mut()
        .expect("second step")
        .number = "1.3".to_owned();
    step_mut(&mut fresh).question = None;
    step_mut(&mut fresh).requires = vec!["1.1.1".to_owned()];

    let reported = differences(&committed, &fresh);

    assert_report(
        &reported,
        &[
            "~ phase 1 steps order: [\"1.1\", \"1.2\"] -> [\"1.1\", \"1.3\"]",
            "~ step 1.1 question: Some(\"Question?\") -> None",
            "~ step 1.1 requires: [] -> [\"1.1.1\"]",
            "+ step 1.3 added",
            "- step 1.2 removed",
        ],
    );
}

#[test]
fn task_additions_removals_and_field_changes_are_reported() {
    let mut committed = document(vec![phase("1")]);
    step_mut(&mut committed).tasks = vec![task("1.1.1"), task("1.1.2")];
    let mut fresh = committed.clone();
    step_mut(&mut fresh).tasks = vec![task("1.1.1"), task("1.1.3")];
    task_mut(&mut fresh).title = "Changed".to_owned();
    task_mut(&mut fresh).state = ExportState::Done;
    task_mut(&mut fresh).requires = vec!["1.1.2".to_owned()];

    let reported = differences(&committed, &fresh);

    assert_report(
        &reported,
        &[
            "~ step 1.1 tasks order: [\"1.1.1\", \"1.1.2\"] -> [\"1.1.1\", \"1.1.3\"]",
            "~ task 1.1.1 title: \"Task title\" -> \"Changed\"",
            "~ task 1.1.1 state: \"open\" -> \"done\"",
            "~ task 1.1.1 requires: [] -> [\"1.1.2\"]",
            "+ task 1.1.3 added",
            "- task 1.1.2 removed",
        ],
    );
}

#[test]
fn entry_changes_additions_and_removals_are_reported_at_every_level() {
    let mut committed = document(vec![phase("1")]);
    task_mut(&mut committed).entries = vec![
        entry(Some("Key"), "value", Vec::new()),
        entry(None, "second", Vec::new()),
    ];
    let mut fresh = committed.clone();
    task_mut(&mut fresh).entries = vec![
        entry(
            Some("Key"),
            "changed",
            vec![entry(None, "nested", Vec::new())],
        ),
        entry(None, "third", Vec::new()),
    ];

    let reported = differences(&committed, &fresh);

    assert!(reported.contains(&"~ task 1.1.1 entry 1 value: \"value\" -> \"changed\"".to_owned()));
    assert!(reported.contains(&"+ task 1.1.1 entry 1 entry 1 added".to_owned()));
    assert!(reported.contains(&"~ task 1.1.1 entry 2 value: \"second\" -> \"third\"".to_owned()));
}

#[test]
fn entry_removals_beyond_the_new_length_are_reported() {
    let mut committed = document(vec![phase("1")]);
    phase_mut(&mut committed).entries = vec![
        entry(None, "first", Vec::new()),
        entry(None, "second", Vec::new()),
    ];
    let mut fresh = committed.clone();
    phase_mut(&mut fresh).entries.truncate(1);

    let reported = differences(&committed, &fresh);

    assert!(reported.contains(&"- phase 1 entry 2 removed".to_owned()));
}

#[test]
fn numbered_detail_changes_additions_and_removals_are_reported() {
    let mut committed = document(vec![phase("1")]);
    task_mut(&mut committed).details = vec![
        detail(Some("1.1.1.1"), "First", Vec::new(), Vec::new()),
        detail(Some("1.1.1.2"), "Second", Vec::new(), Vec::new()),
    ];
    let mut fresh = committed.clone();
    task_mut(&mut fresh).details = vec![
        detail(Some("1.1.1.1"), "Renamed", Vec::new(), Vec::new()),
        detail(Some("1.1.1.3"), "Third", Vec::new(), Vec::new()),
    ];
    detail_mut(&mut fresh).state = ExportState::Done;
    detail_mut(&mut fresh).requires = vec!["1.1.2".to_owned()];

    let reported = differences(&committed, &fresh);

    assert_report(
        &reported,
        &[
            "~ task 1.1.1 details order: [\"1.1.1.1\", \"1.1.1.2\"] -> [\"1.1.1.1\", \"1.1.1.3\"]",
            "~ sub-task 1.1.1.1 title: \"First\" -> \"Renamed\"",
            "~ sub-task 1.1.1.1 state: \"open\" -> \"done\"",
            "~ sub-task 1.1.1.1 requires: [] -> [\"1.1.2\"]",
            "+ sub-task 1.1.1.3 added",
            "- sub-task 1.1.1.2 removed",
        ],
    );
}

#[rstest]
fn a_detail_external_requirement_change_is_reported() {
    let mut committed = document(vec![phase("1")]);
    task_mut(&mut committed).details =
        vec![detail(Some("1.1.1.1"), "Detail", Vec::new(), Vec::new())];
    detail_mut(&mut committed).design_document_requires = vec![ExportExternalRequirement {
        document: "RFC-0002".to_owned(),
        refs: vec!["G1".to_owned()],
    }];

    let mut fresh = committed.clone();
    if let Some(requirement) = detail_mut(&mut fresh).design_document_requires.first_mut() {
        requirement.refs = vec!["G2".to_owned()];
    }

    let reported = differences(&committed, &fresh);

    assert!(
        reported.contains(
            &"~ sub-task 1.1.1.1 design_document_requires: RFC-0002 [G1] -> RFC-0002 [G2]"
                .to_owned()
        ),
        "a detail-level external requirement change should be reported: {reported:?}"
    );
}

#[test]
fn unnumbered_details_match_by_source_ordinal() {
    let mut committed = document(vec![phase("1")]);
    task_mut(&mut committed).details = vec![
        detail(None, "First", Vec::new(), Vec::new()),
        detail(None, "Second", Vec::new(), Vec::new()),
    ];
    let mut fresh = committed.clone();
    task_mut(&mut fresh).details.truncate(1);

    let reported = differences(&committed, &fresh);

    assert_report(
        &reported,
        &[
            r#"~ task 1.1.1 details order: ["detail 1", "detail 2"] -> ["detail 1"]"#,
            "- detail 2 of task 1.1.1 removed",
        ],
    );
}

#[test]
fn added_unnumbered_details_are_reported_by_ordinal() {
    let mut committed = document(vec![phase("1")]);
    task_mut(&mut committed).details = vec![detail(None, "First", Vec::new(), Vec::new())];
    let mut fresh = committed.clone();
    task_mut(&mut fresh).details = vec![
        detail(None, "First", Vec::new(), Vec::new()),
        detail(None, "Second", Vec::new(), Vec::new()),
    ];

    let reported = differences(&committed, &fresh);

    assert!(reported.contains(&"+ detail 2 of task 1.1.1 added".to_owned()));
}

#[test]
fn nested_detail_drift_names_its_preformatted_owner() {
    let mut committed = document(vec![phase("1")]);
    detail_mut(&mut committed).details = vec![detail(None, "Nested", Vec::new(), Vec::new())];
    let mut fresh = committed.clone();
    nested_detail_mut(&mut fresh).title = "Changed".to_owned();

    let reported = differences(&committed, &fresh);

    assert!(
        reported.contains(
            &"~ detail 1 of sub-task 1.1.1.1 title: \"Nested\" -> \"Changed\"".to_owned()
        )
    );
}

#[rstest]
fn external_requirement_changes_are_reported_only_when_they_differ() {
    let mut committed = document(vec![phase("1")]);
    task_mut(&mut committed).external_requires = vec![ExternalRequirement {
        project: "Tools".to_owned(),
        start: "6.1".to_owned(),
        end: None,
    }];

    let mut fresh = committed.clone();
    assert_eq!(
        differences(&committed, &fresh),
        Vec::<String>::new(),
        "equal external selectors should produce no drift"
    );
    task_mut(&mut fresh)
        .external_requires
        .first_mut()
        .expect("one selector")
        .end = Some("6.2".to_owned());

    let reported = differences(&committed, &fresh);

    assert_eq!(
        reported,
        vec!["~ task 1.1.1 external_requires changed".to_owned()],
        "changing a selector endpoint should produce exactly one drift line"
    );
}
