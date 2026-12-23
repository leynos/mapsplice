//! External design-document requirements on the export path.
//!
//! These cases are the reproductions from issue #301. Each one used to fail
//! with `invalid dependency anchor token` because the document number was read
//! as a roadmap anchor. After the change, the anchor list keeps only real
//! anchors and the document moves into `design_document_requires`.

use super::*;

/// Export a roadmap written into the workspace and return the decoded JSON.
fn export_document(test_workspace: &Workspace, source: &str) -> TestResult<serde_json::Value> {
    test_workspace.write_target(source)?;
    let exported = export(test_workspace)?;
    Ok(serde_json::from_str(&exported)?)
}

/// Return the external requirements of task `index` in the first step.
fn task_external(
    document: &serde_json::Value,
    task_index: usize,
) -> TestResult<&serde_json::Value> {
    task_value(document, task_index)?
        .get("design_document_requires")
        .ok_or_else(|| "the requested task should have external requirements".into())
}

/// Return a task's anchor requirements as an owned JSON value.
fn task_anchor_requires(
    document: &serde_json::Value,
    task_index: usize,
) -> TestResult<serde_json::Value> {
    Ok(task_requires(document, task_index)?.clone())
}

/// A roadmap whose second task depends on an anchor and an RFC.
const HYPHENATED_RFC: &str = concat!(
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. First.\n",
    "- [ ] 1.1.2. Second.\n",
    "  - Requires 1.1.1 and RFC-0002 G1.\n",
);

/// A roadmap whose second task names a spaced ADR before a roadmap anchor.
const SPACED_ADR_BEFORE_ANCHOR: &str = concat!(
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. First.\n",
    "- [ ] 1.1.2. Second.\n",
    "  - Requires ADR 007 and 1.1.1.\n",
);

/// A roadmap whose second task names an RFC with several internal references.
const RFC_WITH_REFERENCES: &str = concat!(
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. First.\n",
    "- [ ] 1.1.2. Second.\n",
    "  - Requires RFC 0002 G1, G-2 and 1.1.1.\n",
);

/// A roadmap whose clause names an anchor and an RFC in prose.
const ANCHOR_AND_PROSE_RFC: &str = concat!(
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. First.\n",
    "- [ ] 1.1.2. Second.\n",
    "  - Requires 1.1.1 and the scope foundation from RFC 0002.\n",
);

/// A roadmap whose clause is only prose about an RFC decision.
const PROSE_ONLY_RFC: &str = concat!(
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. Task.\n",
    "  - Requires an explicit RFC 0002 G1 decision to proceed.\n",
);

#[rstest]
#[case::hyphenated_rfc(HYPHENATED_RFC, "RFC-0002", &["G1"])]
#[case::spaced_adr_before_anchor(SPACED_ADR_BEFORE_ANCHOR, "ADR-007", &[])]
#[case::rfc_with_references(RFC_WITH_REFERENCES, "RFC-0002", &["G1", "G-2"])]
#[case::anchor_and_prose_rfc(ANCHOR_AND_PROSE_RFC, "RFC-0002", &[])]
#[case::keyword_inside_reference(
    &HYPHENATED_RFC.replace("G1.", "Requires-2 G-2."),
    "RFC-0002",
    &["Requires-2", "G-2"]
)]
#[case::wrapped_keyword_inside_reference(
    &HYPHENATED_RFC.replace("G1.", "\\\n    Requires-2 G-2."),
    "RFC-0002",
    &["Requires-2", "G-2"]
)]
#[case::compact_anchor_after_keyword_reference(
    &HYPHENATED_RFC.replace("1.1.1 and RFC-0002 G1.", "RFC-0002 Requires-1,1.1.1."),
    "RFC-0002",
    &["Requires-1"]
)]
#[case::plain_compact_anchor_after_keyword_reference(
    &HYPHENATED_RFC.replace("1.1.1 and RFC-0002 G1.", "RFC-0002 Requires1,1.1.1."),
    "RFC-0002",
    &["Requires1"]
)]
#[case::wrapped_plain_compact_anchor_after_keyword_reference(
    &HYPHENATED_RFC.replace("1.1.1 and RFC-0002 G1.", "RFC-0002\\\n    Requires1,1.1.1."),
    "RFC-0002",
    &["Requires1"]
)]
fn external_requirements_export_separately(
    workspace: TestResult<Workspace>,
    #[case] source: &str,
    #[case] document: &str,
    #[case] refs: &[&str],
) -> TestResult {
    let test_workspace = workspace?;
    let exported = export_document(&test_workspace, source)?;

    require_equal(
        &task_anchor_requires(&exported, 1)?,
        &serde_json::json!(["1.1.1"]),
        "anchor requirements",
    )?;
    require_equal(
        task_external(&exported, 1)?,
        &serde_json::json!([{ "document": document, "refs": refs }]),
        "external requirements",
    )?;
    Ok(())
}

