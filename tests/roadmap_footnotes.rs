//! Footnote references and definitions survive every rewriting command.
//!
//! Issue [#296] requires that `insert`, `replace`, `delete` and `append`
//! preserve GFM citations byte for byte: neither the visible `[^label]` marker
//! nor a definition block is roadmap content, so no command may rewrite,
//! renumber, drop or move either. The expected output of each command is
//! pinned as a fixture, so a change that rewrites a citation also changes a
//! committed expectation rather than passing silently.
//!
//! [#296]: https://github.com/leynos/mapsplice/issues/296

#[path = "support/assertions.rs"]
mod assertions;
#[path = "support/roadmap_workspace.rs"]
mod workspace_support;

use assertions::assert_contains;
use mapsplice::run_from_args;
use rstest::rstest;
use workspace_support::{TestResult, Workspace, workspace};

/// The cited roadmap every case rewrites.
const FOOTNOTE_TARGET: &str =
    include_str!("fixtures/roadmap_append_preservation/footnote_target.txt");

/// A phase fragment whose insertion renumbers nothing cited.
const PHASE_FRAGMENT: &str =
    include_str!("fixtures/roadmap_append_preservation/footnote_fragment.txt");

/// A cited task fragment inserted after an existing task.
const INSERT_FRAGMENT: &str =
    include_str!("fixtures/roadmap_append_preservation/footnote_insert_fragment.txt");

/// A cited task fragment replacing an existing task.
const REPLACE_FRAGMENT: &str =
    include_str!("fixtures/roadmap_append_preservation/footnote_replace_fragment.txt");

const APPEND_EXPECTED: &str =
    include_str!("fixtures/roadmap_append_preservation/footnote_append_expected.txt");

const INSERT_EXPECTED: &str =
    include_str!("fixtures/roadmap_append_preservation/footnote_insert_expected.txt");

const REPLACE_EXPECTED: &str =
    include_str!("fixtures/roadmap_append_preservation/footnote_replace_expected.txt");

const DELETE_EXPECTED: &str =
    include_str!("fixtures/roadmap_append_preservation/footnote_delete_expected.txt");

/// Citations outside the addressed task, which every command must preserve.
///
/// Each entry names only citation text, never a structural number: the
/// surviving sub-task is renumbered with its parent, while its reference and
/// body must survive unchanged. The pinned fixture asserts the numbering.
const SURVIVING_CITATIONS: &[&str] = &[
    "Cited sub-task.[^background]",
    "Sub-task body cited too.[^2]",
    "[^1]: Background reference.",
    "[^2]: A shared body reference.",
    "[^background]: A second, worded reference.",
];

/// Citations owned by the first task, which `replace` and `delete` remove with
/// the task's own body but `append` and `insert` must preserve.
const ADDRESSED_TASK_CITATIONS: &[&str] = &[
    "A cited body sentence.[^2] Another cited point.[^task]",
    "  [^task]: A definition owned by the task.",
];

/// Assert a set of citations survives in the command's standard output.
fn assert_citations_preserved(output: &str, citations: &[&str]) {
    for citation in citations {
        assert_contains(output, citation);
    }
}

/// Run one rewriting command over the citation fixture and return its stdout.
fn rewrite(
    test_workspace: &Workspace,
    fragment: Option<&str>,
    arguments: &[&str],
) -> TestResult<String> {
    test_workspace.write_target(FOOTNOTE_TARGET)?;
    if let Some(source) = fragment {
        test_workspace.write_fragment(source)?;
    }
    let mut argv = vec!["mapsplice", arguments[0], test_workspace.target.as_str()];
    argv.extend(&arguments[1..]);
    if fragment.is_some() {
        argv.push(test_workspace.fragment.as_str());
    }
    Ok(run_from_args(argv)?.stdout.unwrap_or_default())
}

/// Assert a command's output equals its pinned fixture exactly.
fn assert_exact(output: &str, expected: &str, command: &str) -> TestResult {
    if output == expected {
        Ok(())
    } else {
        Err(format!("{command} output changed\nexpected:\n{expected}\nactual:\n{output}").into())
    }
}

#[rstest]
fn append_preserves_references_and_definitions(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;

    let output = rewrite(&test_workspace, Some(PHASE_FRAGMENT), &["append"])?;

    assert_citations_preserved(&output, SURVIVING_CITATIONS);
    assert_citations_preserved(&output, ADDRESSED_TASK_CITATIONS);
    assert_exact(&output, APPEND_EXPECTED, "append")
}

#[rstest]
fn insert_preserves_references_and_definitions(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;

    let output = rewrite(
        &test_workspace,
        Some(INSERT_FRAGMENT),
        &["insert", "1.1.1", "--after"],
    )?;

    assert_citations_preserved(&output, SURVIVING_CITATIONS);
    assert_citations_preserved(&output, ADDRESSED_TASK_CITATIONS);
    assert_exact(&output, INSERT_EXPECTED, "insert")
}

#[rstest]
fn replace_preserves_surviving_references_and_definitions(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;

    let output = rewrite(
        &test_workspace,
        Some(REPLACE_FRAGMENT),
        &["replace", "1.1.1"],
    )?;

    assert_citations_preserved(&output, SURVIVING_CITATIONS);
    assert_contains(
        &output,
        "- [ ] 1.1.1. Inserted cited task.[^inserted] Requires 1.1.2.",
    );
    assert_contains(&output, "  [^inserted]: Inserted definition.");
    assert_exact(&output, REPLACE_EXPECTED, "replace")
}

#[rstest]
fn delete_preserves_surviving_references_and_definitions(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;

    let output = rewrite(&test_workspace, None, &["delete", "1.1.1"])?;

    assert_citations_preserved(&output, SURVIVING_CITATIONS);
    assert_exact(&output, DELETE_EXPECTED, "delete")
}
