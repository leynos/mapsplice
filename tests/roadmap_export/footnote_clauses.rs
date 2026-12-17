//! Export behaviour for citation markers inside a `Requires` clause.
//!
//! A dependency clause ends at its last anchor, and markers inside it are
//! content: each must stay visible, a numeric label must not be read as an
//! anchor, a repeated label is two citations, and a literal `[^` in prose must
//! not swallow a real marker that follows it.

use super::*;

/// A citation marker inside a `Requires` clause stays visible while the clause
/// still yields its dependency.
///
/// The clause consumes the anchor, but the reference is content a consumer can
/// match against the source, so dropping it would lose part of the paragraph.
#[rstest]
fn a_citation_inside_a_requires_clause_stays_visible(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires 1.1.1.[^note] See source.\n\n",
        "[^note]: Source.\n\n",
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

    require_equal(
        &step.get("requires"),
        &Some(&serde_json::json!(["1.1.1"])),
        "the clause's dependency",
    )?;
    require_equal(
        &step.get("question"),
        &Some(&serde_json::json!("[^note] See source.")),
        "the citation marker must stay visible ahead of the prose",
    )?;
    Ok(())
}

/// A marker repeated inside and after the clause stays a citation twice.
///
/// The clause recovers its own marker, and the identical marker in the prose is
/// a second citation rather than the same one already recovered, so neither may
/// be dropped.
#[rstest]
fn a_repeated_clause_marker_stays_twice(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires [^note] 1.1.1. See [^note].\n\n",
        "[^note]: Source.\n\n",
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
        "the clause's dependency",
    )?;
    require_equal(
        &step.get("question"),
        &Some(&serde_json::json!("[^note] See [^note].")),
        "both citations must stay visible",
    )?;
    Ok(())
}

/// A numeric marker label is not anchor text.
///
/// `[^1.1.1]` renders as `[^1.1.1]`, whose label looks like an anchor. The
/// clause boundary is decided on the masked rendering, so the marker can be
/// neither read as a dependency nor split, leaving stray brackets behind.
#[rstest]
fn a_numeric_marker_label_is_not_anchor_text(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires [^1.1.1] explanation.\n\n",
        "[^1.1.1]: A numeric citation.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let step = members(&document, "phases")
        .first()
        .and_then(|phase| members(phase, "steps").first())
        .ok_or("the export should contain the step")?;

    require_equal(
        &step.get("question"),
        &Some(&serde_json::json!("[^1.1.1] explanation.")),
        "the numeric citation must stay whole and uncut",
    )?;
    require_equal(
        &step.get("requires"),
        &Some(&serde_json::json!([])),
        "a marker label must not become a dependency",
    )?;
    Ok(())
}

/// A literal `[^` in prose must not swallow a real marker that follows it.
///
/// An escaped opener renders as the two bytes `[^`. A scanner that advanced to
/// the next `]` would consume a real marker's closing bracket and drop the
/// citation; the clause scan must count the real marker regardless.
#[rstest]
fn a_literal_opener_does_not_hide_a_marker(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires \\[^ [^note] 1.1.1. See source.\n\n",
        "[^note]: Source.\n\n",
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

    require_equal(
        &step.get("requires"),
        &Some(&serde_json::json!(["1.1.1"])),
        "the anchor after the literal opener is still a dependency",
    )?;
    require(
        step.get("question")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|question| question.contains("[^note]")),
        "the real marker must stay visible despite the literal opener",
    )?;
    Ok(())
}

/// A whitespace-only literal marker must not be counted as a citation.
///
/// `[^ ]` renders as those four bytes, and it is not a reference. Counting it
/// as a masked marker would shift the marker list, so a real `[^note]` after it
/// would be emitted twice.
#[rstest]
fn a_whitespace_only_literal_is_not_a_marker(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires \\[^ ] 1.1.1. See [^note].\n\n",
        "[^note]: Source.\n\n",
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
        &question.matches("[^note]").count(),
        &1,
        "the real citation must appear exactly once",
    )?;
    Ok(())
}

/// A multi-byte label must not shift the prose boundary.
///
/// `[^é]` is two bytes of label in UTF-8. A masked rendering that changed the
/// byte length would slice the prose at the wrong point and leave part of the
/// clause behind.
#[rstest]
fn a_multibyte_label_keeps_the_prose_intact(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires [^é] 1.1.1. See source.\n\n",
        "[^é]: Source.\n\n",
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

    require_equal(
        &step.get("question"),
        &Some(&serde_json::json!("[^é] See source.")),
        "the citation and the whole clause prose must survive",
    )?;
    Ok(())
}

/// Nine single-byte labels must not lose the ninth citation.
///
/// Sentinels are drawn per reference, so the ninth one used to land on `\t`.
/// `collapse_whitespace` folds a tab away, shortening the masked rendering and
/// shifting every later marker; the ninth citation then vanished. This pins
/// that all nine survive and the clause prose keeps its exact bytes.
#[rstest]
fn nine_citations_keep_every_marker(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires [^a] [^b] [^c] [^d] [^e] [^f] [^g] [^h] [^i] 1.1.1.",
        " See source.\n\n",
        "[^a]: A.\n[^b]: B.\n[^c]: C.\n[^d]: D.\n[^e]: E.\n",
        "[^f]: F.\n[^g]: G.\n[^h]: H.\n[^i]: I.\n\n",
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
        &question,
        &"[^a] [^b] [^c] [^d] [^e] [^f] [^g] [^h] [^i] See source.",
        "every citation and the exact prose must survive",
    )?;
    Ok(())
}

/// Six two-byte labels must not lose the sixth citation.
///
/// The sixth two-byte sentinel used to be `U+0085`, which is Unicode
/// whitespace. It collapsed, shortening the masked rendering and dropping a
/// marker. This pins the two-byte range as well as the one-byte range.
#[rstest]
fn six_multibyte_citations_keep_every_marker(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "Requires [^é] [^è] [^ê] [^ë] [^ç] [^à] 1.1.1.",
        " See source.\n\n",
        "[^é]: A.\n[^è]: B.\n[^ê]: C.\n[^ë]: D.\n[^ç]: E.\n[^à]: F.\n\n",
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
        &question,
        &"[^é] [^è] [^ê] [^ë] [^ç] [^à] See source.",
        "every multi-byte citation and the exact prose must survive",
    )?;
    Ok(())
}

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
