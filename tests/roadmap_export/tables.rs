//! GFM table export coverage for phase and step content (#299).

use super::*;

/// The issue's phase-preamble reproduction: a table before the first step.
const PHASE_PREAMBLE_TABLE: &str = concat!(
    "# Roadmap\n\n",
    "## 1. Phase\n\n",
    "| Item | Note |\n",
    "| ---- | ---- |\n",
    "| A    | B    |\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. Task.\n",
);

/// The issue's trailing reproduction: a table after the last task.
const TRAILING_TABLE: &str = concat!(
    "# Roadmap\n\n",
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. Task.\n\n",
    "The following boundaries remain explicit after this phase.\n\n",
    "| Deferred scope | Reopening evidence |\n",
    "| -------------- | ------------------ |\n",
    "| Zoom           | Real fixtures      |\n",
);

/// Export a fixture and borrow the first phase's exported entries.
fn phase_entries(test_workspace: &Workspace, source: &str) -> TestResult<Vec<serde_json::Value>> {
    test_workspace.write_target(source)?;
    let document: serde_json::Value = serde_json::from_str(&export(test_workspace)?)
        .map_err(|error| format!("the export should be valid JSON: {error}"))?;
    let phase = members(&document, "phases")
        .first()
        .ok_or("the export should contain a phase")?;
    Ok(members(phase, "entries").to_vec())
}

#[rstest]
fn phase_preamble_table_exports_its_cells(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    let entries = phase_entries(&test_workspace, PHASE_PREAMBLE_TABLE)?;
    let entry = entries
        .first()
        .ok_or("the preamble table should export an entry")?;

    require_equal(
        &entry.get("table").cloned(),
        &Some(serde_json::json!({
            "header": ["Item", "Note"],
            "rows": [["A", "B"]],
        })),
        "preamble table payload",
    )?;
    Ok(())
}

#[rstest]
fn trailing_table_exports_after_the_last_task(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TRAILING_TABLE)?;
    let document: serde_json::Value = serde_json::from_str(&export(&test_workspace)?)?;
    let step = members(
        members(&document, "phases")
            .first()
            .ok_or("the export should contain a phase")?,
        "steps",
    )
    .first()
    .ok_or("the export should contain a step")?;
    let entries = members(step, "trailing");
    let table_entry = entries
        .iter()
        .find(|entry| entry.get("table").is_some_and(|table| !table.is_null()))
        .ok_or("the trailing table should export an entry carrying a table")?;

    require_equal(
        &table_entry.get("table").cloned(),
        &Some(serde_json::json!({
            "header": ["Deferred scope", "Reopening evidence"],
            "rows": [["Zoom", "Real fixtures"]],
        })),
        "trailing table payload",
    )?;
    Ok(())
}

#[rstest]
fn a_task_body_table_fails_with_a_list_suggestion(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n\n",
        "  | Item | Note |\n",
        "  | ---- | ---- |\n",
        "  | A    | B    |\n",
    ))?;

    let error = run_from_args(["mapsplice", "export", test_workspace.target.as_str()])
        .expect_err("a task-body table must fail the export");
    let diagnostic = error.to_string();

    require_contains(
        &diagnostic,
        "tables are not supported in task bodies; express the rows as a list",
    )?;
    require_contains(&diagnostic, "line 7, column 3")?;
    Ok(())
}

#[rstest]
fn table_drift_is_reported_against_a_committed_export(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(PHASE_PREAMBLE_TABLE)?;
    let committed = export(&test_workspace)?;
    let export_path = write_committed_export(&test_workspace, &committed)?;

    let changed = PHASE_PREAMBLE_TABLE.replace("| A    | B    |", "| A    | C    |");
    require(changed != PHASE_PREAMBLE_TABLE, "the mutation should apply")?;
    test_workspace.write_target(&changed)?;

    let error = run_from_args([
        "mapsplice",
        "export",
        "--check",
        export_path.as_str(),
        test_workspace.target.as_str(),
    ])
    .expect_err("a changed table cell is semantic drift");

    require_contains(&error.to_string(), "~ phase 1 entry 1 table row 1")?;
    Ok(())
}
