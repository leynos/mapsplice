//! `rstest` coverage for roadmap splice operations and CLI config merging.

#[path = "support/assertions.rs"]
mod assertions;
#[path = "roadmap_ops/dependency_locations.rs"]
mod dependency_locations;
#[path = "roadmap_ops/dependency_rewrite.rs"]
mod dependency_rewrite;
#[path = "roadmap_ops/design_document_requires.rs"]
mod design_document_requires;
#[path = "roadmap_ops/metrics.rs"]
mod metrics;
#[path = "roadmap_ops/nested_requires.rs"]
mod nested_requires;
#[path = "roadmap_ops/assertions.rs"]
mod ops_assertions;
#[path = "roadmap_ops/phase_zero.rs"]
mod phase_zero;
#[path = "support/ops.rs"]
mod support;

use assertions::assert_contains;
use mapsplice::{
    MapspliceError,
    RoadmapError,
    RoadmapOperation,
    apply_command,
    parse_fragment,
    parse_roadmap,
    render_roadmap,
    run_from_args,
};
use ops_assertions::{assert_anchor_not_found, assert_equal, assert_level_mismatch};
use rstest::rstest;
use support::{
    PHASE_FRAGMENT,
    REPLACEMENT_FRAGMENT,
    TARGET_THREE_PHASES,
    TARGET_TWO_PHASES,
    TARGET_TWO_TASKS,
    TASK_FRAGMENT,
    TestResult,
    Workspace,
    workspace,
};

/// One fragment-backed edit run through the CLI against a fresh workspace.
#[derive(Clone, Copy)]
struct FragmentEdit<'a> {
    /// Target roadmap fixture written to `target.md`.
    target: &'a str,
    /// Fragment fixture written to `fragment.md`.
    fragment: &'a str,
    /// Rewriting command to invoke.
    command: &'a str,
    /// Addressed anchor, when the command takes one.
    anchor: Option<&'a str>,
    /// Whether insertion uses the `--after` option.
    after: bool,
}

/// Write the fixtures and return the rendered standard output of one edit.
fn render_fragment_edit(
    workspace: TestResult<Workspace>,
    edit: FragmentEdit<'_>,
) -> TestResult<String> {
    let test_workspace = workspace?;
    test_workspace.write_target(edit.target)?;
    test_workspace.write_fragment(edit.fragment)?;
    let mut args = vec!["mapsplice", edit.command];
    if edit.after {
        args.push("--after");
    }
    args.push(test_workspace.target.as_str());
    if let Some(anchor) = edit.anchor {
        args.push(anchor);
    }
    args.push(test_workspace.fragment.as_str());
    let outcome = run_from_args(args)?;
    Ok(outcome.stdout.unwrap_or_default())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn append_emits_stdout_and_keeps_target_unchanged(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(TARGET_TWO_PHASES)
        .expect("target should be written");
    test_workspace
        .write_fragment(PHASE_FRAGMENT)
        .expect("fragment should be written");

    let outcome = run_from_args([
        "mapsplice",
        "append",
        test_workspace.target.as_str(),
        test_workspace.fragment.as_str(),
    ])
    .expect("append command should succeed");

    let expected = concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n\n",
        "## 2. Phase two\n\n",
        "### 2.1. Step two\n\n",
        "- [ ] 2.1.1. Second task. Requires 2.1.1.\n\n",
        "## 3. Inserted phase\n\n",
        "### 3.1. Added step\n\n",
        "- [ ] 3.1.1. Added task. Requires 3.1.1.\n",
    );
    assert_equal(&outcome.stdout.as_deref(), &Some(expected));
    assert_equal(
        &test_workspace.read_target()?,
        &TARGET_TWO_PHASES.to_owned(),
    );
    Ok(())
}

/// One insert operation and the rendered fragments its output must contain.
struct InsertCase {
    /// Target roadmap fixture written to `target.md`.
    target: &'static str,
    /// Fragment fixture written to `fragment.md`.
    fragment: &'static str,
    /// Anchor to insert relative to.
    anchor: &'static str,
    /// Whether insertion uses the `--after` option.
    after: bool,
    /// Substrings expected in the rendered output.
    expected: &'static [&'static str],
}

