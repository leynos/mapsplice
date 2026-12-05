//! Boolean-flag spelling contract tests.
//!
//! Both configurable booleans are handwritten `SetTrue` flags. Clap accepts
//! no attached value for such a flag, so `--flag=false` is rejected and the
//! documented "no flag forces false" rule stays true.

use rstest::rstest;

use super::{TestResult, Workspace, assert_contains, assert_equal, run_insert, workspace};
use crate::support::TARGET_TWO_PHASES;

#[rstest]
fn in_place_rejects_attached_boolean_value(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TARGET_TWO_PHASES)?;
    let invocation = test_workspace.invocation()?;

    let outcome = invocation.run(&[
        "--in-place=false",
        "delete",
        test_workspace.target.as_str(),
        "1",
    ])?;

    assert_equal(&outcome.success, &false);
    assert_contains(&outcome.stderr, "--in-place");
    assert_contains(&outcome.stderr, "false");
    assert_equal(&outcome.stdout, &String::new());
    Ok(())
}

#[rstest]
fn insert_rejects_attached_boolean_value(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    let invocation = test_workspace.invocation()?;

    let outcome = run_insert(&test_workspace, &invocation, &["--after=false"])?;

    assert_equal(&outcome.success, &false);
    assert_contains(&outcome.stderr, "--after");
    assert_contains(&outcome.stderr, "false");
    assert_equal(&outcome.stdout, &String::new());
    Ok(())
}
