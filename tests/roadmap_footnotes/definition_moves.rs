//! Step definition moves preserve GFM first-definition-wins precedence.
//!
//! When a step contains trailing footnote definitions before another task
//! list, definitions without a conflicting task label move ahead of the tasks,
//! while conflicting labels stay in `trailing`. A mixed subtree is split by
//! label so a moved duplicate never renders ahead of the definition that owns a
//! citation. These cases pin each label's ordering rule.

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

/// One moved-definition fixture and its expected output ordering.
#[derive(Clone, Copy)]
struct MoveOrderCase {
    /// Target roadmap passed to the insert operation.
    target: &'static str,
    /// Ordered text pairs that must appear in sequence.
    ordered: &'static [(&'static str, &'static str)],
}

/// Assert every ordered pair in `case` appears in the rendered output.
fn assert_move_order(workspace: TestResult<Workspace>, case: MoveOrderCase) -> TestResult {
    let output = insert_before_first_task(workspace, case.target)?;
    for &(first, second) in case.ordered {
        assert_appears_before(&output, ExpectedOrder { first, second })?;
    }
    Ok(())
}

#[rstest]
// A movable outer definition keeps source order ahead of a later duplicate:
// `[^outer]` moves to `body`, while its conflicting nested `[^n]` stays in
// `trailing` after the task definition that owns the citation.
#[case::movable_outer_definition_keeps_later_duplicate_order(MoveOrderCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  [^n]: Task definition.\n\n",
        "[^outer]: First outer.\n\n",
        "    [^n]:   Nested clash.\n\n",
        "[^outer]: Second outer.\n\n",
        "- [ ] 1.1.2. Task two.[^outer]\n",
    ),
    ordered: &[
        ("[^outer]: First outer.", "[^outer]: Second outer."),
        ("[^outer]: Second outer.", "Task two.[^outer]"),
        ("[^n]: Task definition.", "[^n]:   Nested clash."),
        ("Task two.[^outer]", "[^n]:   Nested clash."),
    ],
})]
// `labels_defined_by_tasks` must inspect sub-task bodies as well as task-body
// blocks; missing `[^n]` would move the standalone duplicate into the body.
#[case::sub_task_definition_keeps_a_standalone_duplicate_in_trailing(MoveOrderCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  - [ ] 1.1.1.1. Sub-task.\n\n",
        "    [^n]: Sub-task definition.\n\n",
        "[^n]: Standalone definition.\n\n",
        "- [ ] 1.1.2. Task two.[^n]\n",
    ),
    ordered: &[
        (
            "[^n]: Sub-task definition.",
            "[^n]: Standalone definition.",
        ),
        ("Task two.[^n]", "[^n]: Standalone definition."),
    ],
})]
// A nested clash extracts only the conflicting definition: `[^outer]` moves to
// `body`, while `[^n]` stays in `trailing` after the task that owns it.
#[case::nested_definition_clash_extracts_only_the_conflicting_definition(MoveOrderCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  [^n]: Task definition.\n\n",
        "[^outer]: Outer.\n\n",
        "    [^n]:   Nested clash.\n\n",
        "- [ ] 1.1.2. Task two.[^outer]\n",
    ),
    ordered: &[
        ("[^outer]: Outer.", "Task one."),
        ("Task two.[^outer]", "[^n]:   Nested clash."),
        ("[^n]: Task definition.", "[^n]:   Nested clash."),
    ],
})]
// A nested clash keeps the earlier task definition bound for `[^n]` while
// `[^outer]` moves into `body` so task two cites it.
#[case::nested_clash_keeps_the_task_citation_binding(MoveOrderCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.[^n]\n\n",
        "  [^n]: Earlier.\n\n",
        "[^outer]: Outer.\n\n",
        "    [^n]: Later.\n\n",
        "- [ ] 1.1.2. Task two.[^outer]\n",
    ),
    ordered: &[
        ("[^outer]: Outer.", "Task one.[^n]"),
        ("[^n]: Earlier.", "[^n]: Later."),
        ("Task two.[^outer]", "[^n]: Later."),
    ],
})]
// A split subtree preserves both citations when a later task defines the
// conflicting nested label: `[^outer]` precedes `Later outer`, and `[^n]` keeps
// `Task source` ahead of `Nested duplicate`.
#[case::split_subtree_preserves_both_citation_bindings(MoveOrderCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. First.[^n]\n\n",
        "  [^n]: Task source.\n\n",
        "[^outer]: Original outer.\n\n",
        "    [^n]: Nested duplicate.\n\n",
        "- [ ] 1.1.2. Second.[^outer]\n\n",
        "  [^outer]: Later outer.\n",
    ),
    ordered: &[
        ("[^outer]: Original outer.", "First.[^n]"),
        ("[^outer]: Original outer.", "[^outer]: Later outer."),
        ("[^n]: Task source.", "[^n]: Nested duplicate."),
        ("Second.[^outer]", "[^n]: Nested duplicate."),
    ],
})]
// A conflicting outer definition stays in `trailing`, while its free nested
// `[^inner]` is extracted and promoted into `body` ahead of task two.
#[case::split_subtree_promotes_a_non_conflicting_nested_definition(MoveOrderCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.[^outer]\n\n",
        "  [^outer]: Task outer.\n\n",
        "[^outer]: Standalone outer.\n\n",
        "    [^inner]: Promoted inner.\n\n",
        "- [ ] 1.1.2. Task two.[^inner]\n",
    ),
    ordered: &[
        ("[^inner]: Promoted inner.", "Task two.[^inner]"),
        ("[^outer]: Task outer.", "[^outer]: Standalone outer."),
        ("Task two.[^inner]", "[^outer]: Standalone outer."),
    ],
})]
fn definition_moves_preserve_citation_order(
    workspace: TestResult<Workspace>,
    #[case] case: MoveOrderCase,
) -> TestResult {
    assert_move_order(workspace, case)
}