#[rstest]
#[case::before_phase(InsertCase {
    target: TARGET_TWO_PHASES,
    fragment: PHASE_FRAGMENT,
    anchor: "2",
    after: false,
    expected: &["## 3. Phase two", "Requires 3.1.1."],
})]
#[case::after_task(InsertCase {
    target: TARGET_TWO_TASKS,
    fragment: TASK_FRAGMENT,
    anchor: "1.1.1",
    after: true,
    expected: &[
        "- [ ] 1.1.2. Inserted task. Requires 1.1.2.",
        "- [ ] 1.1.3. Second task. Depends on 1.1.1 and 1.1.2.",
    ],
})]
#[serial_test::serial(observability_metrics)]
fn insert_renumbers_surviving_items_and_dependencies(
    workspace: TestResult<Workspace>,
    #[case] case: InsertCase,
) -> TestResult {
    let stdout = render_fragment_edit(
        workspace,
        FragmentEdit {
            target: case.target,
            fragment: case.fragment,
            command: "insert",
            anchor: Some(case.anchor),
            after: case.after,
        },
    )?;
    for expected in case.expected {
        assert_contains(&stdout, expected);
    }
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn unresolved_dependency_reference_is_reported(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(concat!(
            "# Example\n\n",
            "## 1. Phase one\n\n",
            "### 1.1. Step one\n\n",
            "- [ ] 1.1.1. First task. Requires 99.1.1.\n",
        ))
        .expect("target should be written");
    test_workspace
        .write_fragment(PHASE_FRAGMENT)
        .expect("fragment should be written");

    let error = run_from_args([
        "mapsplice",
        "append",
        test_workspace.target.as_str(),
        test_workspace.fragment.as_str(),
    ])
    .expect_err("unresolved valid dependency references must fail");

    let MapspliceError::Roadmap(RoadmapError::DanglingDependency { anchor, location }) = error
    else {
        return Err(format!("expected dangling dependency error, got {error:?}").into());
    };
    assert_equal(&anchor.to_string(), &"99.1.1".to_owned());
    let Some(reported) = location else {
        return Err("the dangling reference should carry its source location".into());
    };
    assert_equal(&reported.to_string(), &"line 7, column 35".to_owned());
    Ok(())
}

#[rstest]
fn apply_command_leaves_roadmap_unchanged_on_error() -> TestResult {
    let mut roadmap = parse_roadmap(concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task. Requires 99.1.1.\n",
    ))?;
    let original = roadmap.clone();
    let fragment = parse_fragment(PHASE_FRAGMENT)?;

    let result = apply_command(&mut roadmap, RoadmapOperation::Append, Some(fragment));

    if !matches!(result, Err(RoadmapError::DanglingDependency { .. })) {
        return Err(format!("expected dangling dependency error, got {result:?}").into());
    }
    assert_equal(&roadmap, &original);
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn delete_phase_rewrites_downstream_identifiers(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(TARGET_THREE_PHASES)
        .expect("target should be written");

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "2"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();
    assert_contains(&stdout, "## 2. Phase three");
    assert_contains(&stdout, "Requires 2.1.1.");
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn replace_phase_with_multiple_phases(workspace: TestResult<Workspace>) -> TestResult {
    let stdout = render_fragment_edit(
        workspace,
        FragmentEdit {
            target: TARGET_TWO_PHASES,
            fragment: REPLACEMENT_FRAGMENT,
            command: "replace",
            anchor: Some("2"),
            after: false,
        },
    )?;
    assert_contains(&stdout, "## 2. Replacement phase A");
    assert_contains(&stdout, "## 3. Replacement phase B");
    assert_contains(&stdout, "Requires 3.1.1.");
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn in_place_mode_rewrites_target_and_emits_no_stdout(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(TARGET_TWO_PHASES)
        .expect("target should be written");

    let outcome = run_from_args([
        "mapsplice",
        "--in-place",
        "delete",
        test_workspace.target.as_str(),
        "1",
    ])
    .expect("in-place delete should succeed");

    assert_equal(&outcome.stdout, &None);
    assert_contains(&test_workspace.read_target()?, "## 1. Phase two");
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn level_mismatch_is_rejected(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(TARGET_TWO_PHASES)
        .expect("target should be written");
    test_workspace
        .write_fragment(TASK_FRAGMENT)
        .expect("fragment should be written");

    let error = run_from_args([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "2",
        test_workspace.fragment.as_str(),
    ])
    .expect_err("mismatched fragment level must fail");

    assert_level_mismatch(&error);
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn missing_anchor_is_rejected(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(TARGET_TWO_PHASES)
        .expect("target should be written");

    let error = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "99"])
        .expect_err("missing anchor must fail");

    assert_anchor_not_found(&error);
    Ok(())
}

/// A committed edit rebases identities so a second edit starts from the
/// rendered numbering; both independently parsed phase-1 fragments survive.
#[test]
fn successive_appends_rebase_identities_and_keep_both_phases() {
    let mut roadmap = parse_roadmap(concat!(
        "## 1. Base\n\n",
        "### 1.1. Base step\n\n",
        "- [ ] 1.1.1. Base task.\n",
    ))
    .expect("the target should parse");
    let first = parse_fragment(concat!(
        "## 1. First added\n\n",
        "### 1.1. Added step\n\n",
        "- [ ] 1.1.1. First added task. Requires 1.1.1.\n",
    ))
    .expect("the first fragment should parse");
    apply_command(&mut roadmap, RoadmapOperation::Append, Some(first))
        .expect("the first append should succeed");
    let second = parse_fragment(concat!(
        "## 1. Second added\n\n",
        "### 1.1. Added step\n\n",
        "- [ ] 1.1.1. Second added task. Requires 1.1.1.\n",
    ))
    .expect("the second fragment should parse");
    apply_command(&mut roadmap, RoadmapOperation::Append, Some(second))
        .expect("the second append should succeed");

    let phase_numbers: Vec<u32> = roadmap
        .phases
        .iter()
        .map(|phase| phase.number.get())
        .collect();
    assert_eq!(
        phase_numbers,
        vec![1, 2, 3],
        "the committed document must hold the base and both appended phases in order"
    );
    let task_numbers: Vec<String> = roadmap
        .phases
        .iter()
        .flat_map(|phase| phase.steps.iter())
        .flat_map(|step| step.tasks().iter())
        .map(|task| task.number().to_string())
        .collect();
    assert_eq!(
        task_numbers,
        vec!["1.1.1", "2.1.1", "3.1.1"],
        "each phase must keep exactly one task at its own anchor"
    );

    let rendered = render_roadmap(&roadmap).expect("the committed roadmap should render");
    assert!(
        rendered.contains("## 2. First added"),
        "the first appended phase must survive the second edit:\n{rendered}"
    );
    assert!(
        rendered.contains("## 3. Second added"),
        "the second appended phase must be appended after the first:\n{rendered}"
    );
    assert!(
        rendered.contains("- [ ] 2.1.1. First added task. Requires 2.1.1."),
        "the first fragment's reference must follow its own committed identity:\n{rendered}"
    );
    assert!(
        rendered.contains("- [ ] 3.1.1. Second added task. Requires 3.1.1."),
        "the second fragment's reference must resolve from the rebased document:\n{rendered}"
    );
}
