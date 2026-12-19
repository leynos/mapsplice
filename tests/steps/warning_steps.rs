//! Step definitions for edit-time warning diagnostics.
//!
//! The warning steps compare whole standard-error lines after replacing the
//! workspace root with `<workspace>`, so the D6 format stays pinned without
//! depending on the temporary directory name.

use rstest_bdd_macros::{given, then, when};

use super::cli_steps::{CliFixture, CliState, state_mut};
use crate::support::{
    TARGET_ANCHORLESS_AND_DANGLING,
    TARGET_ANCHORLESS_CLAUSE,
    TASK_FRAGMENT_ANCHORLESS,
    TestResult,
};

/// Message carried by every anchorless-clause warning.
const ANCHORLESS_MESSAGE: &str = "`Requires` clause has no recognizable dependency anchors";

#[given("the target roadmap with an anchor-free Requires clause in task 1.1.2")]
fn target_anchorless_clause(cli_state: &mut CliFixture) -> TestResult {
    state_mut(cli_state)?.write_target(TARGET_ANCHORLESS_CLAUSE)
}

#[given("the target roadmap with an anchor-free clause and a dangling dependency reference")]
fn target_anchorless_and_dangling(cli_state: &mut CliFixture) -> TestResult {
    state_mut(cli_state)?.write_target(TARGET_ANCHORLESS_AND_DANGLING)
}

#[given("the task fragment roadmap with an anchor-free Requires clause")]
fn task_fragment_anchorless(cli_state: &mut CliFixture) -> TestResult {
    state_mut(cli_state)?.write_fragment(TASK_FRAGMENT_ANCHORLESS)
}

#[when("I delete task 1.1.1 in place")]
fn delete_task_in_place(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    let target = state.target_path().clone();
    state.run(["--in-place", "delete", target.as_str(), "1.1.1"])
}

#[then(
    "stderr warns that task 1.1.1 (was 1.1.2) has an anchorless Requires clause at line 10, \
     column 5"
)]
fn stderr_warns_renumbered_task(cli_state: &mut CliFixture) -> TestResult {
    assert_single_warning(
        cli_state,
        &format!(
            "<workspace>/target.md:10:5: warning: task 1.1.1 (was 1.1.2): {ANCHORLESS_MESSAGE}"
        ),
    )
}

#[then("stderr warns that task 1.1.2 has an anchorless Requires clause at line 10, column 5")]
fn stderr_warns_unchanged_task(cli_state: &mut CliFixture) -> TestResult {
    assert_single_warning(
        cli_state,
        &format!("<workspace>/target.md:10:5: warning: task 1.1.2: {ANCHORLESS_MESSAGE}"),
    )
}

#[then("stderr warns about the fragment file for task 1.1.2 (was 1.1.1)")]
fn stderr_warns_fragment_task(cli_state: &mut CliFixture) -> TestResult {
    assert_single_warning(
        cli_state,
        &format!(
            "<workspace>/fragment.md:1:29: warning: task 1.1.2 (was 1.1.1): {ANCHORLESS_MESSAGE}"
        ),
    )
}

#[then("the target file keeps the anchor-free clause under task 1.1.1")]
fn target_keeps_anchorless_clause(cli_state: &mut CliFixture) -> TestResult {
    let rewritten = state_mut(cli_state)?.read_target()?;
    assert!(
        rewritten.contains("- [ ] 1.1.1. Second task.\n\n  - Requires none.\n"),
        "target should keep the anchor-free clause under task 1.1.1, got: {rewritten:?}"
    );
    Ok(())
}

#[then("stdout contains the anchor-free clause unchanged")]
fn stdout_contains_anchorless_clause(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    assert!(
        state.stdout.contains("\n  - Requires none.\n"),
        "stdout should keep the anchor-free clause unchanged, got: {:?}",
        state.stdout
    );
    Ok(())
}

#[then("stderr is empty")]
fn stderr_is_empty(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    assert!(
        state.stderr.is_empty(),
        "expected empty stderr, got: {:?}",
        state.stderr
    );
    Ok(())
}

#[then("stderr contains no warning lines")]
fn stderr_contains_no_warning_lines(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    assert!(
        !state
            .stderr
            .lines()
            .any(|line| line.contains(": warning: ")),
        "stderr must not contain warning lines, got: {:?}",
        state.stderr
    );
    Ok(())
}

/// Normalize standard error by replacing the workspace root with `<workspace>`.
fn normalized_stderr(state: &CliState) -> TestResult<String> {
    let root = state
        .target_path()
        .parent()
        .ok_or("workspace target path should have a parent directory")?;
    Ok(state.stderr.replace(root.as_str(), "<workspace>"))
}

/// Assert exactly one standard-error line and compare it to `expected`.
fn assert_single_warning(cli_state: &mut CliFixture, expected: &str) -> TestResult {
    let state = state_mut(cli_state)?;
    let normalized = normalized_stderr(state)?;
    let lines: Vec<&str> = normalized.lines().collect();
    if lines.len() != 1 {
        return Err(
            format!("expected exactly one warning line, got stderr: {normalized:?}").into(),
        );
    }
    if lines.first().copied() != Some(expected) {
        return Err(
            format!("warning line should match the D6 format: expected {expected:?}").into(),
        );
    }
    Ok(())
}