/// The prose-only clause carries no roadmap anchors, yet it must still export.
#[rstest]
fn a_clause_naming_only_an_rfc_exports(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    let exported = export_document(&test_workspace, PROSE_ONLY_RFC)?;

    require_equal(
        &task_anchor_requires(&exported, 0)?,
        &serde_json::json!([]),
        "anchor requirements",
    )?;
    require_equal(
        task_external(&exported, 0)?,
        &serde_json::json!([{ "document": "RFC-0002", "refs": ["G1"] }]),
        "external requirements",
    )?;
    Ok(())
}

/// Two documents in one clause each export separately, whatever their spelling.
#[rstest]
#[case::hyphenated_second_document("  - Requires RFC-0002 G1, ADR-003 H2.\n", &["G1"])]
#[case::spaced_second_document("  - Requires RFC 0002 G1, ADR 003 H2.\n", &["G1"])]
#[case::spanning_first_reference("  - Requires RFC-0002\\\n    G1 and ADR-003 H2.\n", &["G1"])]
#[case::spanning_second_reference("  - Requires RFC-0002 G1 and ADR-003\\\n    H2.\n", &["G1"])]
#[case::compact_document_after_keyword_reference("  - Requires RFC-0002 Requires-1,ADR-003 H2.\n", &["Requires-1"])]
#[case::plain_compact_document_after_keyword_reference("  - Requires RFC-0002 Requires1,ADR-003 H2.\n", &["Requires1"])]
#[case::wrapped_plain_compact_document_after_keyword_reference("  - Requires RFC-0002\\\n    Requires1,ADR-003 H2.\n", &["Requires1"])]
fn two_documents_in_one_clause_export_separately(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
    #[case] first_refs: &[&str],
) -> TestResult {
    let test_workspace = workspace?;
    let source = format!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. First.\n- [ ] 1.1.2. Second.\n{clause}"
    );
    let exported = export_document(&test_workspace, &source)?;

    require_equal(
        task_external(&exported, 1)?,
        &serde_json::json!([
            { "document": "RFC-0002", "refs": first_refs },
            { "document": "ADR-003", "refs": ["H2"] },
        ]),
        "each document should export in source order with its own references",
    )?;
    Ok(())
}

/// An external reference split by a hard line break still exports.
#[rstest]
fn a_hard_broken_external_reference_still_exports(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    let exported = export_document(
        &test_workspace,
        concat!(
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. First.\n",
            "- [ ] 1.1.2. Second.\n",
            "  - Requires RFC-0002\\\n",
            "    G1.\n",
        ),
    )?;

    require_equal(
        task_external(&exported, 1)?,
        &serde_json::json!([{ "document": "RFC-0002", "refs": ["G1"] }]),
        "a broken clause should keep its external requirement",
    )?;
    Ok(())
}

/// A bare zero-padded number is still not an anchor, and names no document.
#[rstest]
fn a_bare_zero_padded_number_still_fails(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task. Requires 007.\n",
    ))?;

    let error = export(&test_workspace).expect_err("a bare padded number is malformed");
    let diagnostic = error.to_string();

    require_contains(&diagnostic, "invalid dependency anchor token")?;
    // The diagnostic locates the offending token; asserting the line alone
    // keeps this test independent of the fixture's exact column padding.
    require_contains(&diagnostic, "line 5")?;
    Ok(())
}

/// A section pointer is not a dependency, and its number is not an anchor.
#[rstest]
fn a_section_pointer_to_a_document_is_ignored(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - Requires §RFC-0002 and 1.1.1.\n",
    );
    let exported = export_document(&test_workspace, source)?;

    require_equal(
        &task_anchor_requires(&exported, 0)?,
        &serde_json::json!(["1.1.1"]),
        "only the real anchor should be required",
    )?;
    require_equal(
        task_external(&exported, 0)?,
        &serde_json::json!([]),
        "a section pointer is not an external requirement",
    )?;
    Ok(())
}

