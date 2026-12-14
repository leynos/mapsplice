//! Rewriting preserves external design-document references byte for byte.
//!
//! An external reference never resolves against the roadmap, so a renumbering
//! edit must move the anchors around it while leaving the document and its
//! internal references exactly as written. These cases drive the real CLI, so
//! they exercise the shared scanner through both the rewrite and the render
//! paths.

use mapsplice::run_from_args;
use rstest::rstest;

use super::{
    assert_contains,
    support::{TestResult, Workspace, workspace},
};

/// A target with a prerequisite phase and a consumer that mixes an external
/// reference with a roadmap anchor.
const TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n\n",
    "## 2. Phase two\n\n",
    "### 2.1. Step two\n\n",
    "- [ ] 2.1.1. Consumer. Requires 2.1.1 and RFC-0002 G1, G-2.\n",
);

#[rstest]
#[serial_test::serial(observability_metrics)]
fn delete_preserves_an_external_reference_while_renumbering_anchors(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TARGET)?;

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(
        &stdout,
        "- [ ] 1.1.1. Consumer. Requires 1.1.1 and RFC-0002 G1, G-2.",
    );
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn insert_preserves_an_external_reference_while_renumbering_anchors(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n",
        "- [ ] 1.1.2. Consumer. Requires 1.1.1 and ADR-007.\n",
    ))?;
    test_workspace.write_fragment("- [ ] 9.9.9. Inserted task.\n")?;

    let outcome = run_from_args([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])
    .expect("insert command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    // The inserted task takes 1.1.2, so the consumer moves to 1.1.3 and its
    // anchor follows, while the ADR reference is untouched.
    assert_contains(
        &stdout,
        "- [ ] 1.1.3. Consumer. Requires 1.1.2 and ADR-007.",
    );
    Ok(())
}

/// A spaced document reference is normalized only on export, never in the
/// roadmap source, so a rewrite keeps the source spelling byte for byte.
#[rstest]
#[serial_test::serial(observability_metrics)]
fn delete_preserves_a_spaced_document_reference(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n\n",
        "## 2. Phase two\n\n",
        "### 2.1. Step two\n\n",
        "- [ ] 2.1.1. Consumer. Requires 2.1.1 and RFC 0002.\n",
    ))?;

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(&stdout, "Requires 1.1.1 and RFC 0002.");
    Ok(())
}
