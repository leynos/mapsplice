//! Dependency-rewrite regressions driven through the command-line boundary.
//!
//! These cases exercise which text the rewriter treats as a `Requires`
//! reference and which incidental numbers it must leave alone. They share one
//! shape — write a target, delete phase 1, and assert on the output — so they
//! are one table rather than four near-identical bodies; a failing input names
//! itself instead of hiding the cases after it.

use mapsplice::run_from_args;
use rstest::rstest;

use super::{
    assertions::assert_contains,
    support::{TestResult, Workspace, workspace},
};

/// One dependency-rewrite scenario: the task text under test and the text the
/// rewrite must produce.
struct RewriteCase {
    /// The scenario name used in assertion diagnostics.
    name: &'static str,
    /// The second task's text, including its `Requires` or `Blocks` clause.
    task: &'static str,
    /// Text the rewritten output must contain.
    expected: &'static str,
}

/// Run one scenario through the binary and assert its rewritten output.
#[rstest]
#[case::dotted_versions(
    RewriteCase {
        name: "dotted versions",
        task: "- [ ] 2.1.1. Second task. Requires 1.0.0, 2.1.1, and 2.1.1.\n",
        expected: "Requires 1.0.0, 1.1.1, and 1.1.1.",
    }
)]
#[case::hyphenated_prefix(
    RewriteCase {
        name: "hyphenated prefix",
        task: "- [ ] 2.1.1. Second task. Requires task-2.1.1.\n",
        expected: "Requires task-1.1.1.",
    }
)]
#[case::hard_wrapped_clause(
    RewriteCase {
        name: "hard-wrapped clause",
        task: "- [ ] 2.1.1. Second task. Requires:\\\n  2.1.1.\n",
        expected: "Requires:\\\n  1.1.1.",
    }
)]
#[case::incidental_numbers(
    RewriteCase {
        name: "incidental numbers",
        task: concat!(
            "- [ ] 2.1.1. Second task. See §2.1. Released 1.4.0. Count 27. ",
            "Requires 2.1.1, 2.1.1.\n",
        ),
        expected: concat!(
            "- [ ] 1.1.1. Second task. See §2.1. Released 1.4.0. Count 27. ",
            "Requires 1.1.1, 1.1.1.",
        ),
    }
)]
#[case::blocks_clause(
    RewriteCase {
        name: "blocked clause",
        task: "- [ ] 2.1.1. Second task. Blocks 2.1.1.\n",
        expected: "Blocks 2.1.1.",
    }
)]
#[serial_test::serial(observability_metrics)]
fn dependency_rewrite_matches_the_expected_output(
    #[case] case: RewriteCase,
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    let target = format!(
        concat!(
            "# Example\n\n",
            "## 1. Phase one\n\n",
            "### 1.1. Step one\n\n",
            "- [ ] 1.1.1. First task.\n\n",
            "## 2. Phase two\n\n",
            "### 2.1. Step two\n\n",
            "{}",
        ),
        case.task
    );
    test_workspace.write_target(&target)?;

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .map_err(|error| format!("{}: delete command should succeed: {error}", case.name))?;
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(&stdout, case.expected);
    Ok(())
}

/// A dependency rewrite must not renumber an anchor inside a definition.
///
/// Definitions are citation material, so the anchor-like token in their prose
/// is plain text: only task and sub-task clauses are rewritten. The clause in
/// task 2.1.1 still moves to 1.1.1 while the definition keeps `2.1.1`, which
/// proves the rewriter skipped the definition rather than finding nothing.
#[rstest]
#[serial_test::serial(observability_metrics)]
fn an_anchor_inside_a_definition_is_not_rewritten(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n\n",
        "## 2. Phase two\n\n",
        "### 2.1. Step two\n\n",
        "- [ ] 2.1.1. Second task. Requires 2.1.1.[^n]\n\n",
        "[^n]: Requires 2.1.1.\n",
    ))?;

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .map_err(|error| format!("delete should succeed: {error}"))?;
    let stdout = outcome
        .stdout
        .ok_or("delete should write the roadmap to stdout")?;

    assert_contains(&stdout, "Requires 1.1.1.[^n]");
    assert_contains(&stdout, "[^n]: Requires 2.1.1.");
    Ok(())
}

/// A citation before an anchor stays byte for byte when the anchor renumbers.
///
/// The footnote reference sits between `Requires` and the anchor. Dependency
/// collection treats it as whitespace, so the anchor is recognized and
/// rewritten while the marker stays untouched in the clause text.
#[rstest]
#[serial_test::serial(observability_metrics)]
fn a_citation_before_an_anchor_survives_renumbering(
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
        "- [ ] 2.1.1. Second task. Requires [^n] 2.1.1.\n\n",
        "[^n]: A source.\n",
    ))?;

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .map_err(|error| format!("delete should succeed: {error}"))?;
    let stdout = outcome
        .stdout
        .ok_or("delete should write the roadmap to stdout")?;

    assert_contains(&stdout, "Requires [^n] 1.1.1.");
    assert_contains(&stdout, "[^n]: A source.");
    Ok(())
}
