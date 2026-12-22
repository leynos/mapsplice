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

/// One command over the acyclic zero-origin roadmap and its re-export shape.
struct ReexportCase {
    /// Edit command to run.
    command: &'static str,
    /// Addressed anchor and whether to insert after it.
    anchor: Option<(&'static str, bool)>,
    /// Fragment supplied to the command.
    fragment: &'static str,
    /// Expected phase numbers after the edit.
    phases: &'static [&'static str],
    /// Expected `requires` list for each surviving anchor.
    requires: &'static [(&'static str, &'static [&'static str])],
    /// Expected titles for anchors whose title changes.
    titles: &'static [(&'static str, &'static str)],
}

#[rstest]
#[case::append(ReexportCase {
    command: "append",
    anchor: None,
    fragment: PHASE_FRAGMENT,
    phases: &["0", "1", "2"],
    requires: &[
        ("0.1.1.1", &["1.1.1"]),
        ("0.1.2", &["0.1.1"]),
        ("1.1.1", &["0.1.2"]),
        ("2.1.1", &["2.1.1"]),
    ],
    titles: &[],
})]
#[case::insert_after_zero(ReexportCase {
    command: "insert",
    anchor: Some(("0", true)),
    fragment: PHASE_FRAGMENT,
    phases: &["0", "1", "2"],
    requires: &[
        ("0.1.1.1", &["2.1.1"]),
        ("0.1.2", &["0.1.1"]),
        ("1.1.1", &["1.1.1"]),
        ("2.1.1", &["0.1.2"]),
    ],
    titles: &[],
})]
#[case::insert_task(ReexportCase {
    command: "insert",
    anchor: Some(("0.1.1", true)),
    fragment: TASK_FRAGMENT,
    phases: &["0", "1"],
    requires: &[
        ("0.1.1.1", &["1.1.1"]),
        ("0.1.2", &["0.1.2"]),
        ("0.1.3", &["0.1.1"]),
        ("1.1.1", &["0.1.3"]),
    ],
    titles: &[],
})]
#[case::replace_phase_zero(ReexportCase {
    command: "replace",
    anchor: Some(("0", false)),
    fragment: ZERO_REPLACEMENT,
    phases: &["0", "1"],
    requires: &[("0.1.2", &["0.1.1"]), ("1.1.1", &["0.1.2"])],
    titles: &[("0", "Foundations rebuilt")],
})]
fn commands_reexport_phase_zero_dependencies(
    workspace: TestResult<Workspace>,
    #[case] case: ReexportCase,
) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(ACYCLIC_ZERO).expect("valid fixture");
    ws.write_fragment(case.fragment).expect("valid fixture");
    let mut args = vec!["mapsplice", case.command];
    if let Some((_, true)) = case.anchor {
        args.push("--after");
    }
    args.push(ws.target.as_str());
    if let Some((anchor, _)) = case.anchor {
        args.push(anchor);
    }
    args.push(ws.fragment.as_str());
    let text = run_from_args(args)
        .expect("valid edit")
        .stdout
        .expect("rendered document");
    let document = export_text(&ws, &text);
    assert_eq!(
        phase_numbers(&document),
        case.phases,
        "unexpected phase numbers after {}: {document}",
        case.command
    );
    for &(anchor, expected) in case.requires {
        assert_requires(&document, anchor, expected);
    }
    for &(anchor, expected) in case.titles {
        assert_eq!(
            title_of(&document, anchor),
            expected,
            "unexpected title for {anchor} after {}",
            case.command
        );
    }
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

/// One phase-zero completion target and the exact source line it toggles.
struct CompletionCase {
    /// Anchor passed to `complete`.
    anchor: &'static str,
    /// Unchecked source line in the acyclic fixture.
    unchecked: &'static str,
    /// Expected checked replacement of that line.
    checked: &'static str,
}

#[rstest]
#[case::task(CompletionCase {
    anchor: "0.1.1",
    unchecked: "- [ ] 0.1.1. Scaffold.",
    checked: "- [x] 0.1.1. Scaffold.",
})]
#[case::subtask(CompletionCase {
    anchor: "0.1.1.1",
    unchecked: "  - [ ] 0.1.1.1. Verify toolchain.",
    checked: "  - [x] 0.1.1.1. Verify toolchain.",
})]
fn complete_phase_zero_item_preserves_bytes_and_reexports(
    workspace: TestResult<Workspace>,
    #[case] case: CompletionCase,
) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(ACYCLIC_ZERO).expect("valid fixture");
    let expected = ACYCLIC_ZERO.replacen(case.unchecked, case.checked, 1);
    let text = run_from_args(["mapsplice", "complete", ws.target.as_str(), case.anchor])
        .expect("completing a phase-zero item should succeed")
        .stdout
        .expect("rendered document");
    assert_eq!(
        text, expected,
        "complete must only change the addressed checkbox for {}",
        case.anchor
    );
    let document = export_text(&ws, &text);
    assert_eq!(
        state_of(&document, case.anchor),
        "done",
        "the completed item {} exports as done",
        case.anchor
    );
    assert_requires(&document, "0.1.1.1", &["1.1.1"]);
    assert_requires(&document, "0.1.2", &["0.1.1"]);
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
fn phase_numbers(document: &Value) -> Vec<&str> {
    array_field(document, "phases")
        .expect("export should contain phases")
        .iter()
        .map(|phase| text_of(phase, "number"))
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
