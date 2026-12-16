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

/// One rewriting command over the citation fixture, with its expected output.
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

    let output = rewrite(&test_workspace, &case.rewrite)?;
    let command = case.rewrite.command;

    assert_citations_preserved(command, &output, SURVIVING_CITATIONS);
    assert_citations_preserved(command, &output, case.citations);
    if command == "replace" {
        assert_contains(
            &output,
            "- [ ] 1.1.1. Inserted cited task.[^inserted] Requires 1.1.2.",
        );
        assert_contains(&output, "  [^inserted]: Inserted definition.");
    }
    assert_exact(&output, case.expected, command)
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
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "[^1]: Source note.\n\n",
            "- [ ] 1.1.1. Task one.\n",
            "- [ ] 1.1.2. Inserted task.\n",
            "- [ ] 1.1.3. Task two.[^1]\n",
        ),
        "insert between task lists",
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

/// Rescuing a definition must keep its precedence over a duplicate label.
///
/// GFM resolves a citation to the *first* definition with its label. The doomed
/// step's definition came first, so after deletion it must still precede the
/// survivor's same-label definition; otherwise the surviving citation would
/// silently point at different content. Both survivor positions are checked,
/// because a step renders its body before its trailing blocks: a survivor
/// definition in the body would otherwise win.
#[rstest]
#[case::survivor_definition_trailing(concat!(
    "### 1.2. Survivor step\n\n",
    "- [ ] 1.2.1. Task two.[^1]\n\n",
    "[^1]: The later definition.\n",
))]
#[case::survivor_definition_body(concat!(
    "### 1.2. Survivor step\n\n",
    "[^1]: The later definition.\n\n",
    "- [ ] 1.2.1. Task two.[^1]\n",
))]
fn rescued_definition_keeps_its_precedence(
    workspace: TestResult<Workspace>,
    #[case] survivor: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&format!(
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Doomed step\n\n",
            "- [ ] 1.1.1. Task one.\n\n",
            "[^1]: The earlier definition.\n\n",
            "{}"
        ),
        survivor
    ))?;

    let output = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1.1"])?
        .stdout
        .unwrap_or_default();

    let earlier = output
        .find("[^1]: The earlier definition.")
        .ok_or("the rescued definition must survive")?;
    let later = output
        .find("[^1]: The later definition.")
        .ok_or("the survivor's own definition must survive")?;
    if earlier >= later {
        return Err(format!("the earlier definition must keep precedence, got:\n{output}").into());
    }
    Ok(())
}

/// A definition nested in a list survives a rewrite that changes that list.
///
/// The containing task-body list is re-rendered when a dependency anchor in it
/// is renumbered, so the nested definition passes through the canonical
/// renderer. Its bytes must still be unchanged: only the anchor moves.
#[rstest]
fn a_nested_definition_survives_a_changed_list(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  - Body bullet. Requires 1.1.2.\n\n",
        "    [^n]: Nested citation.\n\n",
        "- [ ] 1.1.2. Task two.\n",
    ))?;
    test_workspace.write_fragment("- [ ] 9.9.9. Inserted task.\n")?;

    let output = run_from_args([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "  - Body bullet. Requires 1.1.3.");
    assert_contains(&output, "    [^n]: Nested citation.");
    Ok(())
}
