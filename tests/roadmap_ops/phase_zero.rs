//! Phase-zero parsing, diagnostics and preservation across the public commands.

use mapsplice::{parse_roadmap_text, run_from_args};
use rstest::rstest;
use serde_json::Value;

use super::{PHASE_FRAGMENT, TestResult, Workspace, workspace};

#[path = "phase_zero/diagnostics.rs"]
mod diagnostics;
#[path = "phase_zero/footnotes.rs"]
mod footnotes;
#[path = "phase_zero/properties.rs"]
mod properties;
#[path = "phase_zero/reexport.rs"]
mod reexport;

const REPRODUCTION: &str = concat!(
    "# Roadmap\n\n",
    "## 0. Scaffolding\n\n",
    "### 0.1. Workspace\n\n",
    "- [ ] 0.1.1. Create the workspace.\n",
    "- [ ] 0.1.2. Add CI. Requires 0.1.1.\n\n",
    "## 1. Product\n\n",
    "### 1.1. Core\n\n",
    "- [ ] 1.1.1. Build it. Requires 0.1.2.\n",
);

const POSITIVE_ROADMAP: &str = concat!(
    "## 1. Product\n\n",
    "### 1.1. Core\n\n",
    "- [ ] 1.1.1. Build it. Requires 1.1.1.\n",
);

const ZERO_PHASE_FRAGMENT: &str = concat!(
    "## 0. Foundations\n\n",
    "### 0.1. Workspace\n\n",
    "- [ ] 0.1.1. Create the workspace. Requires 0.1.1.\n",
);

const TARGET: &str = concat!(
    "## 0. Foundations\n\n### 0.1. Workspace\n\n",
    "- [ ] 0.1.1. Create it. Requires 1.1.1.\n",
    "- [ ] 0.1.2. Test it. Requires 0.1.1.\n- [ ] 0.1.3. Original.\n\n",
    "## 1. Product\n\n### 1.1. Build\n\n",
    "- [ ] 1.1.1. Build it. Requires 0.1.2.\n",
);

#[rstest]
fn export_reproduction_keeps_phase_zero(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(REPRODUCTION).expect("valid fixture");
    let exported = run_from_args(["mapsplice", "export", ws.target.as_str()])
        .expect("reproduction should export")
        .stdout
        .expect("export should write JSON");
    let document: Value = serde_json::from_str(&exported).expect("export should be valid JSON");
    let phases = array_field(&document, "phases").expect("export should contain phases");
    assert_eq!(
        phases.len(),
        2,
        "reproduction exports two phases: {exported}"
    );
    let zero_phase = phases.first().expect("export should contain phase zero");
    assert_eq!(
        field(zero_phase, "number"),
        "0",
        "phase zero must export as the dotted string \"0\": {exported}"
    );
    let zero_steps = array_field(zero_phase, "steps").expect("phase zero should contain steps");
    let zero_step = zero_steps
        .first()
        .expect("phase zero should contain step 0.1");
    assert_eq!(
        field(zero_step, "number"),
        "0.1",
        "step one of phase zero must export as \"0.1\": {exported}"
    );
    let tasks = array_field(zero_step, "tasks").expect("step 0.1 should contain tasks");
    let zero_task = tasks.get(1).expect("step 0.1 should contain task 0.1.2");
    assert_eq!(field(zero_task, "number"), "0.1.2", "task anchor is 0.1.2");
    assert_eq!(
        field(zero_task, "requires"),
        &serde_json::json!(["0.1.1"]),
        "phase-zero dependencies must export without qualification"
    );
    let positive_phase = phases.get(1).expect("export should contain phase one");
    assert_eq!(
        field(positive_phase, "number"),
        "1",
        "positive phase stays phase one"
    );
    let positive_tasks = array_field(
        array_field(positive_phase, "steps")
            .and_then(|steps| steps.first())
            .expect("phase one should contain step 1.1"),
        "tasks",
    )
    .expect("step 1.1 should contain tasks");
    assert_eq!(
        field(
            positive_tasks
                .first()
                .expect("step 1.1 should contain task 1.1.1"),
            "requires"
        ),
        &serde_json::json!(["0.1.2"]),
        "positive phases may require phase-zero tasks"
    );
}

