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

/// A footnote reference immediately after an external document number must not
/// be read as a second document. The collector treats a footnote as whitespace,
/// so classification must agree: `RFC-0002[^RFC-0003]` records only `RFC-0002`
/// and leaves no stray `].` prose.
#[rstest]
fn footnote_after_external_number_is_not_a_second_document(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - Requires RFC-0002[^note].\n\n",
        "[^note]: A note mentioning RFC-0003.\n",
    ))?;

    let exported = export(&test_workspace)?;

    require(
        !exported.contains("\"] .\"") && !exported.contains("\"].\""),
        "a footnote must not leave stray prose after the external reference",
    )?;
    let external = task_value(&parse_export(&exported)?, 0)?
        .get("design_document_requires")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    require_equal(
        &external,
        &serde_json::json!([{ "document": "RFC-0002", "refs": [] }]),
        "only the real document should be recorded",
    )?;
    Ok(())
}

/// A footnote must not split the clause it sits in. The collector folds a
/// reference into the surrounding run as one space, so `Requires 1.1.2[^note],
/// 1.1.3.` is a single group: masking the citation must not strand the second
/// anchor as prose.
#[rstest]
fn footnote_does_not_split_the_clause(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - Requires 1.1.2[^note], 1.1.3.\n\n",
        "- [ ] 1.1.2. First dependency.\n\n",
        "- [ ] 1.1.3. Second dependency.\n\n",
        "[^note]: A note.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let task = task_value(&document, 0)?;

    let requires = task.get("requires").cloned().unwrap_or_default();
    require_equal(
        &requires,
        &serde_json::json!(["1.1.2", "1.1.3"]),
        "an anchor after a citation must stay a dependency, not become prose",
    )?;
    let entries = task
        .get("entries")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    require(
        entries.is_empty(),
        "a citation inside a clause must not leave recovered prose",
    )?;
    Ok(())
}

/// The reported case: a citation that trails a real document must keep its
/// marker as visible prose while its label is never read as a second document.
/// `Requires RFC-0002[^RFC-0003].` records one document and exports the marker
/// in the recovered prose, reading no `RFC-0003` out of the citation.
#[rstest]
fn footnote_label_after_a_document_is_not_a_second_document(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - Requires RFC-0002[^RFC-0003].\n\n",
        "[^RFC-0003]: A citation naming another document.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let task = task_value(&document, 0)?;

    let external = task
        .get("design_document_requires")
        .cloned()
        .unwrap_or_default();
    require_equal(
        &external,
        &serde_json::json!([{ "document": "RFC-0002", "refs": [] }]),
        "only the real document should be recorded, not the citation label",
    )?;
    require_contains(&exported, "[^RFC-0003]")?;
    Ok(())
}

/// A citation between a document and its reference list must not strand the
/// reference as prose. The collector substitutes whitespace for the footnote,
/// so `Requires RFC-0002[^note] G1.` is the reference `RFC-0002` with reference
/// `G1`; classification must read the same, recording `G1` and leaving no
/// `[^note] G1.` prose behind.
#[rstest]
fn footnote_does_not_strand_a_reference_list(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - Requires RFC-0002[^note] G1, G2.\n\n",
        "[^note]: A note.\n",
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let task = task_value(&document, 0)?;

    let external = task
        .get("design_document_requires")
        .cloned()
        .unwrap_or_default();
    require_equal(
        &external,
        &serde_json::json!([{ "document": "RFC-0002", "refs": ["G1", "G2"] }]),
        "a reference list across a citation must stay with its document",
    )?;
    let entries = task
        .get("entries")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    require(
        entries.is_empty(),
        "a citation inside a clause must not leave its reference list as prose",
    )?;
    Ok(())
}
