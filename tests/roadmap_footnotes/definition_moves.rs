//! Step definition moves preserve GFM first-definition-wins precedence.
//!
//! When a step contains trailing footnote definitions before another task
//! list, definitions without a conflicting task label move ahead of the tasks.
//! These cases pin the labels that must keep a definition in `trailing` so a
//! moved duplicate never renders ahead of the definition that owns a citation.

use super::*;

/// Write `target`, insert a task before the first task, and return the output.
fn insert_before_first_task(workspace: TestResult<Workspace>, target: &str) -> TestResult<String> {
    let test_workspace = workspace?;
    test_workspace.write_target(target)?;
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
    Ok(output)
}

/// A retained definition keeps a later duplicate of its outer label behind it.
///
/// The first standalone definition declares `[^outer]` and nests `[^n]`, which
/// clashes with the task definition. It therefore stays in `trailing`, and its
/// outer label must join the exclusion set: otherwise the later standalone
/// `[^outer]` moves into the body ahead of the tasks, takes the citation
/// binding, and renders before the first definition.
#[rstest]
fn a_retained_definition_keeps_a_later_duplicate_in_trailing(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let output = insert_before_first_task(
        workspace,
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task one.\n\n",
            "  [^n]: Task definition.\n\n",
            "[^outer]: First outer.\n\n",
            "    [^n]: Nested clash.\n\n",
            "[^outer]: Second outer.\n\n",
            "- [ ] 1.1.2. Task two.[^outer]\n",
        ),
    )?;

    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "[^n]: Task definition.",
            second: "[^outer]: First outer.",
        },
    )?;
    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "[^outer]: First outer.",
            second: "[^outer]: Second outer.",
        },
    )?;
    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "Task two.[^outer]",
            second: "[^outer]: Second outer.",
        },
    )?;
    Ok(())
}

/// A sub-task definition keeps a matching standalone definition in trailing.
///
/// `labels_defined_by_tasks` must inspect sub-task bodies as well as task-body
/// blocks. If it missed `[^n]` in the sub-task, the standalone `[^n]` would move
/// into the body and render ahead of the sub-task definition, rebinding the
/// citation.
#[rstest]
fn a_sub_task_definition_keeps_a_standalone_duplicate_in_trailing(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let output = insert_before_first_task(
        workspace,
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task one.\n\n",
            "  - [ ] 1.1.1.1. Sub-task.\n\n",
            "    [^n]: Sub-task definition.\n\n",
            "[^n]: Standalone definition.\n\n",
            "- [ ] 1.1.2. Task two.[^n]\n",
        ),
    )?;

    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "[^n]: Sub-task definition.",
            second: "[^n]: Standalone definition.",
        },
    )?;
    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "Task two.[^n]",
            second: "[^n]: Standalone definition.",
        },
    )?;
    Ok(())
}

/// A nested clash inside a standalone definition keeps the whole subtree back.
///
/// The outer label `[^outer]` does not clash with any task label, but the
/// `[^n]` definition nested inside it does. Moving the subtree into the body
/// would place its nested `[^n]` before the task definition and rebind that
/// citation, so every label in the subtree must be scanned.
#[rstest]
fn a_nested_definition_clash_keeps_the_subtree_in_trailing(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let output = insert_before_first_task(
        workspace,
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task one.\n\n",
            "  [^n]: Task definition.\n\n",
            "[^outer]: Outer.\n\n",
            "    [^n]: Nested clash.\n\n",
            "- [ ] 1.1.2. Task two.[^outer]\n",
        ),
    )?;

    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "[^n]: Task definition.",
            second: "[^outer]: Outer.",
        },
    )?;
    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "Task two.[^outer]",
            second: "[^outer]: Outer.",
        },
    )?;
    Ok(())
}

/// A nested clash keeps a citation bound to the earlier task definition.
///
/// The task cites `[^n]` and defines it in its own body; the standalone
/// `[^outer]` definition nests a later `[^n]`. Keeping the subtree in trailing
/// preserves first-definition-wins, so the earlier task definition still owns
/// the citation.
#[rstest]
fn a_nested_clash_keeps_the_task_citation_binding(workspace: TestResult<Workspace>) -> TestResult {
    let output = insert_before_first_task(
        workspace,
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task one.[^n]\n\n",
            "  [^n]: Earlier.\n\n",
            "[^outer]: Outer.\n\n",
            "    [^n]: Later.\n\n",
            "- [ ] 1.1.2. Task two.[^outer]\n",
        ),
    )?;

    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "[^n]: Earlier.",
            second: "[^outer]: Outer.",
        },
    )?;
    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "[^n]: Earlier.",
            second: "[^n]: Later.",
        },
    )?;
    assert_appears_before(
        &output,
        ExpectedOrder {
            first: "Task two.[^outer]",
            second: "[^outer]: Outer.",
        },
    )?;
    Ok(())
}