#[rstest]
#[case("append", "", "## 2.")]
#[case("insert", "0.1.2", "0.1.3. Extra")]
#[case("replace", "0.1.3", "0.1.3. Extra")]
#[case("delete", "0.1.2", "## 1. Product")]
#[case("complete", "0.1.1", "[x] 0.1.1.")]
fn commands_keep_zero(
    workspace: TestResult<Workspace>,
    #[case] command: &str,
    #[case] target: &str,
    #[case] expected: &str,
) {
    let ws = workspace.expect("temporary workspace");
    let source = if command == "delete" {
        TARGET.replace("Requires 0.1.2.", "Requires 0.1.1.")
    } else {
        TARGET.to_owned()
    };
    ws.write_target(&source).expect("valid fixture");
    let fragment = if command == "append" {
        PHASE_FRAGMENT
    } else {
        "- [ ] 1.1.1. Extra.\n"
    };
    ws.write_fragment(fragment).expect("valid fixture");
    let mut args = vec!["mapsplice", command];
    if command == "insert" {
        args.push("--after");
    }
    args.push(ws.target.as_str());
    if !target.is_empty() {
        args.push(target);
    }
    if matches!(command, "append" | "insert" | "replace") {
        args.push(ws.fragment.as_str());
    }
    let text = run_from_args(args)
        .expect("valid edit")
        .stdout
        .expect("rendered document");
    parse_roadmap_text(&text).expect("valid fixture");
    for needle in [
        "## 0. Foundations",
        "### 0.1. Workspace",
        "Requires 0.1.1.",
        expected,
    ] {
        assert!(text.contains(needle), "missing {needle} in {text}");
    }
    if command == "delete" {
        assert!(
            !text.contains("0.1.2. Test it."),
            "the addressed task must be removed: {text}"
        );
        assert!(
            text.contains("- [ ] 0.1.2. Original."),
            "the successor task must move to 0.1.2: {text}"
        );
    }
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn zero_boundary_edits(workspace: TestResult<Workspace>, #[values(false, true)] in_place: bool) {
    let ws = workspace.expect("temporary workspace");
    let source = TARGET.replace(" Requires 0.1.2.", "");
    ws.write_target(&source).expect("valid fixture");
    ws.write_fragment(PHASE_FRAGMENT).expect("valid fixture");
    let target = ws.target.as_str();
    let mut insert_args = vec!["mapsplice"];
    if in_place {
        insert_args.push("--in-place");
    }
    insert_args.extend(["insert", target, "0", ws.fragment.as_str()]);
    let err = run_from_args(insert_args).expect_err("no predecessor for phase zero");
    assert!(
        err.to_string().contains("before phase 0"),
        "rejection should explain that nothing can precede phase zero: {err}"
    );
    assert_eq!(
        ws.read_target().expect("target should stay readable"),
        source,
        "a rejected insert must leave the target unchanged"
    );
    let mut delete_args = vec!["mapsplice"];
    if in_place {
        delete_args.push("--in-place");
    }
    delete_args.extend(["delete", target, "0"]);
    let outcome = run_from_args(delete_args).expect("delete phase zero");
    let text = if in_place {
        ws.read_target()
            .expect("rewritten target should be readable")
    } else {
        outcome.stdout.expect("rendered phases")
    };
    assert!(
        text.contains("## 1. Product"),
        "phase one must stay numbered one after deleting zero: {text}"
    );
    assert!(
        !text.contains("## 0."),
        "the deleted zero phase must not survive: {text}"
    );
}

#[rstest]
fn insert_before_first_positive_establishes_zero_origin(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(POSITIVE_ROADMAP).expect("valid fixture");
    ws.write_fragment(ZERO_PHASE_FRAGMENT)
        .expect("valid fixture");
    let text = run_edit(&ws, "insert", Some(("1", false)))
        .expect("phase zero may be established before the first positive phase")
        .stdout
        .expect("rendered document");
    for needle in [
        "## 0. Foundations",
        "### 0.1. Workspace",
        "- [ ] 0.1.1. Create the workspace. Requires 0.1.1.",
        "## 1. Product",
        "- [ ] 1.1.1. Build it. Requires 1.1.1.",
    ] {
        assert!(
            text.contains(needle),
            "missing {needle} in established zero-origin roadmap: {text}"
        );
    }
    assert!(
        !text.contains("## 1. Foundations"),
        "the inserted phase zero must not be renumbered to phase one: {text}"
    );
}

#[rstest]
#[case::append_zero_phase_to_positive(
    "append",
    None,
    (
        POSITIVE_ROADMAP,
        ZERO_PHASE_FRAGMENT,
        "phase 0 must be the first phase",
    )
)]
#[case::append_duplicate_zero_phase(
    "append",
    None,
    (TARGET, ZERO_PHASE_FRAGMENT, "phase 0 may appear only once")
)]
#[case::insert_zero_phase_after_positive(
    "insert",
    Some(("1", true)),
    (
        POSITIVE_ROADMAP,
        ZERO_PHASE_FRAGMENT,
        "phase 0 must be the first phase",
    )
)]
#[case::insert_duplicate_zero_phase(
    "insert",
    Some(("0", true)),
    (TARGET, ZERO_PHASE_FRAGMENT, "phase 0 may appear only once")
)]
#[case::replace_zero_phase_with_positive_fragment(
    "replace",
    Some(("0", false)),
    (
        TARGET,
        PHASE_FRAGMENT,
        "replacing phase 0 requires a fragment beginning with phase 0",
    )
)]
#[case::replace_positive_phase_with_zero_phase(
    "replace",
    Some(("1", false)),
    (
        POSITIVE_ROADMAP,
        ZERO_PHASE_FRAGMENT,
        "replacing phase 1 cannot introduce phase 0",
    )
)]
#[serial_test::serial(observability_metrics)]
fn rejects_invalid_phase_zero_edits(
    workspace: TestResult<Workspace>,
    #[case] command: &str,
    #[case] anchor: Option<(&str, bool)>,
    #[case] fixture: (&str, &str, &str),
) {
    let (target_source, fragment_source, expected) = fixture;
    let ws = workspace.expect("temporary workspace");
    ws.write_target(target_source).expect("valid fixture");
    ws.write_fragment(fragment_source).expect("valid fixture");
    for in_place in [false, true] {
        let error = run_edit_in_mode(&ws, command, anchor, in_place)
            .expect_err("invalid phase-zero edit must be rejected");
        assert!(
            error.to_string().contains(expected),
            "expected {expected:?} in {error} (in_place={in_place})"
        );
        assert_eq!(
            ws.read_target().expect("target should stay readable"),
            target_source,
            "a rejected edit must leave the target unchanged (in_place={in_place})"
        );
    }
}