/// Assert rendered GFM HTML binds `label` to `expected`, not `forbidden`.
fn assert_html_binding(output: &str, label: &str, expected: &str, forbidden: &str) -> TestResult {
    let html = markdown::to_html_with_options(output, &markdown::Options::gfm())
        .map_err(|error| format!("rendered output must parse as GFM: {error:?}"))?;
    let marker = format!("<li id=\"user-content-fn-{label}\">");
    let Some((_, after_marker)) = html.split_once(&marker) else {
        return Err(format!(
            "rendered HTML lacks a footnote item for [^{label}]\nHTML:\n{html}\noutput:\n{output}"
        )
        .into());
    };
    let Some((item, _)) = after_marker.split_once("</li>") else {
        return Err(format!(
            concat!(
                "rendered footnote item for [^{label}] is unterminated\n",
                "HTML:\n{html}\noutput:\n{output}"
            ),
            label = label,
            html = html,
            output = output
        )
        .into());
    };
    if !item.contains(expected) {
        return Err(format!(
            concat!(
                "the [^{label}] footnote item must contain {expected}\n",
                "item:\n{item}\nHTML:\n{html}\noutput:\n{output}"
            ),
            label = label,
            expected = expected,
            item = item,
            html = html,
            output = output
        )
        .into());
    }
    if item.contains(forbidden) {
        return Err(format!(
            concat!(
                "the [^{label}] footnote item must not contain {forbidden}\n",
                "item:\n{item}\nHTML:\n{html}\noutput:\n{output}"
            ),
            label = label,
            forbidden = forbidden,
            item = item,
            html = html,
            output = output
        )
        .into());
    }
    Ok(())
}

/// A split subtree must keep same-label copies in source order when reparsed.
///
/// The conflicting nested `[^drop]` keeps its definition in trailing, while
/// both `[^x]` definitions belong in the body. Rendering the rewritten roadmap
/// as GFM HTML must bind `[^drop]` to Task source and `[^x]` to First source,
/// not to copies left inside retained definitions.
#[rstest]
fn split_subtree_reparse_keeps_first_citation_binding(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let output = insert_before_first_task(
        workspace,
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. First.[^drop]\n\n",
            "  [^drop]: Task source.\n\n",
            "[^keep]: Keep.\n\n",
            "    [^drop]: Later drop.\n\n",
            "        [^x]: First source.\n\n",
            "    [^x]: Second source.\n\n",
            "- [ ] 1.1.2. Second.[^x]\n",
        ),
    )?;

    assert_html_binding(&output, "drop", "Task source.", "Later drop.")?;
    assert_html_binding(&output, "x", "First source.", "Second source.")
}
