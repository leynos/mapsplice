//! Dependency-rewrite regressions driven through the command-line boundary.
//!
//! These cases exercise which text the rewriter treats as a `Requires`
//! reference and which incidental numbers it must leave alone.

use mapsplice::run_from_args;
use rstest::rstest;

use super::{
    assertions::assert_contains,
    support::{TestResult, Workspace, workspace},
};

#[rstest]
#[serial_test::serial(observability_metrics)]
fn dependency_rewrite_skips_dotted_versions_but_rewrites_later_anchors(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(concat!(
            "# Example\n\n",
            "## 1. Phase one\n\n",
            "### 1.1. Step one\n\n",
            "- [ ] 1.1.1. First task.\n\n",
            "## 2. Phase two\n\n",
            "### 2.1. Step two\n\n",
            "- [ ] 2.1.1. Second task. Requires 1.0.0, 2.1.1, and 2.1.1.\n",
        ))
        .expect("target should be written");

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(&stdout, "Requires 1.0.0, 1.1.1, and 1.1.1.");
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn hard_wrapped_requires_clause_rewrites_its_anchor(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(concat!(
            "# Example\n\n",
            "## 1. Phase one\n\n",
            "### 1.1. Step one\n\n",
            "- [ ] 1.1.1. First task.\n\n",
            "## 2. Phase two\n\n",
            "### 2.1. Step two\n\n",
            "- [ ] 2.1.1. Second task. Requires:\\\n",
            "  2.1.1.\n",
        ))
        .expect("target should be written");

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(&stdout, "Requires:\\\n  1.1.1.");
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn dependency_reference_delete_preserves_incidental_numbers_and_rewrites_requires(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(concat!(
            "# Example\n\n",
            "## 1. Phase one\n\n",
            "### 1.1. Step one\n\n",
            "- [ ] 1.1.1. First task.\n\n",
            "## 2. Phase two\n\n",
            "### 2.1. Step two\n\n",
            "- [ ] 2.1.1. Second task. See §2.1. Released 1.4.0. Count 27. ",
            "Requires 2.1.1, 2.1.1.\n",
        ))
        .expect("target should be written");

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(
        &stdout,
        "- [ ] 1.1.1. Second task. See §2.1. Released 1.4.0. Count 27. Requires 1.1.1, 1.1.1.",
    );
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn dependency_rewrite_ignores_blocks_clauses(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace
        .write_target(concat!(
            "# Example\n\n",
            "## 1. Phase one\n\n",
            "### 1.1. Step one\n\n",
            "- [ ] 1.1.1. First task.\n\n",
            "## 2. Phase two\n\n",
            "### 2.1. Step two\n\n",
            "- [ ] 2.1.1. Second task. Blocks 2.1.1.\n",
        ))
        .expect("target should be written");

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(&stdout, "Blocks 2.1.1.");
    Ok(())
}
