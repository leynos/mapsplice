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

const CITED_ROADMAP: &str = concat!(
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
);

/// A road map whose citation appears in every text position, with definitions
/// in phase, task and sub-task bodies as well as after the final phase, must
/// export without error. The definition text must never leak into the JSON.
#[rstest]
fn citations_are_accepted_in_every_text_position(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(CITED_ROADMAP)?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;

    require_cited_fields(&document)?;
    require(
        !exported.contains("Definition owned by") && !exported.contains("-title definition."),
        "no footnote definition may appear in exported entries",
    )?;
    Ok(())
}

/// Check the first phase through its first sub-task, including body entries.
fn require_cited_fields(document: &serde_json::Value) -> TestResult {
    let phase = members(document, "phases")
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

    // A skipped definition must not displace the step question or body entries.
    for (node, field, expected) in [
        (phase, "title", "Cited phase.[^phase-title]"),
        (step, "title", "Cited step.[^step-title]"),
        (step, "question", "Step prose cites a source.[^step-prose]"),
        (task, "title", "Cited task.[^task-title]"),
        (sub_task, "title", "Cited sub-task.[^sub-title]"),
    ] {
        require_equal(
            &node.get(field).and_then(serde_json::Value::as_str),
            &Some(expected),
            field,
        )?;
    }
    for (node, expected) in [
        (phase, "Phase prose cites a source.[^phase-prose]"),
        (task, "Task body cites a source.[^task-body]"),
        (sub_task, "Sub-task body cites a source.[^sub-body]"),
    ] {
        let value = members(node, "entries")
            .first()
            .and_then(|entry| entry.get("value"))
            .and_then(serde_json::Value::as_str);
        require_equal(&value, &Some(expected), "first cited entry")?;
    }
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

/// A footnote inside a dependency clause preserves the anchors or document
/// reference list on both sides and exports the citation exactly once.
#[rstest]
#[case::anchors(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - Requires 1.1.2[^note], 1.1.3.\n\n",
        "- [ ] 1.1.2. First dependency.\n\n",
        "- [ ] 1.1.3. Second dependency.\n\n",
        "[^note]: A note.\n",
), "requires", serde_json::json!(["1.1.2", "1.1.3"]))]
#[case::document_refs(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - Requires RFC-0002[^note] G1, G2.\n\n",
        "[^note]: A note.\n",
), "design_document_requires", serde_json::json!([{ "document": "RFC-0002", "refs": ["G1", "G2"] }]))]
fn footnote_keeps_the_dependency_clause_together(
    workspace: TestResult<Workspace>,
    #[case] source: &str,
    #[case] field: &str,
    #[case] expected: serde_json::Value,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(source)?;
    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let task = task_value(&document, 0)?;
    require_equal(
        &task.get(field).cloned().unwrap_or_default(),
        &expected,
        "dependencies across a footnote must stay in the same clause",
    )?;
    let entries = task
        .get("entries")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    require(
        entries.len() == 1
            && entries
                .first()
                .and_then(|entry| entry.get("value"))
                .and_then(serde_json::Value::as_str)
                == Some("[^note]"),
        "only the citation should remain as prose",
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

#[path = "footnote_clauses.rs"]
mod footnote_clauses;
#[path = "footnote_marker_positions.rs"]
mod footnote_marker_positions;
