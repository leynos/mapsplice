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
