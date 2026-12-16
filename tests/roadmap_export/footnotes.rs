//! CLI coverage for GFM footnote references and definitions in the export.

use super::*;

/// The issue #296 reproduction: a cited task title and a definition after the
/// last phase must export, and the citation marker must stay visible.
#[rstest]
fn cited_task_and_trailing_definition_export(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.[^1]\n\n",
        "[^1]: Background reference.\n",
    ))?;

    let exported = export(&test_workspace)?;

    require_contains(&exported, "\"title\": \"Task.[^1]\"")?;
    require(
        !exported.contains("Background reference."),
        "a footnote definition must not become export content",
    )?;
    Ok(())
}

/// A road map whose citation appears in every text position, with definitions
/// in phase, task and sub-task bodies as well as after the final phase, must
/// export without error. The definition text must never leak into the JSON.
#[rstest]
fn citations_are_accepted_in_every_text_position(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Cited phase.[^phase-title]\n\n",
        "Phase prose cites a source.[^phase-prose]\n\n",
        "[^phase-prose]: Definition owned by the phase.\n\n",
        "### 1.1. Cited step.[^step-title]\n\n",
        "Step prose cites a source.[^step-prose]\n\n",
        "[^step-prose]: Definition owned by the step.\n\n",
        "- [ ] 1.1.1. Cited task.[^task-title]\n\n",
        "  Task body cites a source.[^task-body]\n\n",
        "  [^task-body]: Definition owned by the task.\n\n",
        "  - [ ] 1.1.1.1. Cited sub-task.[^sub-title]\n\n",
        "    Sub-task body cites a source.[^sub-body]\n\n",
        "    [^sub-body]: Definition owned by the sub-task.\n\n",
        "[^phase-title]: Phase-title definition.\n\n",
        "[^step-title]: Step-title definition.\n\n",
        "[^task-title]: Task-title definition.\n\n",
        "[^sub-title]: Sub-title definition.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;

    let phase = members(&document, "phases")
        .first()
        .ok_or("the export should contain the cited phase")?;
    let step = members(phase, "steps")
        .first()
        .ok_or("the phase should contain the cited step")?;
    let task = members(step, "tasks")
        .first()
        .ok_or("the step should contain the cited task")?;
    let sub_task = members(task, "details")
        .first()
        .ok_or("the task should contain the cited sub-task")?;

    // Titles and prose cite their own markers, and a skipped definition does
    // not displace the step question.
    require_equal(
        &phase.get("title"),
        &Some(&serde_json::json!("Cited phase.[^phase-title]")),
        "phase title",
    )?;
    require_equal(
        &members(phase, "entries")
            .first()
            .and_then(|e| e.get("value")),
        &Some(&serde_json::json!(
            "Phase prose cites a source.[^phase-prose]"
        )),
        "phase prose",
    )?;
    require_equal(
        &step.get("title"),
        &Some(&serde_json::json!("Cited step.[^step-title]")),
        "step title",
    )?;
    require_equal(
        &step.get("question"),
        &Some(&serde_json::json!(
            "Step prose cites a source.[^step-prose]"
        )),
        "step question",
    )?;
    require_equal(
        &task.get("title"),
        &Some(&serde_json::json!("Cited task.[^task-title]")),
        "task title",
    )?;
    require_equal(
        &sub_task.get("title"),
        &Some(&serde_json::json!("Cited sub-task.[^sub-title]")),
        "sub-task title",
    )?;
    // The body citations are the entries an exporter could silently drop.
    require_equal(
        &members(task, "entries")
            .first()
            .and_then(|e| e.get("value")),
        &Some(&serde_json::json!("Task body cites a source.[^task-body]")),
        "task body",
    )?;
    require_equal(
        &members(sub_task, "entries")
            .first()
            .and_then(|e| e.get("value")),
        &Some(&serde_json::json!(
            "Sub-task body cites a source.[^sub-body]"
        )),
        "sub-task body",
    )?;
    require(
        !exported.contains("Definition owned by") && !exported.contains("-title definition."),
        "no footnote definition may appear in exported entries",
    )?;
    Ok(())
}

/// A footnote reference between two dependency anchors must not split the
/// clause.
///
/// The `markdown` inline sequence breaks a clause around a reference, but the
/// shared scanner groups the reference with its surrounding text, so the
/// anchor after the citation is still captured and neither the reference label
/// nor the definition contributes a dependency.
#[rstest]
fn a_reference_between_dependency_anchors_keeps_the_clause(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task. Requires 1.1.2[^note], 1.1.3.\n",
        "- [ ] 1.1.2. Second.\n",
        "- [ ] 1.1.3. Third.\n\n",
        "[^note]: A note that mentions 7.7.7 in prose.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;

    require_equal(
        task_requires(&document, 0)?,
        &serde_json::json!(["1.1.2", "1.1.3"]),
        "dependencies either side of a citation",
    )?;
    require(
        !exported.contains("7.7.7"),
        "the reference label and definition must not become a dependency",
    )?;
    Ok(())
}

/// A citation followed by prose keeps the anchor before it, and the prose is
/// not read as a dependency.
///
/// The reference splits the inline sequence, so the anchor sits in the run
/// before it. The anchor must still be captured, and a bare word after the
/// citation must stay prose rather than becoming a clause anchor.
#[rstest]
fn a_reference_before_prose_keeps_the_leading_anchor(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task. Requires 1.1.2[^note] and then prose.\n",
        "- [ ] 1.1.2. Second.\n\n",
        "[^note]: A note.\n",
    ))?;

    let document = parse_export(&export(&test_workspace)?)?;

    require_equal(
        task_requires(&document, 0)?,
        &serde_json::json!(["1.1.2"]),
        "the anchor before a citation",
    )?;
    Ok(())
}

/// A definition's own text must not be scanned for dependencies.
///
/// The task's real clause still exports its dependency; the definition's
/// anchor-like tokens and its formatted `Requires` keyword are ignored.
#[rstest]
fn definitions_are_not_scanned_for_dependencies(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.[^1]\n",
        "- [ ] 1.1.2. Consumer.\n",
        "  Requires 1.1.1.[^2]\n\n",
        "[^1]: See 9.9.9 for background.\n",
        "[^2]: Also mentions **Requires** 8.8.8 in prose.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;

    let consumer_requires = task_requires(&document, 1)?;
    require_equal(
        consumer_requires,
        &serde_json::json!(["1.1.1"]),
        "task 1.1.2 dependencies",
    )?;
    let task_requires_empty = task_requires(&document, 0)?;
    require_equal(
        task_requires_empty,
        &serde_json::json!([]),
        "task 1.1.1 dependencies",
    )?;
    require(
        !exported.contains("9.9.9") && !exported.contains("8.8.8"),
        "a definition must not contribute dependency anchors",
    )?;
    Ok(())
}

/// A definition written between two task lists must not stop the second list.
///
/// The definition is citation source, so it neither closes the step nor blocks
/// a later structural list; both lists' tasks belong to the same exported step.
#[rstest]
fn a_definition_between_task_lists_keeps_both_lists(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "[^1]: Source note.\n\n",
        "- [ ] 1.1.2. Task two.[^1]\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;

    require_equal(
        &task_value(&document, 1)?.get("title"),
        &Some(&serde_json::json!("Task two.[^1]")),
        "the second list's task",
    )?;
    require(
        !exported.contains("Source note."),
        "the definition must not become export content",
    )?;
    Ok(())
}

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