/// Run one edit command against a workspace fixture in the selected mode.
fn run_edit_in_mode(
    workspace: &Workspace,
    command: &str,
    anchor: Option<(&str, bool)>,
    in_place: bool,
) -> mapsplice::Result<mapsplice::RunOutcome> {
    let mut args = vec!["mapsplice"];
    if in_place {
        args.push("--in-place");
    }
    args.push(command);
    if let Some((_, true)) = anchor {
        args.push("--after");
    }
    args.push(workspace.target.as_str());
    if let Some((value, _)) = anchor {
        args.push(value);
    }
    args.push(workspace.fragment.as_str());
    run_from_args(args)
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn deleting_phase_zero_rejects_surviving_zero_reference(
    workspace: TestResult<Workspace>,
    #[values(false, true)] in_place: bool,
) {
    let ws = workspace.expect("temporary workspace");
    let source = concat!(
        "## 0. Foundations\n\n### 0.1. Workspace\n\n",
        "- [ ] 0.1.1. Create it.\n\n",
        "## 1. Product\n\n### 1.1. Core\n\n",
        "- [ ] 1.1.1. Build it. Requires 0.1.1.\n",
    );
    ws.write_target(source).expect("valid fixture");
    let mut args = vec!["mapsplice"];
    if in_place {
        args.push("--in-place");
    }
    args.extend(["delete", ws.target.as_str(), "0"]);
    let error =
        run_from_args(args).expect_err("a surviving reference to a deleted zero phase must fail");
    assert!(
        error.to_string().contains("dependency anchor `0.1.1`"),
        "the dangling reference must name the deleted phase-zero anchor: {error}"
    );
    assert_eq!(
        ws.read_target().expect("target should stay readable"),
        source,
        "a rejected delete must leave the target unchanged"
    );
}

/// Run one preview-mode edit command against a workspace fixture.
fn run_edit(
    workspace: &Workspace,
    command: &str,
    anchor: Option<(&str, bool)>,
) -> mapsplice::Result<mapsplice::RunOutcome> {
    run_edit_in_mode(workspace, command, anchor, false)
}

/// Borrow one named JSON field from an object value.
fn field<'a>(value: &'a Value, name: &str) -> &'a Value {
    let Some(field) = value.get(name) else {
        panic!("missing JSON field `{name}` in {value}");
    };
    field
}

/// Borrow one named array field from an object value.
fn array_field<'a>(value: &'a Value, name: &str) -> Option<&'a Vec<Value>> {
    field(value, name).as_array()
}
