//! Definition precedence when a replacement fragment defines the same label.
//!
//! Replacing a step or phase rescues the section's standalone definitions so
//! surviving citations keep their source. When the fragment supplies its own
//! definition for a label, the fragment's copy wins and the rescued copy is
//! dropped, while non-conflicting nested definitions survive in their original
//! order. Repeated replacements must not accumulate copies.

use super::*;

/// Expected substrings, lines, order and definition counts for replacement output.
struct ReplacementExpectations<'a> {
    /// Substrings that must appear in the output.
    present: &'a [&'a str],
    /// Substrings that must not appear in the output.
    absent: &'a [&'a str],
    /// Lines that must appear exactly as written.
    exact_lines: &'a [&'a str],
    /// Ordered text pairs that must appear in sequence.
    ordered: &'a [(&'a str, &'a str)],
    /// Definition label and expected definition count pairs.
    definition_counts: &'a [(&'a str, usize)],
}

/// One replacement fixture and the checks applied to its output.
struct ReplacementCase<'a> {
    /// Target roadmap source.
    target: &'a str,
    /// Fragment roadmap source.
    fragment: &'a str,
    /// Step or phase anchor to replace.
    anchor: &'a str,
    /// Checks applied to the command output.
    expected: ReplacementExpectations<'a>,
}

/// Run `mapsplice replace` for one case and return its standard output.
fn replace_case(test_workspace: &Workspace, case: &ReplacementCase<'_>) -> TestResult<String> {
    test_workspace.write_target(case.target)?;
    test_workspace.write_fragment(case.fragment)?;
    Ok(run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        case.anchor,
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default())
}

/// Assert the non-order expectations against `output`.
fn assert_replacement_expectations(output: &str, expected: &ReplacementExpectations<'_>) {
    for needle in expected.absent {
        assert!(
            !output.contains(needle),
            "unexpected {needle:?} in output:\n{output}"
        );
    }
    for needle in expected.present {
        assert_contains(output, needle);
    }
    for line in expected.exact_lines {
        assert!(
            output.lines().any(|output_line| output_line == *line),
            "expected a line {line:?} in output:\n{output}"
        );
    }
    for (label, count) in expected.definition_counts {
        let opener = format!("[{label}]:");
        let actual = output.matches(&opener).count();
        assert_eq!(
            actual, *count,
            "expected {count} definition(s) for {label}, got {actual}:\n{output}"
        );
    }
}

/// Assert each expected ordering pair appears in sequence.
fn assert_replacement_order(output: &str, ordered: &[(&str, &str)]) -> TestResult {
    for &(first, second) in ordered {
        assert_appears_before(output, ExpectedOrder { first, second })?;
    }
    Ok(())
}

