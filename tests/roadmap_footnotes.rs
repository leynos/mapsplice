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
#[path = "roadmap_footnotes/container_rescue.rs"]
mod container_rescue;
#[path = "roadmap_footnotes/definition_moves.rs"]
mod definition_moves;
#[path = "roadmap_footnotes/replacement.rs"]
mod replacement;
#[path = "roadmap_footnotes/rescue.rs"]
mod rescue;
#[path = "roadmap_footnotes/rescue_order.rs"]
mod rescue_order;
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

/// Two output fragments whose expected relative order is asserted.
#[derive(Clone, Copy)]
struct ExpectedOrder<'a> {
    /// Text expected to appear first.
    first: &'a str,
    /// Text expected to appear after `first`.
    second: &'a str,
}

/// Assert `order.first` appears before `order.second` in a command's output.
fn assert_appears_before(output: &str, order: ExpectedOrder<'_>) -> TestResult {
    let first_at = output
        .find(order.first)
        .ok_or_else(|| format!("missing {:?} in output:\n{output}", order.first))?;
    let second_at = output
        .find(order.second)
        .ok_or_else(|| format!("missing {:?} in output:\n{output}", order.second))?;
    if first_at >= second_at {
        return Err(format!(
            "{:?} must precede {:?}, got:\n{output}",
            order.first, order.second
        )
        .into());
    }
    Ok(())
}

/// Citations expected to survive in a named command's standard output.
#[derive(Clone, Copy)]
struct CitationExpectation<'a> {
    /// Command name shown when a citation is missing.
    command: &'a str,
    /// Citations the command must preserve.
    citations: &'a [&'a str],
}

/// Assert every citation in `expected` survives in the command output.
///
/// The command name is part of the failure message, so a broken citation names
/// which of `append`, `insert`, `replace` or `delete` dropped it.
fn assert_citations_preserved(output: &str, expected: CitationExpectation<'_>) {
    for citation in expected.citations {
        assert!(
            output.contains(citation),
            "{} should preserve citation {citation:?}\noutput:\n{output}",
            expected.command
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

/// Run one rewriting command over the supplied roadmap and return its stdout.
///
/// The fragment path always follows the target, matching the command line the
/// binary documents; a command that takes no fragment omits it.
fn rewrite(test_workspace: &Workspace, target: &str, request: &Rewrite<'_>) -> TestResult<String> {
    test_workspace.write_target(target)?;
    let mut argv = vec!["mapsplice", request.command, test_workspace.target.as_str()];
    argv.extend(request.options);
    if let Some(source) = request.fragment {
        test_workspace.write_fragment(source)?;
        argv.push(test_workspace.fragment.as_str());
    }
    run_from_args(argv)?
        .stdout
        .ok_or_else(|| "missing edited roadmap".into())
}

/// Exact command output paired with the command name used in diagnostics.
#[derive(Clone, Copy)]
struct ExactExpectation<'a> {
    /// Exact standard output the command must produce.
    expected: &'a str,
    /// Command name shown when the output differs.
    command: &'a str,
}

/// Assert a command's output equals its pinned fixture exactly.
fn assert_exact(output: &str, expected: ExactExpectation<'_>) -> TestResult {
    if output == expected.expected {
        Ok(())
    } else {
        Err(format!(
            "{} output changed\nexpected:\n{}\nactual:\n{output}",
            expected.command, expected.expected
        )
        .into())
    }
}

/// One rewriting command over the supplied roadmap, with its expected output.
struct PreservationCase<'a> {
    /// Command name and any options between it and the target.
    rewrite: Rewrite<'a>,
    /// Citations the command must keep in its output.
    citations: &'a [&'a str],
    /// Exact expected standard output.
    expected: &'a str,
}

#[rstest]
#[case::append(PreservationCase {
    rewrite: Rewrite {
        command: "append",
        options: &[],
        fragment: Some(PHASE_FRAGMENT),
    },
    citations: ADDRESSED_TASK_CITATIONS,
    expected: APPEND_EXPECTED,
})]
#[case::insert(PreservationCase {
    rewrite: Rewrite {
        command: "insert",
        options: &["1.1.1", "--after"],
        fragment: Some(INSERT_FRAGMENT),
    },
    citations: ADDRESSED_TASK_CITATIONS,
    expected: INSERT_EXPECTED,
})]
#[case::replace(PreservationCase {
    rewrite: Rewrite {
        command: "replace",
        options: &["1.1.1"],
        fragment: Some(REPLACE_FRAGMENT),
    },
    // Replacing the task drops its own body, which the next assertion covers.
    citations: &[],
    expected: REPLACE_EXPECTED,
})]
#[case::delete(PreservationCase {
    rewrite: Rewrite {
        command: "delete",
        options: &["1.1.1"],
        fragment: None,
    },
    citations: &[],
    expected: DELETE_EXPECTED,
})]
fn rewriting_preserves_citations(
    workspace: TestResult<Workspace>,
    #[case] case: PreservationCase<'_>,
) -> TestResult {
    let test_workspace = workspace?;

    let output = rewrite(&test_workspace, FOOTNOTE_TARGET, &case.rewrite)?;
    let command = case.rewrite.command;

    assert_citations_preserved(
        &output,
        CitationExpectation {
            command,
            citations: SURVIVING_CITATIONS,
        },
    );
    assert_citations_preserved(
        &output,
        CitationExpectation {
            command,
            citations: case.citations,
        },
    );
    if command == "replace" {
        assert_contains(
            &output,
            "- [ ] 1.1.1. Inserted cited task.[^inserted] Requires 1.1.2.",
        );
        assert_contains(&output, "  [^inserted]: Inserted definition.");
    }
    assert_exact(
        &output,
        ExactExpectation {
            expected: case.expected,
            command,
        },
    )
}

/// A definition written between two task lists does not close the step.
///
/// The definition is citation source, so both lists stay in the same step and
/// the definition renders ahead of the merged list rather than after it. This
/// shape is normalized by design, which is why it is pinned here rather than as
/// a golden `target.md` that must round-trip unchanged.
#[rstest]
fn definition_between_task_lists_keeps_both_lists(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "[^1]: Source note.\n\n",
        "- [ ] 1.1.2. Task two.[^1]\n",
    ))?;
    test_workspace.write_fragment("- [ ] 9.9.9. Inserted task.\n")?;

    let output = run_from_args([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "1.1.2",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_exact(
        &output,
        ExactExpectation {
            expected: concat!(
                "# Roadmap\n\n",
                "## 1. Phase\n\n",
                "### 1.1. Step\n\n",
                "[^1]: Source note.\n\n",
                "- [ ] 1.1.1. Task one.\n",
                "- [ ] 1.1.2. Inserted task.\n",
                "- [ ] 1.1.3. Task two.[^1]\n",
            ),
            command: "insert between task lists",
        },
    )
}

/// Replacing a phase must keep its standalone definitions.
///
/// A citation in a surviving phase may point at a definition the replaced
/// phase happened to hold, so the replacement carries the definition into a
/// surviving phase instead of orphaning the citation.
#[rstest]
fn replacing_a_phase_rescues_its_definitions(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "[^1]: Background reference.\n\n",
        "## 2. Survivor phase\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^1]\n",
    ))?;
    test_workspace.write_fragment(concat!(
        "## 9. Replacement phase\n\n",
        "### 9.1. Replacement step\n\n",
        "- [ ] 9.1.1. Replacement task.\n",
    ))?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "- [ ] 1.1.1. Replacement task.");
    assert_contains(&output, "- [ ] 2.1.1. Task two.[^1]");
    assert_contains(&output, "[^1]: Background reference.");
    Ok(())
}
