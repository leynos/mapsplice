//! Citation markers whose position depends on sentinel reuse.
//!
//! The clause scanner locates each marker by scanning the masked rendering in
//! document order. These cases pin the two ways that scan can go wrong: a
//! sentinel character reused by a later reference, and a literal character in
//! prose that looks like a sentinel.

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
        "# Roadmap\n\n## 1. Phase\n\n### 1.1. Step\n\nRequires {} 1.1.1. See [^after].\n\n{}\n- [ \
         ] 1.1.1. Task.\n",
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

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let phase = members(&document, "phases")
        .first()
        .ok_or("the export should contain the phase")?;
    let step = members(phase, "steps")
        .first()
        .ok_or("the phase should contain the step")?;
    let question = step
        .get("question")
        .and_then(serde_json::Value::as_str)
        .ok_or("the step should have a question")?;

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

/// A literal sentinel-shaped character in prose must not shift the scan.
///
/// The sentinel table for a two-byte label character used to hold visible
/// punctuation, so a `¡` written in ordinary prose was indistinguishable from
/// a sentinel. The forward scan then locked onto the prose character and
/// duplicated the citation. Sentinels are now control code points that prose
/// cannot contain, so a literal look-alike leaves the scan untouched.
#[rstest]
fn a_literal_sentinel_character_does_not_duplicate_a_citation(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires \u{a1} 1.1.1. See [^\u{e9}].\n\n",
        "[^\u{e9}]: Source.\n\n",
        "- [ ] 1.1.1. Task.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let phase = members(&document, "phases")
        .first()
        .ok_or("the export should contain the phase")?;
    let step = members(phase, "steps")
        .first()
        .ok_or("the phase should contain the step")?;
    let question = step
        .get("question")
        .and_then(serde_json::Value::as_str)
        .ok_or("the step should have a question")?;

    require_equal(
        &question.matches("[^\u{e9}]").count(),
        &1,
        "the citation must appear exactly once despite the literal look-alike",
    )?;
    Ok(())
}
