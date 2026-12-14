//! Invalid export and source-location integration coverage.

use super::*;

#[rstest]
fn invalid_committed_export_preserves_json_location(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(BASIC_ROADMAP)?;
    let export_path = write_committed_export(
        &test_workspace,
        "{\n  \"format_version\": 3,\n  \"unknown\": true\n}\n",
    )?;

    let error = run_from_args([
        "mapsplice",
        "export",
        "--check",
        export_path.as_str(),
        test_workspace.target.as_str(),
    ])
    .expect_err("schema-invalid JSON should be rejected");

    let diagnostic = error.to_string();
    require_contains(&diagnostic, "invalid export")?;
    require_contains(&diagnostic, "line 3 column")?;
    Ok(())
}

#[rstest]
fn invalid_committed_checkbox_state_is_rejected(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(BASIC_ROADMAP)?;
    let canonical = export(&test_workspace)?;
    let invalid = canonical.replace("\"state\": \"open\"", "\"state\": \"pending\"");
    require(canonical != invalid, "the state mutation should apply")?;
    let export_path = write_committed_export(&test_workspace, &invalid)?;

    let error = run_from_args([
        "mapsplice",
        "export",
        "--check",
        export_path.as_str(),
        test_workspace.target.as_str(),
    ])
    .expect_err("schema-invalid checkbox states must be rejected");

    let diagnostic = error.to_string();
    require_contains(&diagnostic, "invalid export")?;
    require_contains(&diagnostic, "line ")?;
    Ok(())
}

#[rstest]
fn export_ignores_in_place_even_for_a_direct_request(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(BASIC_ROADMAP)?;
    let original_target = test_workspace.dir.read_to_string("target.md")?;

    let outcome = run_request(CliRequest {
        global: GlobalOptions { in_place: true },
        target: test_workspace.target.clone(),
        command: CommandKind::Export {
            format: ExportFormat::Json,
            check: None,
        },
    })?;

    require(outcome.stdout.is_some(), "export should write to stdout")?;
    require_equal(&outcome.written_path, &None, "export written path")?;
    require_equal(
        &test_workspace.dir.read_to_string("target.md")?,
        &original_target,
        "preserved target",
    )?;
    Ok(())
}

#[rstest]
fn dependency_bullet_exports_its_supported_children(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "- [ ] 1.1.1. Emit JSON.\n",
        "  - Requires 1.1.2.\n\n",
        "    Success: retain this criterion.\n",
        "- [ ] 1.1.2. Check JSON.\n",
    ))?;

    let exported = export(&test_workspace)?;

    require_contains(&exported, "\"key\": \"Success\"")?;
    require_contains(&exported, "\"value\": \"retain this criterion.\"")?;
    Ok(())
}

#[rstest]
fn prose_after_a_requires_clause_is_exported(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "- [ ] 1.1.1. Emit JSON.\n",
        "  - Requires 1.1.2. Success: retain this criterion.\n",
        "- [ ] 1.1.2. Check JSON.\n",
    ))?;

    let exported = export(&test_workspace)?;

    require_contains(&exported, "\"key\": \"Success\"")?;
    require_contains(&exported, "\"value\": \"retain this criterion.\"")?;
    Ok(())
}

/// HTML comments render nothing, so the export skips them wherever block
/// content is allowed, exactly as it already skips a thematic break. Tooling
/// directives such as `markdownlint-disable-next-line` and section markers such
/// as `roadmap:end` therefore stop being export errors.
#[rstest]
#[case::phase_comment(
    concat!(
        "## 1. Phase\n\n",
        "<!-- markdownlint-disable-next-line MD013 -->\n",
        "Phase introduction.\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
    ),
    &["Phase introduction."]
)]
#[case::step_comment_before_question(
    concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "<!-- roadmap:start -->\n\n",
        "What problem does it solve?\n\n",
        "- [ ] 1.1.1. Task.\n",
    ),
    &["What problem does it solve?"]
)]
#[case::phase_trailing_comment(
    concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n\n",
        "<!-- roadmap:end -->\n",
    ),
    &["Task."]
)]
#[case::task_body_comment(
    concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task. See\n",
        "  <!-- markdownlint-disable-next-line MD013 -->\n",
        "  [design](docs/design.md).\n",
    ),
    &["[design](docs/design.md)."]
)]
#[case::checkbox_detail_comment(
    concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - [ ] Detail.\n\n",
        "    <!-- roadmap:end -->\n\n",
        "    Detail paragraph.\n",
    ),
    &["Detail paragraph."]
)]
#[case::nested_entry_comment(
    concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - Requires 1.1.1.\n\n",
        "    <!-- roadmap:end -->\n\n",
        "    Success: keep this.\n",
    ),
    &["\"key\": \"Success\"", "\"value\": \"keep this.\""]
)]
fn comment_only_html_blocks_export_without_a_value(
    workspace: TestResult<Workspace>,
    #[case] source: &str,
    #[case] surviving: &[&str],
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(source)?;

    let exported = export(&test_workspace)?;

    require(
        !exported.contains("markdownlint") && !exported.contains("roadmap:"),
        format!("comments must contribute no JSON value: {exported}"),
    )?;
    let document: serde_json::Value = serde_json::from_str(&exported)
        .map_err(|error| format!("the export should be valid JSON: {error}"))?;
    require(
        !members(&document, "phases").is_empty(),
        "the roadmap structure should still export",
    )?;
    // A block skipped as invisible must not drag its neighbour out with it.
    for expected in surviving {
        require_contains(&exported, expected)?;
    }
    Ok(())
}

