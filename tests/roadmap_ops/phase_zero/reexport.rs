//! Re-export checks for phase-zero edits that shift descendants and phases.

use mapsplice::run_from_args;
use rstest::rstest;
use serde_json::Value;

use super::{
    super::{PHASE_FRAGMENT, TASK_FRAGMENT, TestResult, Workspace, workspace},
    array_field,
    field,
};

const ACYCLIC_ZERO: &str = concat!(
    "# Roadmap\n\n",
    "## 0. Foundations\n\n",
    "### 0.1. Workspace\n\n",
    "- [ ] 0.1.1. Scaffold.\n",
    "  - [ ] 0.1.1.1. Verify toolchain. Requires 1.1.1.\n",
    "- [ ] 0.1.2. Wire CI. Requires 0.1.1.\n\n",
    "## 1. Product\n\n",
    "### 1.1. Core\n\n",
    "- [ ] 1.1.1. Build. Requires 0.1.2.\n",
);

const ZERO_REPLACEMENT: &str = concat!(
    "## 0. Foundations rebuilt\n\n",
    "### 0.1. Workspace rebuilt\n\n",
    "- [ ] 0.1.1. Scaffold rebuilt.\n",
    "  - [ ] 0.1.1.1. Verify toolchain. Requires 1.1.1.\n",
    "- [ ] 0.1.2. Wire CI. Requires 0.1.1.\n",
);

#[rstest]
fn append_reexports_phase_zero_dependencies(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(ACYCLIC_ZERO).expect("valid fixture");
    ws.write_fragment(PHASE_FRAGMENT).expect("valid fixture");
    let text = run_from_args([
        "mapsplice",
        "append",
        ws.target.as_str(),
        ws.fragment.as_str(),
    ])
    .expect("append should succeed")
    .stdout
    .expect("rendered document");
    let document = export_text(&ws, &text);
    assert_eq!(
        phase_numbers(&document),
        ["0", "1", "2"],
        "append keeps the zero origin and adds phase two"
    );
    assert_requires(&document, "0.1.1.1", &["1.1.1"]);
    assert_requires(&document, "0.1.2", &["0.1.1"]);
    assert_requires(&document, "1.1.1", &["0.1.2"]);
    assert_requires(&document, "2.1.1", &["2.1.1"]);
}

#[rstest]
fn insert_after_zero_reexports_shifted_positive_phase(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(ACYCLIC_ZERO).expect("valid fixture");
    ws.write_fragment(PHASE_FRAGMENT).expect("valid fixture");
    let text = run_from_args([
        "mapsplice",
        "insert",
        "--after",
        ws.target.as_str(),
        "0",
        ws.fragment.as_str(),
    ])
    .expect("insert after phase zero should succeed")
    .stdout
    .expect("rendered document");
    let document = export_text(&ws, &text);
    assert_eq!(
        phase_numbers(&document),
        ["0", "1", "2"],
        "insert removes the gap after phase zero"
    );
    assert_requires(&document, "0.1.1.1", &["2.1.1"]);
    assert_requires(&document, "0.1.2", &["0.1.1"]);
    assert_requires(&document, "1.1.1", &["1.1.1"]);
    assert_requires(&document, "2.1.1", &["0.1.2"]);
}

#[rstest]
fn insert_task_in_phase_zero_rewrites_descendant_references(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(ACYCLIC_ZERO).expect("valid fixture");
    ws.write_fragment(TASK_FRAGMENT).expect("valid fixture");
    let text = run_from_args([
        "mapsplice",
        "insert",
        "--after",
        ws.target.as_str(),
        "0.1.1",
        ws.fragment.as_str(),
    ])
    .expect("insert after a phase-zero task should succeed")
    .stdout
    .expect("rendered document");
    let document = export_text(&ws, &text);
    assert_eq!(
        phase_numbers(&document),
        ["0", "1"],
        "inserting a task keeps both phases"
    );
    assert_requires(&document, "0.1.1.1", &["1.1.1"]);
    assert_requires(&document, "0.1.2", &["0.1.2"]);
    assert_requires(&document, "0.1.3", &["0.1.1"]);
    assert_requires(&document, "1.1.1", &["0.1.3"]);
}

#[rstest]
fn replace_phase_zero_preserves_reference_continuity(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(ACYCLIC_ZERO).expect("valid fixture");
    ws.write_fragment(ZERO_REPLACEMENT).expect("valid fixture");
    let text = run_from_args([
        "mapsplice",
        "replace",
        ws.target.as_str(),
        "0",
        ws.fragment.as_str(),
    ])
    .expect("replacing phase zero in place should succeed")
    .stdout
    .expect("rendered document");
    let document = export_text(&ws, &text);
    assert_eq!(
        phase_numbers(&document),
        ["0", "1"],
        "replacing phase zero keeps its slot"
    );
    assert_eq!(
        title_of(&document, "0"),
        "Foundations rebuilt",
        "replacement content is rendered"
    );
    assert_requires(&document, "0.1.2", &["0.1.1"]);
    assert_requires(&document, "1.1.1", &["0.1.2"]);
}

