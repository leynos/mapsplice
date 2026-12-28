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
        "{\n  \"format_version\": 5,\n  \"unknown\": true\n}\n",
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
#[case::dependency_bullet(concat!(
    "## 1. Planning\n\n### 1.1. Export\n\n",
    "- [ ] 1.1.1. Emit JSON.\n",
    "  - Requires 1.1.2.\n\n",
    "    Success: retain this criterion.\n",
    "- [ ] 1.1.2. Check JSON.\n",
))]
#[case::prose_after_requires_clause(concat!(
    "## 1. Planning\n\n### 1.1. Export\n\n",
    "- [ ] 1.1.1. Emit JSON.\n",
    "  - Requires 1.1.2. Success: retain this criterion.\n",
    "- [ ] 1.1.2. Check JSON.\n",
))]
fn requires_clause_exports_its_success_criterion(
    workspace: TestResult<Workspace>,
    #[case] source: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(source)?;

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

/// Visible HTML and malformed roadmap structures keep failing with their
/// source locations so the export never silently drops meaningful content.
#[derive(Clone, Copy)]
struct InvalidExportCase {
    source: &'static str,
    expected_message: &'static str,
    expected_location: &'static str,
    failure_reason: &'static str,
}

#[rstest]
#[case::phase_element(InvalidExportCase {
    source: concat!(
        "## 1. Phase\n\n",
        "<div>content</div>\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
    ),
    expected_message: "unsupported block",
    expected_location: "line 3, column 1",
    failure_reason: "visible HTML should still fail the export",
})]
#[case::task_body_element(InvalidExportCase {
    source: concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n\n",
        "  <div>content</div>\n",
    ),
    expected_message: "unsupported block",
    expected_location: "line 7, column 3",
    failure_reason: "visible HTML should still fail the export",
})]
#[case::bang_terminated_comment_hides_markup(InvalidExportCase {
    source: concat!(
        "## 1. Phase\n\n",
        "<!-- note --!><div>content</div><!-- tail -->\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
    ),
    expected_message: "unsupported block",
    expected_location: "line 3, column 1",
    failure_reason: "visible HTML should still fail the export",
})]
#[case::unsupported_task_block(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n\n  ```text\n  body\n  ```\n",
    expected_message: "unsupported block in task body",
    expected_location: "line 7, column 3",
    failure_reason: "invalid export structure should fail",
})]
#[case::malformed_requires_anchor(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task. Requires 1.0.1.\n",
    expected_message: "invalid dependency anchor token",
    expected_location: "line 5, column 29",
    failure_reason: "invalid export structure should fail",
})]
#[case::wrapped_requires_anchor(InvalidExportCase {
    source: concat!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n\n",
        "  Requires 1.1.2\n  and 1.0.1.\n\n",
        "- [ ] 1.1.2. Other task.\n",
    ),
    expected_message: "invalid dependency anchor token",
    expected_location: "line 8, column 7",
    failure_reason: "invalid export structure should fail",
})]
#[case::wrapped_malformed_checkbox_detail(InvalidExportCase {
    source: concat!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n",
        "  - [ ] Detail.\n\n",
        "    Requires 1.1.1\n    and 1.0.1.\n",
    ),
    expected_message: "invalid dependency anchor token",
    expected_location: "line 9, column 9",
    failure_reason: "invalid export structure should fail",
})]
#[case::wrapped_malformed_checkbox_detail_crlf(InvalidExportCase {
    source: concat!(
        "## 1. Phase\r\n\r\n### 1.1. Step\r\n\r\n- [ ] 1.1.1. Task.\r\n",
        "  - [ ] Detail.\r\n\r\n",
        "      Requires 1.1.1\r\n      and 1.0.1.\r\n",
    ),
    expected_message: "invalid dependency anchor token",
    expected_location: "line 9, column 11",
    failure_reason: "invalid export structure should fail",
})]
#[case::malformed_numbered_checkbox(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n  - [ ] 1.1.1.0. Malformed detail.\n",
    expected_message: "1.1.1.0. Malformed detail.",
    expected_location: "line 6, column 9",
    failure_reason: "invalid export structure should fail",
})]
#[case::out_of_order_numbered_checkbox(InvalidExportCase {
    source: concat!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n",
        "  - Context.\n",
        "  - [ ] 1.1.1.2. Skipped ordinal.\n",
    ),
    expected_message: "sub-task `1.1.1.2` is not in document order",
    expected_location: "line 7, column 3",
    failure_reason: "invalid export structure should fail",
})]
#[case::formatted_requires_keyword(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task. **Requires** 1.1.1.\n",
    expected_message: "formatted `Requires` keyword",
    expected_location: "line 5, column 20",
    failure_reason: "invalid export structure should fail",
})]
#[case::task_list_without_step(InvalidExportCase {
    source: "## 1. Phase\n\n- [ ] 1.1.1. Task appears too early.\n",
    expected_message: "task list appeared without a current step",
    expected_location: "line 3, column 1",
    failure_reason: "invalid export structure should fail",
})]
#[case::checkbox_beneath_dependency_bullet(InvalidExportCase {
    source: concat!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n",
        "  - Requires 1.1.1.\n",
        "    - [ ] nested checkbox\n",
    ),
    expected_message: "checkbox detail cannot be nested beneath a non-checkbox entry",
    expected_location: "line 7, column 5",
    failure_reason: "invalid export structure should fail",
})]
#[case::trailing(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n\nAfter.\n\n- First\n",
    expected_message: "a phase or step list must follow an empty labelled paragraph",
    expected_location: "line 9, column 1",
    failure_reason: "trailing must fail at the list boundary",
})]
#[case::ordered(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n1. First\n",
    expected_message: "ordered lists are not supported in roadmap entries",
    expected_location: "line 5, column 1",
    failure_reason: "ordered must fail at the list boundary",
})]
#[case::introduced_checkbox(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\nIntro.\n\n- [ ] Task.\n",
    expected_message: "step tasks must be numbered in N.N.N. form, for example 1.1.1.",
    expected_location: "line 7, column 1",
    failure_reason: "introduced_checkbox must fail at the list boundary",
})]
#[case::bold_number(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- [ ] **1.1.1** Task.\n",
    expected_message: "N.N.N. form, for example 1.1.1.",
    expected_location: "line 5, column 1",
    failure_reason: "a bold task number must fail with a plain number example",
})]
#[case::prefixed_number(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- [x] Task 1.1.1: Done.\n",
    expected_message: "N.N.N. form, for example 1.1.1.",
    expected_location: "line 5, column 1",
    failure_reason: "a prefixed task number must fail with a plain number example",
})]
#[case::bare_checkbox(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- [ ] Task.\n",
    expected_message: "step tasks must be numbered in N.N.N. form, for example 1.1.1.",
    expected_location: "line 5, column 1",
    failure_reason: "bare_checkbox must fail at the list boundary",
})]
#[case::comment_before_number(InvalidExportCase {
    source: "## 1. Phase\n\n### 1.1. Step\n\n- <!-- note -->\n  1.1.1. Task.\n",
    expected_message: "numbered tasks require a checkbox",
    expected_location: "line 5, column 1",
    failure_reason: "a leading comment must not hide a missing checkbox",
})]
#[case::task_line_without_checkbox(InvalidExportCase {
    source: concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- 1.1.1. Task without a checkbox.\n",
    ),
    expected_message: "numbered tasks require a checkbox",
    expected_location: "line 5, column 1",
    failure_reason: "a non-checkbox numbered step bullet must fail the export boundary",
})]
fn invalid_exports_fail_with_source_locations(
    workspace: TestResult<Workspace>,
    #[case] case: InvalidExportCase,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(case.source)?;

    let error = run_from_args(["mapsplice", "export", test_workspace.target.as_str()])
        .expect_err(case.failure_reason);
    let diagnostic = error.to_string();

    require_contains(&diagnostic, case.expected_message)?;
    require_contains(&diagnostic, case.expected_location)?;
    Ok(())
}
