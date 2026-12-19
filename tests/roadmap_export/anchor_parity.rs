//! Anchor-scanning parity regressions at the export boundary.
//!
//! The pre-change scanner starts an anchor candidate after any non-alphanumeric
//! byte, including a hyphen. External-citation protection must not narrow that
//! boundary for ordinary clauses such as `Requires task-2.1.1.`, and malformed
//! tokens such as `task-007` must still fail the base validation. Where a word
//! prefix sits inside a document reference context, documentary context takes
//! precedence as pinned below.

use super::*;

/// A hyphenated word prefix does not hide the roadmap anchor after it.
#[rstest]
fn a_hyphenated_prefix_does_not_hide_a_roadmap_anchor(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n\n",
        "## 2. Phase two\n\n",
        "### 2.1. Step two\n\n",
        "- [ ] 2.1.1. Prerequisite task.\n",
        "- [ ] 2.1.2. Consumer task.\n",
        "  - Requires task-2.1.1.\n",
    ))?;

    let exported = serde_json::from_str::<serde_json::Value>(&export(&test_workspace)?)?;
    let task = exported
        .pointer("/phases/1/steps/0/tasks/1")
        .ok_or("the consumer task should exist in the second step")?;
    require_equal(
        &task.get("requires"),
        &Some(&serde_json::json!(["2.1.1"])),
        "the anchor after a hyphenated prefix should export",
    )?;
    require_equal(
        &task.get("design_document_requires"),
        &Some(&serde_json::json!([])),
        "ordinary clause text is not an external design document",
    )
}

/// A zero-padded token after a hyphen keeps the base validation failure.
#[rstest]
fn a_hyphenated_zero_padded_token_still_fails(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task. Requires task-007.\n",
    ))?;

    let error = export(&test_workspace).expect_err("task-007 must remain malformed");
    let diagnostic = error.to_string();

    require_contains(&diagnostic, "invalid dependency anchor token")?;
    require_contains(&diagnostic, "line 5")?;
    Ok(())
}

/// Documentary context wins over a word-prefixed anchor connected to a document.
#[rstest]
#[case::compact_comma("  - Requires RFC-0002,task-1.1.1.\n", "task-1.1.1.")]
#[case::whitespace("  - Requires RFC-0002 task-1.1.1.\n", "task-1.1.1.")]
#[case::connector("  - Requires RFC-0002 and task-1.1.1.\n", "and task-1.1.1.")]
fn documentary_context_takes_precedence_over_a_word_prefixed_anchor(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
    #[case] expected_prose: &str,
) -> TestResult {
    let test_workspace = workspace?;
    let source = format!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. First.\n- [ ] 1.1.2. Second.\n{clause}"
    );
    test_workspace.write_target(&source)?;
    let exported = serde_json::from_str::<serde_json::Value>(&export(&test_workspace)?)?;
    let task = task_value(&exported, 1)?;

    require_equal(
        &task.get("requires"),
        &Some(&serde_json::json!([])),
        "documentary context should take precedence over the word prefix",
    )?;
    require_equal(
        &task.get("design_document_requires"),
        &Some(&serde_json::json!([{ "document": "RFC-0002", "refs": [] }])),
        "only the complete document should export",
    )?;
    require_equal(
        &task.pointer("/entries/0/value"),
        &Some(&serde_json::json!(expected_prose)),
        "the mixed-clause prose should survive",
    )
}

/// A comma after the document word ends the cue, so the anchor after it still
/// exports and the word does not become a document requirement.
#[rstest]
#[case::rfc("  - Requires RFC, 2.1.1.\n")]
#[case::adr("  - Requires ADR, 2.1.1.\n")]
fn a_comma_separated_word_keeps_the_following_anchor(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&format!(
        concat!(
            "## 1. Phase one\n\n",
            "### 1.1. Step one\n\n",
            "- [ ] 1.1.1. First task.\n\n",
            "## 2. Phase two\n\n",
            "### 2.1. Step two\n\n",
            "- [ ] 2.1.1. Prerequisite task.\n",
            "- [ ] 2.1.2. Consumer task.\n",
            "{}",
        ),
        clause
    ))?;
    let exported = serde_json::from_str::<serde_json::Value>(&export(&test_workspace)?)?;
    let task = exported
        .pointer("/phases/1/steps/0/tasks/1")
        .ok_or("the consumer task should exist in the second step")?;

    require_equal(
        &task.get("requires"),
        &Some(&serde_json::json!(["2.1.1"])),
        "the anchor after a comma-separated word should export",
    )?;
    require_equal(
        &task.get("design_document_requires"),
        &Some(&serde_json::json!([])),
        "a comma-separated word is not a design document",
    )
}

/// A comma after the document word must not hide zero-padded validation.
#[rstest]
#[case::rfc("Requires RFC, 007.")]
#[case::adr("Requires ADR, 007.")]
fn a_comma_separated_word_still_rejects_a_zero_padded_anchor(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&format!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task. {clause}\n"
    ))?;

    let error = export(&test_workspace).expect_err("a zero-padded anchor is malformed");
    let diagnostic = error.to_string();

    require_contains(&diagnostic, "invalid dependency anchor token")?;
    require_contains(&diagnostic, "line 5")?;
    Ok(())
}

/// A spaced-hyphen dotted RFC or ADR citation stays prose rather than an
/// anchor or a document prefix, including when it is parenthesized.
#[rstest]
#[case::rfc("  - Requires 1.1.1 and RFC -1.1.3.\n", "and RFC -1.1.3.")]
#[case::adr("  - Requires 1.1.1 and ADR -1.1.4.\n", "and ADR -1.1.4.")]
#[case::parenthesized_rfc("  - Requires 1.1.1 and (RFC -1.1.3).\n", "and (RFC -1.1.3).")]
#[case::parenthesized_adr("  - Requires 1.1.1 and (ADR -1.1.4).\n", "and (ADR -1.1.4).")]
fn a_spaced_hyphen_dotted_citation_is_not_exported_as_an_anchor(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
    #[case] expected_prose: &str,
) -> TestResult {
    let test_workspace = workspace?;
    let source = format!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. First.\n- [ ] 1.1.2. Second.\n{clause}"
    );
    test_workspace.write_target(&source)?;
    let exported = serde_json::from_str::<serde_json::Value>(&export(&test_workspace)?)?;
    let task = task_value(&exported, 1)?;

    require_equal(
        &task.get("requires"),
        &Some(&serde_json::json!(["1.1.1"])),
        "a spaced-hyphen citation must not become a local prerequisite",
    )?;
    require_equal(
        &task.get("design_document_requires"),
        &Some(&serde_json::json!([])),
        "a dotted citation must not export as a document prefix",
    )?;
    require_equal(
        &task.pointer("/entries/0/value"),
        &Some(&serde_json::json!(expected_prose)),
        "the dotted citation should remain in recovered prose",
    )
}
