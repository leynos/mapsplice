//! Definition-rescue precedence when sections are deleted or replaced.
//!
//! GFM binds a citation to the *first* definition carrying its label, so a
//! rescued definition must keep its original position relative to the surviving
//! section's own definitions. These tests pin that ordering for step deletion,
//! phase deletion, and for a definition moved between two merged task lists.

use super::*;

/// One deletion or insertion fixture and its expected output checks.
struct RescueCase<'a> {
    /// Target roadmap source.
    target: &'a str,
    /// Inserted fragment source, when the command takes one.
    fragment: Option<&'a str>,
    /// Command to run, such as `insert` or `delete`.
    command: &'a str,
    /// Step or phase anchor the command addresses.
    anchor: &'a str,
    /// Substrings that must appear in the output.
    present: &'a [&'a str],
    /// Ordered text pairs that must appear in sequence.
    ordered: &'a [(&'a str, &'a str)],
    /// Exact expected output, when the fixture pins every byte.
    exact: Option<ExactExpectation<'a>>,
}

/// Run each rescue fixture and assert exact output, surviving substrings, and
/// required ordering.
///
/// The `place_phase_definitions` preamble fallback is covered directly by the
/// `footnote_rules::rescue` unit tests: the CLI rejects deleting the only
/// phase because a roadmap must retain at least one numbered phase.
#[rstest]
#[case::rescued_definition_stays_before_trailing_survivor(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "[^1]: The earlier definition.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^1]\n\n",
        "[^1]: The later definition.\n",
    ),
    fragment: None,
    command: "delete",
    anchor: "1.1",
    present: &[],
    ordered: &[(
        "[^1]: The earlier definition.",
        "[^1]: The later definition.",
    )],
    exact: None,
})]
#[case::rescued_definition_stays_before_body_survivor(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "[^1]: The earlier definition.\n\n",
        "### 1.2. Survivor step\n\n",
        "[^1]: The later definition.\n\n",
        "- [ ] 1.2.1. Task two.[^1]\n",
    ),
    fragment: None,
    command: "delete",
    anchor: "1.1",
    present: &[],
    ordered: &[(
        "[^1]: The earlier definition.",
        "[^1]: The later definition.",
    )],
    exact: None,
})]
#[case::nested_definition_survives_changed_list(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  - Body bullet. Requires 1.1.2.\n\n",
        "    [^n]:   Nested citation.\n\n",
        "- [ ] 1.1.2. Task two.\n",
    ),
    fragment: Some("- [ ] 9.9.9. Inserted task.\n"),
    command: "insert",
    anchor: "1.1.1",
    present: &[],
    ordered: &[],
    exact: Some(ExactExpectation {
        expected: concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Inserted task.\n",
            "- [ ] 1.1.2. Task one.\n\n",
            "  - Body bullet. Requires 1.1.3.\n\n",
            "    [^n]:   Nested citation.\n",
            "- [ ] 1.1.3. Task two.\n",
        ),
        command: "insert",
    }),
})]
#[case::task_body_definition_keeps_bytes(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  - Body bullet. Requires 1.1.2.\n\n",
        "  [^n]:   Nested citation.\n\n",
        "- [ ] 1.1.2. Task two.\n",
    ),
    fragment: Some("- [ ] 9.9.9. Inserted task.\n"),
    command: "insert",
    anchor: "1.1.1",
    present: &["[^n]:   Nested citation.", "Requires 1.1.3."],
    ordered: &[],
    exact: None,
})]
#[case::rescued_phase_definition_keeps_precedence(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: The earlier definition.\n\n",
        "## 2. Survivor phase\n\n",
        "[^1]: The later definition.\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^1]\n",
    ),
    fragment: None,
    command: "delete",
    anchor: "1",
    present: &[],
    ordered: &[(
        "[^1]: The earlier definition.",
        "[^1]: The later definition.",
    )],
    exact: None,
})]
#[case::moved_definition_does_not_rebind_later_citation(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  [^n]: Earlier.\n\n",
        "[^n]: Later.\n\n",
        "- [ ] 1.1.2. Task two.[^n]\n",
    ),
    fragment: Some("- [ ] 9.9.9. Inserted task.\n"),
    command: "insert",
    anchor: "1.1.1",
    present: &[],
    ordered: &[("[^n]: Earlier.", "[^n]: Later.")],
    exact: None,
})]
#[case::deleting_last_phase_keeps_definition(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Survivor phase\n\n",
        "### 1.1. Survivor step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "## 2. Doomed phase\n\n",
        "### 2.1. Doomed step\n\n",
        "- [ ] 2.1.1. Task two.\n\n",
        "[^1]:   The rescued definition.\n",
    ),
    fragment: None,
    command: "delete",
    anchor: "2",
    present: &["[^1]:   The rescued definition.", "- [ ] 1.1.1. Task one.[^1]"],
    ordered: &[],
    exact: None,
})]
#[case::rescued_definition_yields_to_earlier_phase(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Survivor phase\n\n",
        "### 1.1. Survivor step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: Original.\n\n",
        "## 2. Doomed phase\n\n",
        "### 2.1. Doomed step\n\n",
        "- [ ] 2.1.1. Task two.[^1]\n\n",
        "[^1]: Later.\n",
    ),
    fragment: None,
    command: "delete",
    anchor: "2",
    present: &[],
    ordered: &[("[^1]: Original.", "[^1]: Later.")],
    exact: None,
})]
#[case::deleting_last_step_keeps_definition(RescueCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Survivor step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "### 1.2. Doomed step\n\n",
        "- [ ] 1.2.1. Task two.\n\n",
        "[^1]:   The rescued definition.\n",
    ),
    fragment: None,
    command: "delete",
    anchor: "1.2",
    present: &["[^1]:   The rescued definition.", "- [ ] 1.1.1. Task one.[^1]"],
    ordered: &[],
    exact: None,
})]
fn rescue_cases_preserve_definition_bytes_and_precedence(
    workspace: TestResult<Workspace>,
    #[case] case: RescueCase<'_>,
) -> TestResult {
    let output = rewrite(
        &workspace?,
        case.target,
        &Rewrite {
            command: case.command,
            options: &[case.anchor],
            fragment: case.fragment,
        },
    )?;
    if let Some(exact) = case.exact {
        assert_exact(&output, exact)?;
    }
    for needle in case.present {
        assert_contains(&output, needle);
    }
    for &(first, second) in case.ordered {
        assert_appears_before(&output, ExpectedOrder { first, second })?;
    }
    Ok(())
}

