//! Regression tests for append preserving unchanged roadmap source.

#[path = "support/assertions.rs"]
mod assertions;
#[path = "support/roadmap_workspace.rs"]
mod workspace_support;

use assertions::assert_contains;
use mapsplice::run_from_args;
use rstest::rstest;
use workspace_support::{TestResult, Workspace, workspace};

const PHASE_FRAGMENT: &str = concat!(
    "## 9. Inserted phase\n\n",
    "### 9.1. Added step\n\n",
    "- [ ] 9.1.1. Added task. Requires 9.1.1.\n",
);

const TWO_SPACE_TARGET: &str =
    include_str!("fixtures/roadmap_append_preservation/two_space_target.txt");

const UNTOUCHED_TWO_SPACE_TASK: &str = concat!(
    "- [x] 1.1.1. Untouched task wraps across this source-authored line\n",
    "  without changing its continuation indentation.",
);

const TWO_SPACE_FRAGMENT: &str =
    include_str!("fixtures/roadmap_append_preservation/two_space_fragment.txt");

const INDENTED_TASK_TARGET: &str =
    include_str!("fixtures/roadmap_append_preservation/indented_task_target.txt");

const INDENTED_TASK_DELETE_OUTPUT: &str =
    include_str!("fixtures/roadmap_append_preservation/indented_task_delete_output.txt");

const CR_ONLY_TASK_TARGET: &str =
    include_str!("fixtures/roadmap_append_preservation/cr_only_task_target.txt");

const CR_ONLY_TASK_DELETE_OUTPUT: &str =
    include_str!("fixtures/roadmap_append_preservation/cr_only_task_delete_output.txt");

#[rstest]
fn append_preserves_existing_loose_task_spacing(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    let preserved_phase = concat!(
        "## 1. Existing phase\n\n",
        "### 1.1. Existing step\n\n",
        "- [ ] 1.1.1. First existing task.\n",
        "\n",
        "  - Supporting note stays attached.\n",
        "\n",
        "- [ ] 1.1.2. Second existing task.\n",
    );
    test_workspace
        .write_target(&format!("# Example\n\n{preserved_phase}"))
        .expect("target should be written");
    test_workspace
        .write_fragment(PHASE_FRAGMENT)
        .expect("fragment should be written");

    run_from_args([
        "mapsplice",
        "--in-place",
        "append",
        test_workspace.target.as_str(),
        test_workspace.fragment.as_str(),
    ])
    .expect("in-place append command should succeed");

    assert_contains(
        &test_workspace.dir.read_to_string("target.md")?,
        preserved_phase,
    );
    Ok(())
}

/// Phase and step content tables keep their exact source under an edit that
/// does not touch them (#299). The export accepts these tables, so a rewrite
/// that reformatted them would silently change a committed export.
const TABLE_GAP_TARGET: &str = concat!(
    "## 1. Existing phase\n\n",
    "| Item | Note |\n",
    "| ---- | ---- |\n",
    "| A    | B    |\n\n",
    "### 1.1. Existing step\n\n",
    "- [ ] 1.1.1. First existing task.\n\n",
    "| Deferred scope | Reopening evidence |\n",
    "| -------------- | ------------------ |\n",
    "| Zoom           | Real fixtures      |\n",
);

#[rstest]
fn insert_preserves_phase_and_step_tables_outside_tasks(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TABLE_GAP_TARGET)?;
    test_workspace.write_fragment("- [ ] 1.1.2. Inserted task.\n")?;

    let output = run_from_args([
        "mapsplice",
        "insert",
        "--after",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "| Item | Note |\n| ---- | ---- |\n| A    | B    |");
    assert_contains(
        &output,
        concat!(
            "| Deferred scope | Reopening evidence |\n",
            "| -------------- | ------------------ |\n",
            "| Zoom           | Real fixtures      |",
        ),
    );
    // The insertion must actually happen, so a regression that returned the
    // original source whenever a trailing table exists cannot pass vacuously.
    assert_contains(&output, "- [ ] 1.1.2. Inserted task.");
    Ok(())
}

/// A dependency rewrite inside a task must not reach into phase content, so a
/// table sharing the phase keeps its exact source while the task's reference
/// is renumbered.
const TABLE_WITH_REWRITTEN_DEPENDENCY: &str = concat!(
    "## 1. Existing phase\n\n",
    "| Item | Note |\n",
    "| ---- | ---- |\n",
    "| A    | B    |\n\n",
    "### 1.1. Existing step\n\n",
    "- [ ] 1.1.1. First existing task.\n",
    "- [ ] 1.1.2. Consumer. Requires 1.1.3.\n",
    "- [ ] 1.1.3. Depended-on task.\n",
);

#[rstest]
fn insert_rewrites_a_dependency_without_touching_a_phase_table(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TABLE_WITH_REWRITTEN_DEPENDENCY)?;
    test_workspace.write_fragment("- [ ] 1.1.2. Inserted task.\n")?;

    let output = run_from_args([
        "mapsplice",
        "insert",
        "--after",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "Requires 1.1.4.");
    assert_contains(&output, "| Item | Note |\n| ---- | ---- |\n| A    | B    |");
    Ok(())
}

#[rstest]
fn insert_preserves_untouched_two_space_task_source(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TWO_SPACE_TARGET)?;
    test_workspace.write_fragment(TWO_SPACE_FRAGMENT)?;

    let output = run_from_args([
        "mapsplice",
        "insert",
        "--after",
        test_workspace.target.as_str(),
        "1.1.2",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, UNTOUCHED_TWO_SPACE_TASK);
    Ok(())
}

#[rstest]
fn delete_preserves_surviving_two_space_task_source(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TWO_SPACE_TARGET)?;

    let output = run_from_args([
        "mapsplice",
        "delete",
        test_workspace.target.as_str(),
        "1.1.2",
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, UNTOUCHED_TWO_SPACE_TASK);
    Ok(())
}

#[rstest]
fn delete_does_not_leave_next_task_indentation_behind(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(INDENTED_TASK_TARGET)?;

    let output = run_from_args([
        "mapsplice",
        "delete",
        test_workspace.target.as_str(),
        "1.1.2",
    ])?
    .stdout
    .unwrap_or_default();

    if output != INDENTED_TASK_DELETE_OUTPUT {
        return Err(format!(
            concat!(
                "deleting an indented task left unexpected source:\n",
                "expected:\n{}\n",
                "actual:\n{}"
            ),
            INDENTED_TASK_DELETE_OUTPUT, output
        )
        .into());
    }
    Ok(())
}

#[rstest]
fn delete_cr_only_task_does_not_preserve_the_document_prefix(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(CR_ONLY_TASK_TARGET)?;

    let output = run_from_args([
        "mapsplice",
        "delete",
        test_workspace.target.as_str(),
        "1.1.2",
    ])?
    .stdout
    .unwrap_or_default();

    if output != CR_ONLY_TASK_DELETE_OUTPUT {
        return Err(format!(
            concat!(
                "deleting from a CR-only roadmap preserved unexpected source:\n",
                "expected:\n{}\n",
                "actual:\n{}"
            ),
            CR_ONLY_TASK_DELETE_OUTPUT, output
        )
        .into());
    }
    Ok(())
}

#[rstest]
fn replace_preserves_untouched_two_space_task_source(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TWO_SPACE_TARGET)?;
    test_workspace.write_fragment(TWO_SPACE_FRAGMENT)?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1.1.2",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, UNTOUCHED_TWO_SPACE_TASK);
    Ok(())
}