/// A dotted RFC or ADR citation is prose, not a document prefix.
///
/// The base exporter already kept `RFC 1.1.3` out of local anchors; the
/// external lexer must also refuse to read `RFC-1` from it, for both the spaced
/// and hyphenated cue spellings.
#[rstest]
#[case::spaced(
    "  - Requires 1.1.1 and RFC 1.1.3 and ADR 1.1.4.\n",
    "and RFC 1.1.3 and ADR 1.1.4."
)]
#[case::hyphenated(
    "  - Requires 1.1.1 and RFC-1.1.3 and ADR-1.1.4.\n",
    "and RFC-1.1.3 and ADR-1.1.4."
)]
#[case::parenthesized_spaced(
    "  - Requires 1.1.1 and (RFC 1.1.3) and (ADR 1.1.4).\n",
    "and (RFC 1.1.3) and (ADR 1.1.4)."
)]
#[case::parenthesized_hyphenated(
    "  - Requires 1.1.1 and (RFC-1.1.3) and (ADR-1.1.4).\n",
    "and (RFC-1.1.3) and (ADR-1.1.4)."
)]
fn a_dotted_citation_is_not_exported_as_a_document_prefix(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
    #[case] expected_prose: &str,
) -> TestResult {
    let test_workspace = workspace?;
    let source = format!(
        concat!(
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. First.\n",
            "- [ ] 1.1.2. Second.\n",
            "{}",
        ),
        clause
    );
    let exported = export_document(&test_workspace, &source)?;

    require_equal(
        &task_anchor_requires(&exported, 1)?,
        &serde_json::json!(["1.1.1"]),
        "citation identifiers must not become local prerequisites",
    )?;
    require_equal(
        task_external(&exported, 1)?,
        &serde_json::json!([]),
        "a dotted citation must not export as a document prefix",
    )?;
    let task = task_value(&exported, 1)?;
    require_equal(
        &task.pointer("/entries/0/value"),
        &Some(&serde_json::json!(expected_prose)),
        "the dotted citation should remain in recovered prose",
    )
}

/// An internal reference must not be consumed as a prefix of a dotted number.
#[rstest]
#[case::plain("  - Requires RFC-0002 G1.2.\n", "G1.2.", serde_json::json!([]))]
#[case::hyphenated("  - Requires RFC-0002 G-1.2.\n", "G-1.2.", serde_json::json!([]))]
#[case::hyphenated_multilevel("  - Requires RFC-0002 G-2.1.1.\n", "G-2.1.1.", serde_json::json!([]))]
#[case::hyphenated_existing_anchor("  - Requires RFC-0002 G-1.1.1.\n", "G-1.1.1.", serde_json::json!([]))]
#[case::spaced_hyphen_multilevel("  - Requires RFC -0002 G-2.1.1.\n", "G-2.1.1.", serde_json::json!([]))]
#[case::spaced_hyphen_existing_anchor("  - Requires RFC -0002 G-1.1.1.\n", "G-1.1.1.", serde_json::json!([]))]
#[case::parenthesized_multilevel("  - Requires (RFC-0002 G-2.1.1).\n", "G-2.1.1).", serde_json::json!([]))]
#[case::parenthesized_existing_anchor("  - Requires (RFC-0002 G-1.1.1).\n", "G-1.1.1).", serde_json::json!([]))]
#[case::compact_multilevel("  - Requires RFC-0002 G1,G-2.1.1.\n", "G-2.1.1.", serde_json::json!(["G1"]))]
#[case::compact_existing_anchor("  - Requires RFC-0002 G1,G-1.1.1.\n", "G-1.1.1.", serde_json::json!(["G1"]))]
fn a_dotted_internal_reference_is_not_exported_as_a_prefix(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
    #[case] expected_prose: &str,
    #[case] complete_refs: serde_json::Value,
) -> TestResult {
    let test_workspace = workspace?;
    let source = format!("## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. First.\n{clause}");
    let exported = export_document(&test_workspace, &source)?;

    require_equal(
        &task_anchor_requires(&exported, 0)?,
        &serde_json::json!([]),
        "a dotted internal reference must not add a local dependency",
    )?;
    require_equal(
        task_external(&exported, 0)?,
        &serde_json::json!([{ "document": "RFC-0002", "refs": complete_refs }]),
        "a dotted internal reference must not export as its prefix",
    )?;
    let task = task_value(&exported, 0)?;
    require_equal(
        &task.pointer("/entries/0/value"),
        &Some(&serde_json::json!(expected_prose)),
        "the dotted reference should remain in recovered prose",
    )
}

/// A range of internal references is rejected with a located message.
#[rstest]
#[case("H4-H5")]
#[case("H4–H5")]
#[case("G1-3")]
#[case("G1–3")]
fn an_internal_reference_range_is_rejected(
    workspace: TestResult<Workspace>,
    #[case] range: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&format!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task. Requires RFC-0002 {range}.\n",
    ))?;

    let error = export(&test_workspace).expect_err("a range is not supported");
    let diagnostic = error.to_string();

    require_contains(&diagnostic, "an internal reference range")?;
    require_contains(&diagnostic, "line 5, column")?;
    Ok(())
}

/// A committed export that still declares version 2 is reported as drift, so
/// the change names the version transition rather than a generic failure.
#[rstest]
fn a_version_two_committed_export_reports_version_drift(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(BASIC_ROADMAP)?;
    let export_path = write_committed_export(
        &test_workspace,
        "{\n  \"format_version\": 2,\n  \"phases\": []\n}\n",
    )?;

    let error = run_from_args([
        "mapsplice",
        "export",
        "--check",
        export_path.as_str(),
        test_workspace.target.as_str(),
    ])
    .expect_err("version 2 is no longer current");

    require_contains(&error.to_string(), "~ format_version: 2 -> 5")?;
    Ok(())
}

#[path = "external_sequences.rs"]
mod sequences;