#[rstest]
fn delete_phase_zero_subtask_reexports_surviving_dependencies(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(ACYCLIC_ZERO).expect("valid fixture");
    let text = run_from_args(["mapsplice", "delete", ws.target.as_str(), "0.1.1.1"])
        .expect("deleting an unreferenced task sub-item should succeed")
        .stdout
        .expect("rendered document");
    let document = export_text(&ws, &text);
    assert_eq!(
        phase_numbers(&document),
        ["0", "1"],
        "deleting a descendant keeps the phase zero origin"
    );
    assert_eq!(
        find_by_number(&document, "0.1.1.1"),
        None,
        "the deleted sub-task must not be exported"
    );
    assert_requires(&document, "0.1.2", &["0.1.1"]);
    assert_requires(&document, "1.1.1", &["0.1.2"]);
}

#[rstest]
fn complete_phase_zero_task_preserves_bytes_and_reexports(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(ACYCLIC_ZERO).expect("valid fixture");
    let expected = ACYCLIC_ZERO.replacen("- [ ] 0.1.1. Scaffold.", "- [x] 0.1.1. Scaffold.", 1);
    let text = run_from_args(["mapsplice", "complete", ws.target.as_str(), "0.1.1"])
        .expect("completing a phase-zero task should succeed")
        .stdout
        .expect("rendered document");
    assert_eq!(
        text, expected,
        "complete must only change the addressed checkbox"
    );
    let document = export_text(&ws, &text);
    assert_eq!(
        state_of(&document, "0.1.1"),
        "done",
        "the completed task exports as done"
    );
    assert_requires(&document, "0.1.1.1", &["1.1.1"]);
    assert_requires(&document, "1.1.1", &["0.1.2"]);
}

/// Export `source` through the CLI and decode its JSON document.
fn export_text(workspace: &Workspace, source: &str) -> Value {
    workspace
        .write_target(source)
        .expect("edited roadmap should be writable");
    let exported = run_from_args(["mapsplice", "export", workspace.target.as_str()])
        .expect("edited roadmap should export")
        .stdout
        .expect("export should write JSON");
    serde_json::from_str(&exported).expect("export should be valid JSON")
}

/// Return the exported phase numbers in order.
fn phase_numbers(document: &Value) -> Vec<String> {
    array_field(document, "phases")
        .expect("export should contain phases")
        .iter()
        .map(|phase| text_of(phase, "number").to_owned())
        .collect()
}

/// Assert the exact `requires` list of the item carrying `anchor`.
fn assert_requires(document: &Value, anchor: &str, expected: &[&str]) {
    let Some(item) = find_by_number(document, anchor) else {
        panic!("missing exported item {anchor}: {document}");
    };
    let Some(requires) = field(item, "requires").as_array() else {
        panic!("item {anchor} should carry requires: {document}");
    };
    let actual: Vec<&str> = requires
        .iter()
        .map(|value| {
            let Some(entry) = value.as_str() else {
                panic!("requires entries must be strings: {value}");
            };
            entry
        })
        .collect();
    assert_eq!(
        actual, expected,
        "item {anchor} should require {expected:?}: {document}"
    );
}

/// Return the title of the item carrying `anchor`.
fn title_of<'a>(document: &'a Value, anchor: &str) -> &'a str {
    let Some(item) = find_by_number(document, anchor) else {
        panic!("missing exported item {anchor}: {document}");
    };
    text_of(item, "title")
}

/// Return the checkbox state of the item carrying `anchor`.
fn state_of<'a>(document: &'a Value, anchor: &str) -> &'a str {
    let Some(item) = find_by_number(document, anchor) else {
        panic!("missing exported item {anchor}: {document}");
    };
    text_of(item, "state")
}

/// Borrow one string field from an exported object.
fn text_of<'a>(value: &'a Value, name: &str) -> &'a str {
    let Some(text) = field(value, name).as_str() else {
        panic!("expected string field `{name}` in {value}");
    };
    text
}

/// Recursively find the exported object whose `number` equals `anchor`.
fn find_by_number<'a>(value: &'a Value, anchor: &str) -> Option<&'a Value> {
    match value {
        Value::Object(fields) => {
            if fields.get("number").and_then(Value::as_str) == Some(anchor) {
                Some(value)
            } else {
                fields
                    .values()
                    .find_map(|child| find_by_number(child, anchor))
            }
        }
        Value::Array(items) => items.iter().find_map(|child| find_by_number(child, anchor)),
        _ => None,
    }
}
