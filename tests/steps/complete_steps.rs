//! Step definitions for completing roadmap items in place.
//!
//! These steps live apart from the general CLI steps so both modules stay
//! within the project's file-size budget.

use rstest_bdd_macros::{given, then, when};

use super::cli_steps::{CliFixture, state_mut};
use crate::support::{TARGET_COMPLETED_TASK, TARGET_WITH_DETAILS, TestResult};

#[given("the target roadmap with a completed task")]
fn target_completed_task(cli_state: &mut CliFixture) -> TestResult {
    state_mut(cli_state)?.write_target(TARGET_COMPLETED_TASK)
}

#[given("the target roadmap with unnumbered checkbox details")]
fn target_with_unnumbered_details(cli_state: &mut CliFixture) -> TestResult {
    state_mut(cli_state)?.write_target(TARGET_WITH_DETAILS)
}

/// Run `complete --in-place --suffix "— done"` on `anchor`, optionally
/// addressing a detail of that task.
fn complete_in_place_with_done(
    cli_state: &mut CliFixture,
    anchor: &str,
    detail: Option<&str>,
) -> TestResult {
    let state = state_mut(cli_state)?;
    let target = state.target_path().clone();
    let mut arguments = vec!["--in-place", "complete", "--suffix", "— done"];
    if let Some(ordinal) = detail {
        arguments.extend(["--detail", ordinal]);
    }
    arguments.extend([target.as_str(), anchor]);
    state.run(arguments)
}

#[when("I complete detail 1 of task 1.1.1 in place with the done marker")]
fn complete_first_detail_in_place(cli_state: &mut CliFixture) -> TestResult {
    complete_in_place_with_done(cli_state, "1.1.1", Some("1"))
}

#[when("I try to complete detail 3 of task 1.1.1")]
fn complete_out_of_range_detail(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    let target = state.target_path().clone();
    state.run(["complete", "--detail", "3", target.as_str(), "1.1.1"])
}

#[then("the target file ticks detail 1 and leaves detail 2 open")]
fn target_ticks_first_detail(cli_state: &mut CliFixture) -> TestResult {
    let rewritten = state_mut(cli_state)?.read_target()?;
    assert!(
        rewritten.contains("  - [x] First obligation — done.\n"),
        "expected the first detail ticked with the marker, got: {rewritten}"
    );
    assert!(
        rewritten.contains("  - [ ] Second obligation.\n"),
        "expected the second detail to stay open, got: {rewritten}"
    );
    Ok(())
}

#[then("stderr mentions that task 1.1.1 has two unnumbered details")]
fn stderr_mentions_detail_count(cli_state: &mut CliFixture) -> TestResult {
    let stderr = &state_mut(cli_state)?.stderr;
    assert!(
        stderr.contains("unnumbered checkbox detail count 2"),
        "expected the detail-count diagnostic, got: {stderr}"
    );
    Ok(())
}

#[when("I complete task 1.1.1")]
fn complete_task_preview(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    let target = state.target_path().clone();
    state.run(["complete", target.as_str(), "1.1.1"])
}

#[when("I complete task 1.1.1 in place with the done marker")]
fn complete_task_in_place_with_suffix(cli_state: &mut CliFixture) -> TestResult {
    complete_in_place_with_done(cli_state, "1.1.1", None)
}

#[when("I try to complete step 1.1")]
fn complete_step_anchor(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    let target = state.target_path().clone();
    state.run(["complete", target.as_str(), "1.1"])
}

#[then("stdout ticks task 1.1.1 and leaves the other task open")]
fn stdout_ticks_first_task(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    assert!(
        state.stdout.contains("- [x] 1.1.1. First task."),
        "expected the completed task in stdout, got: {}",
        state.stdout
    );
    assert!(
        state.stdout.contains("- [ ] 1.1.2. Second task."),
        "expected the untouched task to stay open, got: {}",
        state.stdout
    );
    Ok(())
}

#[then("stdout prints the completed task 1.1.1 and leaves the other task open")]
fn stdout_prints_the_completed_task(cli_state: &mut CliFixture) -> TestResult {
    let state = state_mut(cli_state)?;
    assert_eq!(
        state.stdout, TARGET_COMPLETED_TASK,
        "previewing a completed item should print the unchanged roadmap"
    );
    Ok(())
}

#[then("the target file ticks task 1.1.1 and marks it done before the full stop")]
fn target_marks_task_done(cli_state: &mut CliFixture) -> TestResult {
    let rewritten = state_mut(cli_state)?.read_target()?;
    assert!(
        rewritten.contains("- [x] 1.1.1. First task — done.\n"),
        "expected the done marker before the full stop, got: {rewritten}"
    );
    Ok(())
}

#[then("stderr mentions that anchor 1.1 has no checkbox")]
fn stderr_mentions_no_checkbox(cli_state: &mut CliFixture) -> TestResult {
    let stderr = &state_mut(cli_state)?.stderr;
    assert!(
        stderr.contains("cannot complete step anchor `1.1`"),
        "expected the step-anchor diagnostic, got: {stderr}"
    );
    assert!(
        stderr.contains("only tasks and addendum sub-tasks have checkboxes"),
        "expected the missing-checkbox explanation, got: {stderr}"
    );
    Ok(())
}
