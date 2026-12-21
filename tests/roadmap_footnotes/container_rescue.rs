//! Removing a section rescues citations from non-task containers in source order.

use super::*;

const TARGET: &str = concat!(
    "## 1. Removed phase\n\n",
    "### 1.1. Removed step\n\n",
    "> Discard this quote.\n>\n",
    "> [^n]:   Quoted first.\n>\n",
    ">     [^inner]:   Nested once.\n\n",
    "- Discard this bullet.\n\n",
    "  [^n]:   Listed second.\n\n",
    "[^n]: Last standalone.\n\n",
    "- [ ] 1.1.1. Discard this task.\n\n",
    "  [^task]: Task-owned definition.\n\n",
    "### 1.2. Other step\n\n",
    "- [ ] 1.2.1. Other task.\n\n",
    "## 2. Surviving phase\n\n",
    "### 2.1. Survivor\n\n",
    "- [ ] 2.1.1. Read.[^n][^inner]\n",
);

#[rstest]
#[case::delete_step("1.1", None)]
#[case::delete_phase("1", None)]
#[case::replace_step("1.1", Some("### 9.1. Replacement\n\n- [ ] 9.1.1. New.\n"))]
#[case::replace_phase("1", Some(PHASE_FRAGMENT))]
fn section_edits_rescue_container_definitions(
    workspace: TestResult<Workspace>,
    #[case] anchor: &str,
    #[case] fragment: Option<&str>,
) -> TestResult {
    let edit = Rewrite {
        command: if fragment.is_some() {
            "replace"
        } else {
            "delete"
        },
        options: &[anchor],
        fragment,
    };
    let output = rewrite(&workspace?, TARGET, &edit)?;
    assert_rescued_source(&output);
    Ok(())
}

/// Inspect complete definition lines so a leftover quote prefix also fails.
fn assert_rescued_source(output: &str) {
    let definitions = output
        .lines()
        .filter(|line| line.contains("]:"))
        .collect::<Vec<_>>();
    assert_eq!(
        definitions,
        [
            "[^n]:   Quoted first.",
            "    [^inner]:   Nested once.",
            "[^n]:   Listed second.",
            "[^n]: Last standalone.",
        ],
        "each rescued definition must occur once in source order:\n{output}"
    );
    assert_contains(output, "Read.[^n][^inner]");
    assert!(
        !output.contains("Discard this"),
        "removed prose survived:\n{output}"
    );
}
