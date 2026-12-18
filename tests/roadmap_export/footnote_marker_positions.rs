//! Citation markers selected by rendered position.
//!
//! The clause scanner blanks each rendered marker to spaces in a boundary copy,
//! but a marker's clause membership must come from its rendered position, not
//! from searching text for marker spelling: these cases pin many in-clause
//! markers, literal characters in prose that resemble marker bookkeeping, and
//! prose that spells a whole footnote marker.

use super::*;

/// A marker after the anchor is excluded even with many markers before it.
///
/// Twenty-four references precede the anchor and one citation follows it in
/// the prose. Testing for marker presence rather than each marker's recorded
/// position admits the later marker, duplicating a citation that belongs in the
/// prose. Position, not presence, must decide.
#[rstest]
fn a_later_marker_after_many_earlier_markers_is_excluded(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    // 24 references before the anchor, then the anchor, then one after it.
    test_workspace.write_target(&format!(
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "Requires {} 1.1.1. See [^after].\n\n",
            "{}\n",
            "- [ ] 1.1.1. Task.\n",
        ),
        (0..24)
            .map(|i| format!("[^r{i}]"))
            .collect::<Vec<_>>()
            .join(" "),
        (0..24)
            .map(|i| format!("[^r{i}]: Note {i}."))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n[^after]: After."
    ))?;

    let question = step_question(&export(&test_workspace)?)?;

    require_equal(
        &question.matches("[^after]").count(),
        &1,
        "the trailing citation must appear exactly once, in the prose",
    )?;
    require_equal(
        &question.matches("[^r0]").count(),
        &1,
        "the in-clause citation must still be present once",
    )?;
    Ok(())
}

/// A literal non-ASCII character in clause prose must not duplicate a citation.
///
/// Each case writes a non-ASCII character into the clause ahead of the anchor,
/// while the citation sits in the prose after it. A scan that mistook a literal
/// character for marker bookkeeping would lock onto it and print the citation
/// twice; only renderer-reported positions select citations.
#[rstest]
#[case::two_byte_character("\u{a1}", "[^\u{e9}]")]
#[case::three_byte_character("\u{e000}", "[^\u{4e00}]")]
fn a_literal_non_ascii_character_does_not_duplicate_a_citation(
    workspace: TestResult<Workspace>,
    #[case] literal: &str,
    #[case] marker: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&format!(
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "Requires {} 1.1.1. See {}.\n\n",
            "{}: Source.\n\n",
            "- [ ] 1.1.1. Task.\n",
        ),
        literal, marker, marker
    ))?;

    let question = step_question(&export(&test_workspace)?)?;

    require_equal(
        &question.matches(marker).count(),
        &1,
        "the citation must appear exactly once despite the literal look-alike",
    )?;
    Ok(())
}

/// Prose that spells a marker-like string must not duplicate a citation.
///
/// An escaped `\[^&#xE000;]` in prose renders as `[^\u{e000}]`, while the trailing
/// `[^一]` is the only reference. A scan that searched rendered text for marker
/// spelling could match the literal before the anchor and print the trailing
/// citation twice; positions come from the renderer, so the literal is not a
/// candidate at all.
#[rstest]
fn a_literal_marker_spelling_does_not_duplicate_a_citation(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires \\[^&#xE000;] 1.1.1. See [^一].\n\n",
        "[^一]: Source.\n\n",
        "- [ ] 1.1.1. Task.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let step = members(&document, "phases")
        .first()
        .and_then(|phase| members(phase, "steps").first())
        .ok_or("the export should contain the step")?;

    require_equal(
        &step.get("requires"),
        &Some(&serde_json::json!(["1.1.1"])),
        "the anchor must still be exported as a dependency",
    )?;
    require_equal(
        &step.get("question"),
        &Some(&serde_json::json!("See [^一].")),
        "the prose keeps its literal and the trailing citation appears once",
    )?;
    Ok(())
}

/// Return the exported question of the first step.
fn step_question(exported: &str) -> TestResult<String> {
    let document = parse_export(exported)?;
    members(&document, "phases")
        .first()
        .and_then(|phase| members(phase, "steps").first())
        .and_then(|step| step.get("question"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "the step should have a question".into())
}
