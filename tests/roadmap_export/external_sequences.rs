//! Export preserves document-reference identity and first-occurrence order.

use super::*;

/// Repeated documents deduplicate only when their complete reference lists match.
#[rstest]
#[case::distinct_refs(
    "RFC-0002 G1 and RFC-0002 G2",
    serde_json::json!([
        {"document": "RFC-0002", "refs": ["G1"]},
        {"document": "RFC-0002", "refs": ["G2"]},
    ])
)]
#[case::identical_refs(
    "RFC-0002 G1 and RFC-0002 G1",
    serde_json::json!([{"document": "RFC-0002", "refs": ["G1"]}])
)]
#[case::empty_and_nonempty_refs(
    "RFC-0002 and RFC-0002 G1 and RFC-0002",
    serde_json::json!([
        {"document": "RFC-0002", "refs": []},
        {"document": "RFC-0002", "refs": ["G1"]},
    ])
)]
#[case::first_occurrence_order(
    "RFC-0002 G2 and ADR-003 and RFC-0002 G1 and RFC-0002 G2",
    serde_json::json!([
        {"document": "RFC-0002", "refs": ["G2"]},
        {"document": "ADR-003", "refs": []},
        {"document": "RFC-0002", "refs": ["G1"]},
    ])
)]
fn repeated_documents_preserve_reference_lists_and_order(
    workspace: TestResult<Workspace>,
    #[case] references: &str,
    #[case] expected: serde_json::Value,
) -> TestResult {
    let test_workspace = workspace?;
    let source =
        format!("## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task. Requires {references}.\n");
    let document = export_document(&test_workspace, &source)?;
    require_equal(
        task_external(&document, 0)?,
        &expected,
        concat!(
            "only identical document and reference-list pairs should deduplicate ",
            "in first-occurrence order",
        ),
    )?;
    require_equal(
        &task_anchor_requires(&document, 0)?,
        &serde_json::json!([]),
        "document references must not produce local anchors",
    )
}

/// A keyword inside a document label cannot expose a dotted citation as an anchor.
#[rstest]
#[case::local_before_document("1.1.1 and RFC-0002 Requires-2 G-2.1.1")]
#[case::local_after_document("RFC-0002 Requires-2 G-2.1.1 and 1.1.1")]
fn a_keyword_label_keeps_the_following_dotted_reference_documentary(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
) -> TestResult {
    let test_workspace = workspace?;
    let source = format!(
        concat!(
            "## 1. Phase\n\n### 1.1. Step\n\n",
            "- [ ] 1.1.1. First.\n- [ ] 1.1.2. Consumer. Requires {}.\n",
        ),
        clause
    );
    let document = export_document(&test_workspace, &source)?;
    require_equal(
        &task_anchor_requires(&document, 1)?,
        &serde_json::json!(["1.1.1"]),
        "only the separate local anchor should export, excluding the dotted reference",
    )?;
    require_equal(
        task_external(&document, 1)?,
        &serde_json::json!([{"document": "RFC-0002", "refs": ["Requires-2"]}]),
        "the keyword label should stay with its document while the dotted suffix remains prose",
    )
}

/// Only formatting around a complete dependency clause should disappear.
#[rstest]
#[case::nested_emphasis("***Requires ADR-0003.*** Success: keep.")]
#[case::nested_strikethrough("~~**Requires ADR-0003.**~~ Success: keep.")]
#[case::adjacent_label("**Requires ADR-0003**Success: keep.")]
#[case::strong_clause("**Requires ADR-0003.** Success: keep.")]
#[case::emphasized_clause("*Requires ADR-0003.* Success: keep.")]
#[case::split_label("**Requires ADR-0003. Success:** keep.")]
#[case::strong_label("Requires ADR-0003. **Success:** keep.")]
fn formatted_clauses_preserve_the_following_entry(
    workspace: TestResult<Workspace>,
    #[case] tail: &str,
) -> TestResult {
    let test_workspace = workspace?;
    let source = format!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n  - Requires RFC-0002. {tail}\n"
    );
    let document = export_document(&test_workspace, &source)?;
    require_equal(
        task_external(&document, 0)?,
        &serde_json::json!([
            {"document": "RFC-0002", "refs": []},
            {"document": "ADR-0003", "refs": []},
        ]),
        "both design documents should survive clause removal",
    )?;
    let entries = task_value(&document, 0)?
        .get("entries")
        .ok_or("missing entries")?;
    require_equal(
        entries,
        &serde_json::json!([{"key":"Success","value":"keep.","entries":[],"table":null}]),
        "clause delimiters must not obscure the following label",
    )
}

/// Only matching Markdown delimiters can label prose or close retained emphasis.
#[rstest]
#[case::split_literal_close(r"**Requires ADR-0003. Success:\*\*suffix**", "**Success:**suffix**")]
#[case::literal_close(r"**Success:\*\*suffix**", "**Success:**suffix**")]
#[case::opening_strong("**Requires ADR-0003. Keep this bold.**", "**Keep this bold.**")]
#[case::opening_emphasis("Before. *Requires ADR-0003. Keep this.*", "Before. *Keep this.*")]
#[case::retained_emphasis("**Keep this. Requires ADR-0003.**", "**Keep this.**")]
fn retained_prose_respects_formatting(
    workspace: TestResult<Workspace>,
    #[case] tail: &str,
    #[case] expected: &str,
) -> TestResult {
    let test_workspace = workspace?;
    let source = format!(
        "## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n  - Requires RFC-0002. {tail}\n"
    );
    let document = export_document(&test_workspace, &source)?;
    require_equal(
        task_value(&document, 0)?
            .get("entries")
            .ok_or("missing entries")?,
        &serde_json::json!([{"key":null,"value":expected,"entries":[],"table":null}]),
        "the retained paragraph should remain unlabelled with intact formatting",
    )
}
