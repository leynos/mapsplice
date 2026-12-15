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

/// Assert a set of citations survives in the named command's standard output.
///
/// The command name is part of the failure message, so a broken citation names
/// which of `append`, `insert`, `replace` or `delete` dropped it.
fn assert_citations_preserved(command: &str, output: &str, citations: &[&str]) {
    for citation in citations {
        assert!(
            output.contains(citation),
            "{command} should preserve citation {citation:?}\noutput:\n{output}"
        );
    }
}

/// One rewriting command and the words that appear between it and the target.
struct Rewrite<'a> {
    /// Command name, such as `insert`.
    command: &'a str,
    /// Extra command words, such as an anchor or `--after`.
    options: &'a [&'a str],
    /// Citation fixture to write as the fragment, when the command takes one.
    fragment: Option<&'a str>,
}

/// Run one rewriting command over the citation fixture and return its stdout.
///
/// The fragment path always follows the target, matching the command line the
/// binary documents; a command that takes no fragment omits it.
fn rewrite(test_workspace: &Workspace, request: &Rewrite<'_>) -> TestResult<String> {
    test_workspace.write_target(FOOTNOTE_TARGET)?;
    let mut argv = vec!["mapsplice", request.command, test_workspace.target.as_str()];
    argv.extend(request.options);
    if let Some(source) = request.fragment {
        test_workspace.write_fragment(source)?;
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

    let output = rewrite(
        &test_workspace,
        &Rewrite {
            command: "append",
            options: &[],
            fragment: Some(PHASE_FRAGMENT),
        },
    )?;

    assert_citations_preserved("append", &output, SURVIVING_CITATIONS);
    assert_citations_preserved("append", &output, ADDRESSED_TASK_CITATIONS);
    assert_exact(&output, APPEND_EXPECTED, "append")
}

#[rstest]
fn insert_preserves_references_and_definitions(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;

    let output = rewrite(
        &test_workspace,
        &Rewrite {
            command: "insert",
            options: &["1.1.1", "--after"],
            fragment: Some(INSERT_FRAGMENT),
        },
    )?;

    assert_citations_preserved("insert", &output, SURVIVING_CITATIONS);
    assert_citations_preserved("insert", &output, ADDRESSED_TASK_CITATIONS);
    assert_exact(&output, INSERT_EXPECTED, "insert")
}

#[rstest]
fn replace_preserves_surviving_references_and_definitions(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;

    let output = rewrite(
        &test_workspace,
        &Rewrite {
            command: "replace",
            options: &["1.1.1"],
            fragment: Some(REPLACE_FRAGMENT),
        },
    )?;

    assert_citations_preserved("replace", &output, SURVIVING_CITATIONS);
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

    let output = rewrite(
        &test_workspace,
        &Rewrite {
            command: "delete",
            options: &["1.1.1"],
            fragment: None,
        },
    )?;

    assert_citations_preserved("delete", &output, SURVIVING_CITATIONS);
    assert_exact(&output, DELETE_EXPECTED, "delete")
}