/// Deleting the only phase is rejected because a roadmap requires a phase.
///
/// The rescued-definition preamble fallback therefore cannot be exercised
/// through a successful CLI deletion; the direct unit tests in
/// `footnote_rules::rescue` cover that branch.
#[rstest]
fn deleting_the_only_phase_is_rejected(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]:   Preamble definition.\n",
    ))?;
    let error = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .err()
        .ok_or("deleting the only phase must be rejected")?;

    assert_contains(&error.to_string(), "at least one numbered phase");
    Ok(())
}

/// Three edits force the list containing the image to be rendered again.
/// Appending a phase leaves the same list untouched as a control.
#[rstest]
#[case::insert(Rewrite {
    command: "insert",
    options: &["1.1.1"],
    fragment: Some("- [ ] 9.9.9. New task.\n"),
}, "1.1.4")]
#[case::replace(Rewrite {
    command: "replace",
    options: &["1.1.1"],
    fragment: Some("- [ ] 9.9.1. First.\n- [ ] 9.9.2. Second.\n"),
}, "1.1.4")]
#[case::delete(Rewrite {
    command: "delete",
    options: &["1.1.1"],
    fragment: None,
}, "1.1.2")]
#[case::append(Rewrite {
    command: "append",
    options: &[],
    fragment: Some(PHASE_FRAGMENT),
}, "1.1.3")]
fn nested_image_definition_keeps_source_bytes(
    workspace: TestResult<Workspace>,
    #[case] edit: Rewrite<'_>,
    #[case] dependency: &str,
) -> TestResult {
    const DEFINITION: &str = concat!(
        "    [^Fig&amp;A]:   ![A diagram](<figure (1).png> 'The figure')\n",
        "        See also **diagram one**.",
    );
    let target = format!(
        concat!(
            "# Roadmap\n\n## 1. Phase\n\n### 1.1. Step\n\n",
            "- [ ] 1.1.1. Editable task.\n",
            "- [ ] 1.1.2. Consumer.\n\n",
            "  - Diagram.[^Fig&amp;A] Requires 1.1.3.\n\n",
            "{}\n\n",
            "- [ ] 1.1.3. Prerequisite.\n",
        ),
        DEFINITION,
    );
    let output = rewrite(&workspace?, &target, &edit)?;
    assert_contains(
        &output,
        &format!("  - Diagram.[^Fig&amp;A] Requires {dependency}.\n\n{DEFINITION}\n"),
    );
    if output.matches("[^Fig&amp;A]:").count() != 1 {
        return Err(format!(
            "{} duplicated the image definition in {output}",
            edit.command
        )
        .into());
    }
    Ok(())
}

/// A tab supplies four columns here. Removing four bytes would also consume
/// three spaces belonging to the definition's second paragraph.
#[rstest]
fn dependency_edit_preserves_tabbed_continuation(workspace: TestResult<Workspace>) -> TestResult {
    const NOTE: &str = "    [^n]:   First.\n\n\t    Second paragraph.";
    let target = format!(
        concat!(
            "## 1. Phase\n\n### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task one.[^n]\n\n",
            "  - Body bullet. Requires 1.1.2.\n\n{}\n\n",
            "- [ ] 1.1.2. Task two.\n",
        ),
        NOTE,
    );
    let edit = Rewrite {
        command: "insert",
        options: &["1.1.1"],
        fragment: Some("- [ ] 9.9.9. Inserted task.\n"),
    };
    require_two_note_paragraphs(&target)?;
    let output = rewrite(&workspace?, &target, &edit)?;
    assert_contains(&output, &format!("Requires 1.1.3.\n\n{NOTE}\n"));
    require_two_note_paragraphs(&output)
}

/// Validate that the continuation still belongs to the citation on reparse.
fn require_two_note_paragraphs(source: &str) -> TestResult {
    use markdown::mdast::Node;

    fn find_note(node: &Node) -> Option<&Node> {
        if matches!(node, Node::FootnoteDefinition(_)) {
            Some(node)
        } else {
            node.children()?.iter().find_map(find_note)
        }
    }

    let root = markdown::to_mdast(source, &markdown::ParseOptions::gfm())
        .map_err(|error| error.to_string())?;
    let children = find_note(&root).and_then(Node::children).map(Vec::as_slice);
    if !matches!(children, Some([Node::Paragraph(_), Node::Paragraph(_)])) {
        return Err(format!("expected two paragraphs inside the definition in {source:?}").into());
    }
    Ok(())
}
