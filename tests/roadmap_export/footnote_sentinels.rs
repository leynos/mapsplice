//! Citation markers whose position depends on sentinel masking.
//!
//! The clause scanner masks each reference with a sentinel-shaped marker so a
//! label can never be read as an anchor. A marker's clause membership must come
//! from its rendered position, not from searching the masked text for that
//! marker's spelling: these cases pin a sentinel character reused by a later
//! reference, a literal character in prose that looks like a sentinel from the
//! two-byte or the three-byte table, and prose that spells a whole masked
//! marker.

use super::*;

/// A marker after the anchor is excluded even when an earlier one shares a
/// sentinel character.
///
/// The sentinel tables are finite, so reference 24 reuses reference 0's
/// character. Testing "does the prefix contain this sentinel" then admits the
/// later marker, duplicating a citation that belongs in the prose. Position,
/// not presence, must decide.
#[rstest]
fn a_later_marker_sharing_a_sentinel_is_excluded(workspace: TestResult<Workspace>) -> TestResult {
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

/// A literal sentinel-shaped character in prose must not duplicate a citation.
///
/// Each table's first sentinel is written into the clause prose just ahead of
/// the anchor, and the citation that follows in the prose sits after it. A scan
/// that matched a bare sentinel character — rather than the whole masked
/// marker — locks onto the prose character and prints the citation twice.
///
/// Each case is a different table: `U+00A1` is the two-byte look-alike that
/// used to be a real sentinel, and `U+E000` is the three-byte table's first
/// entry, which a document can still contain even though it is private-use.
#[rstest]
#[case::two_byte_look_alike("\u{a1}", "[^\u{e9}]")]
#[case::three_byte_look_alike("\u{e000}", "[^\u{4e00}]")]
fn a_literal_sentinel_does_not_duplicate_a_citation(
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

/// Prose that spells a whole masked marker must not duplicate a citation.
///
/// `[^一]` masks to `[^\u{e000}]`. An escaped `\[^&#xE000;]` in prose renders as
/// the same marker, so a scan that looks for a masked marker's text locks onto
/// the prose before the anchor and prints the trailing citation twice.
/// Positions come from the renderer, so the prose literal is not a candidate at
/// all.
#[rstest]
fn a_literal_whole_masked_marker_does_not_duplicate_a_citation(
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