/// Visible HTML keeps failing with its source location so no rendered content
/// is silently dropped from the export.
#[rstest]
#[case::phase_element(
    concat!(
        "## 1. Phase\n\n",
        "<div>content</div>\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
    ),
    "line 3, column 1"
)]
#[case::task_body_element(
    concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n\n",
        "  <div>content</div>\n",
    ),
    "line 7, column 3"
)]
#[case::bang_terminated_comment_hides_markup(
    concat!(
        "## 1. Phase\n\n",
        "<!-- note --!><div>content</div><!-- tail -->\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
    ),
    "line 3, column 1"
)]
fn visible_html_still_fails_with_a_source_location(
    workspace: TestResult<Workspace>,
    #[case] source: &str,
    #[case] expected_location: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(source)?;

    let error = run_from_args(["mapsplice", "export", test_workspace.target.as_str()])
        .expect_err("visible HTML should still fail the export");
    let diagnostic = error.to_string();

    require_contains(&diagnostic, "unsupported block")?;
    require_contains(&diagnostic, expected_location)?;
    Ok(())
}

#[rstest]
#[case::unsupported_task_block(
    "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n\n  ```text\n  body\n  ```\n",
    "unsupported block in task body",
    "line 7, column 3"
)]
#[case::malformed_requires_anchor(
    "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task. Requires 1.0.1.\n",
    "invalid dependency anchor token",
    "line 5, column 29"
)]
#[case::wrapped_requires_anchor(
    concat!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n\n",
        "  Requires 1.1.2\n  and 1.0.1.\n\n",
        "- [ ] 1.1.2. Other task.\n",
    ),
    "invalid dependency anchor token",
    "line 8, column 7"
)]
#[case::wrapped_malformed_checkbox_detail(
    concat!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n",
        "  - [ ] Detail.\n\n",
        "    Requires 1.1.1\n    and 1.0.1.\n",
    ),
    "invalid dependency anchor token",
    "line 9, column 9"
)]
#[case::wrapped_malformed_checkbox_detail_crlf(
    concat!(
        "## 1. Phase\r\n\r\n### 1.1. Step\r\n\r\n- [ ] 1.1.1. Task.\r\n",
        "  - [ ] Detail.\r\n\r\n",
        "      Requires 1.1.1\r\n      and 1.0.1.\r\n",
    ),
    "invalid dependency anchor token",
    "line 9, column 11"
)]
#[case::malformed_numbered_checkbox(
    "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n  - [ ] 1.1.1.0. Malformed detail.\n",
    "1.1.1.0. Malformed detail.",
    "line 6, column 9"
)]
#[case::out_of_order_numbered_checkbox(
    concat!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n",
        "  - Context.\n",
        "  - [ ] 1.1.1.2. Skipped ordinal.\n",
    ),
    "sub-task `1.1.1.2` is not in document order",
    "line 7, column 3"
)]
#[case::formatted_requires_keyword(
    "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task. **Requires** 1.1.1.\n",
    "formatted `Requires` keyword",
    "line 5, column 20"
)]
#[case::task_list_without_step(
    "## 1. Phase\n\n- [ ] 1.1.1. Task appears too early.\n",
    "task list appeared without a current step",
    "line 3, column 1"
)]
#[case::checkbox_beneath_dependency_bullet(
    concat!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n",
        "  - Requires 1.1.1.\n",
        "    - [ ] nested checkbox\n",
    ),
    "checkbox detail cannot be nested beneath a non-checkbox entry",
    "line 7, column 5"
)]
fn malformed_or_unsupported_exports_fail_with_source_locations(
    workspace: TestResult<Workspace>,
    #[case] source: &str,
    #[case] expected_message: &str,
    #[case] expected_location: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(source)?;

    let error = run_from_args(["mapsplice", "export", test_workspace.target.as_str()])
        .expect_err("invalid export structure should fail");
    let diagnostic = error.to_string();

    require_contains(&diagnostic, expected_message)?;
    require_contains(&diagnostic, expected_location)?;
    Ok(())
}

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

#[rstest]
fn a_task_line_without_a_checkbox_fails_the_export(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- 1.1.1. Task without a checkbox.\n",
    ))?;

    let error = run_from_args(["mapsplice", "export", test_workspace.target.as_str()])
        .expect_err("a non-checkbox numbered step bullet must fail the export boundary");
    let diagnostic = error.to_string();

    require_contains(
        &diagnostic,
        "a phase or step list must follow an empty labelled paragraph",
    )?;
    require_contains(&diagnostic, "line 5, column 1")?;
    Ok(())
}
