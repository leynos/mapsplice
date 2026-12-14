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
        "## 1. Cited phase.[^1]\n\n",
        "Phase prose cites a source.[^2]\n\n",
        "[^2]: Definition owned by the phase.\n\n",
        "### 1.1. Cited step.[^1]\n\n",
        "Step prose cites a source.[^2]\n\n",
        "[^2]: Definition owned by the step.\n\n",
        "- [ ] 1.1.1. Cited task.[^1]\n\n",
        "  Task body cites a source.[^2]\n\n",
        "  [^2]: Definition owned by the task.\n\n",
        "  - [ ] 1.1.1.1. Cited sub-task.[^1]\n\n",
        "    Sub-task body cites a source.[^2]\n\n",
        "    [^2]: Definition owned by the sub-task.\n\n",
        "[^1]: Definition after the last phase.\n",
    ))?;

    let exported = export(&test_workspace)?;

    require_contains(&exported, "\"title\": \"Cited phase.[^1]\"")?;
    require_contains(&exported, "\"title\": \"Cited step.[^1]\"")?;
    require_contains(&exported, "\"title\": \"Cited task.[^1]\"")?;
    require_contains(&exported, "\"title\": \"Cited sub-task.[^1]\"")?;
    require_contains(&exported, "\"value\": \"Phase prose cites a source.[^2]\"")?;
    // The step's unlabelled paragraph is the question, and the skipped
    // definitions must not have displaced it.
    require_contains(
        &exported,
        "\"question\": \"Step prose cites a source.[^2]\"",
    )?;
    require(
        !exported.contains("Definition owned by"),
        "no footnote definition may appear in exported entries",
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
    let document: serde_json::Value = serde_json::from_str(&exported)
        .map_err(|error| format!("the export should be valid JSON: {error}"))?;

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