#[rstest]
#[case::compact_nested_definition(ReplacementCase {
    target: concat!(
        "## 1. Phase\n\n### 1.1. Removed\n\n- [ ] 1.1.1. Task.[^drop]\n\n",
        "[^drop]: [^keep]:   Retained.\n\n",
        "### 1.2. Survivor\n\n- [ ] 1.2.1. Read.[^keep][^drop]\n\n",
        "[^keep]: Later duplicate.\n",
    ),
    fragment: "### 9.9. Replacement\n\n- [ ] 9.9.1. New.[^drop]\n\n[^drop]: New.\n",
    anchor: "1.1",
    expected: ReplacementExpectations {
        present: &["Read.[^keep][^drop]"],
        absent: &["[^drop]: [^keep]"],
        exact_lines: &["[^keep]:   Retained.", "[^drop]: New.", "[^keep]: Later duplicate."],
        ordered: &[("[^keep]:   Retained.", "[^keep]: Later duplicate.")],
        definition_counts: &[("^drop", 1), ("^keep", 2)],
    },
})]
#[case::step_fragment_definition_wins(ReplacementCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: Old definition.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^1]\n",
    ),
    fragment: concat!(
        "### 9.9. Replacement step\n\n",
        "- [ ] 9.9.1. Replacement task.[^1]\n\n",
        "[^1]: New definition.\n",
    ),
    anchor: "1.1",
    expected: ReplacementExpectations {
        present: &["[^1]: New definition.", "- [ ] 1.2.1. Task two.[^1]"],
        absent: &["[^1]: Old definition."],
        exact_lines: &[],
        ordered: &[],
        definition_counts: &[("^1", 1)],
    },
})]
#[case::phase_fragment_definition_wins(ReplacementCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: Old definition.\n\n",
        "## 2. Survivor phase\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^1]\n",
    ),
    fragment: concat!(
        "## 9. Replacement phase\n\n",
        "### 9.1. Replacement step\n\n",
        "- [ ] 9.1.1. Replacement task.[^1]\n\n",
        "[^1]: New definition.\n",
    ),
    anchor: "1",
    expected: ReplacementExpectations {
        present: &["[^1]: New definition."],
        absent: &["[^1]: Old definition."],
        exact_lines: &[],
        ordered: &[],
        definition_counts: &[("^1", 1)],
    },
})]
#[case::step_nested_collision_keeps_outer(ReplacementCase {
    target: concat!(
        "# Roadmap\n\n[asset]: map.png\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^outer]\n\n",
        "[^outer]:   Outer cites [^n] and [^A&amp;B]. ![Map][asset]\n\n",
        "    [^n]: Old nested definition.\n\n",
        "[^A&amp;B]: Note.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^outer]\n",
    ),
    fragment: concat!(
        "### 9.9. Replacement step\n\n",
        "- [ ] 9.9.1. Replacement task.[^n]\n\n",
        "[^n]: New nested definition.\n",
    ),
    anchor: "1.1",
    expected: ReplacementExpectations {
        present: &[
            "[^outer]:   Outer cites [^n] and [^A&amp;B]. ![Map][asset]",
            "[^n]: New nested definition.",
        ],
        absent: &["Old nested definition."],
        exact_lines: &[],
        ordered: &[],
        definition_counts: &[("^n", 1), ("^outer", 1)],
    },
})]
#[case::step_outer_collision_keeps_nested(ReplacementCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^outer]\n\n",
        "[^outer]: Old outer definition.\n\n",
        "    [^n]:   Nested source.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^n]\n",
    ),
    fragment: concat!(
        "### 9.9. Replacement step\n\n",
        "- [ ] 9.9.1. Replacement task.[^outer]\n\n",
        "[^outer]: New outer definition.\n",
    ),
    anchor: "1.1",
    expected: ReplacementExpectations {
        present: &[
            "[^outer]: New outer definition.",
            "- [ ] 1.2.1. Task two.[^n]",
        ],
        absent: &["Old outer definition."],
        exact_lines: &["[^n]:   Nested source."],
        ordered: &[],
        definition_counts: &[("^outer", 1), ("^n", 1)],
    },
})]
#[case::phase_outer_collision_keeps_nested(ReplacementCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^outer]\n\n",
        "[^outer]: Old outer definition.\n\n",
        "    [^n]: Nested source.\n\n",
        "## 2. Survivor phase\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^n]\n",
    ),
    fragment: concat!(
        "## 9. Replacement phase\n\n",
        "### 9.1. Replacement step\n\n",
        "- [ ] 9.1.1. Replacement task.[^outer]\n\n",
        "[^outer]: New outer definition.\n",
    ),
    anchor: "1",
    expected: ReplacementExpectations {
        present: &[
            "[^outer]: New outer definition.",
            "- [ ] 2.1.1. Task two.[^n]",
        ],
        absent: &["Old outer definition."],
        exact_lines: &["[^n]: Nested source."],
        ordered: &[],
        definition_counts: &[("^outer", 1), ("^n", 1)],
    },
})]
#[case::step_promoted_definition_precedence(ReplacementCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^keep]\n\n",
        "[^keep]: Keep.\n\n",
        "    [^drop]: Old.\n\n",
        "        [^x]: First source.\n\n",
        "    [^x]: Second source.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^x]\n",
    ),
    fragment: concat!(
        "### 9.9. Replacement step\n\n",
        "- [ ] 9.9.1. Replacement task.[^drop]\n\n",
        "[^drop]: New drop.\n",
    ),
    anchor: "1.1",
    expected: ReplacementExpectations {
        present: &["[^drop]: New drop.", "- [ ] 1.2.1. Task two.[^x]"],
        absent: &["[^drop]: Old."],
        exact_lines: &[],
        ordered: &[("[^x]: First source.", "[^x]: Second source.")],
        definition_counts: &[("^keep", 1), ("^drop", 1), ("^x", 2)],
    },
})]
#[case::phase_promoted_definition_precedence(ReplacementCase {
    target: concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^keep]\n\n",
        "[^keep]: Keep.\n\n",
        "    [^drop]: Old.\n\n",
        "        [^x]: First source.\n\n",
        "    [^x]: Second source.\n\n",
        "## 2. Survivor phase\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^x]\n",
    ),
    fragment: concat!(
        "## 9. Replacement phase\n\n",
        "### 9.1. Replacement step\n\n",
        "- [ ] 9.1.1. Replacement task.[^drop]\n\n",
        "[^drop]: New drop.\n",
    ),
    anchor: "1",
    expected: ReplacementExpectations {
        present: &["[^drop]: New drop.", "- [ ] 2.1.1. Task two.[^x]"],
        absent: &["[^drop]: Old."],
        exact_lines: &[],
        ordered: &[("[^x]: First source.", "[^x]: Second source.")],
        definition_counts: &[("^keep", 1), ("^drop", 1), ("^x", 2)],
    },
})]
fn replacing_a_section_preserves_definition_rules(
    workspace: TestResult<Workspace>,
    #[case] case: ReplacementCase<'_>,
) -> TestResult {
    let test_workspace = workspace?;
    let output = replace_case(&test_workspace, &case)?;
    mapsplice::parse_roadmap(&output)?;
    assert_replacement_expectations(&output, &case.expected);
    assert_replacement_order(&output, case.expected.ordered)
}

/// Repeated replacements must not accumulate copies of the same definition.
#[rstest]
fn repeated_replacements_keep_one_definition_for_the_label(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: Original definition.\n",
    ))?;

    for replacement in ["Second definition.", "Third definition."] {
        test_workspace.write_fragment(&format!(
            concat!(
                "### 9.9. Replacement step\n\n",
                "- [ ] 9.9.1. Replacement task.[^1]\n\n",
                "[^1]: {replacement}\n",
            ),
            replacement = replacement
        ))?;
        run_from_args([
            "mapsplice",
            "--in-place",
            "replace",
            test_workspace.target.as_str(),
            "1.1",
            test_workspace.fragment.as_str(),
        ])?;
        let written = test_workspace.dir.read_to_string("target.md")?;
        let definition = format!("[^1]: {replacement}");
        let expectations = ReplacementExpectations {
            present: &[definition.as_str()],
            absent: &[],
            exact_lines: &[],
            ordered: &[],
            definition_counts: &[("^1", 1)],
        };
        assert_replacement_expectations(&written, &expectations);
    }
    let written = test_workspace.dir.read_to_string("target.md")?;
    let expectations = ReplacementExpectations {
        present: &[],
        absent: &["Original definition.", "Second definition."],
        exact_lines: &[],
        ordered: &[],
        definition_counts: &[],
    };
    assert_replacement_expectations(&written, &expectations);
    Ok(())
}
