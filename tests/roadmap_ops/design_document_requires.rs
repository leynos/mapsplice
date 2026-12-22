//! Rewriting preserves external design-document references byte for byte.
//!
//! An external reference never resolves against the roadmap, so a renumbering
//! edit must move the anchors around it while leaving the document and its
//! internal references exactly as written. These cases drive the real CLI, so
//! they exercise the shared scanner through both the rewrite and the render
//! paths.

use mapsplice::{MapspliceError, RoadmapError, run_from_args};
use rstest::rstest;

use super::{
    assert_contains,
    assert_equal,
    support::{TestResult, Workspace, workspace},
};

/// A target with a prerequisite phase and a consumer that mixes an external
/// reference with a roadmap anchor.
const TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n\n",
    "## 2. Phase two\n\n",
    "### 2.1. Step two\n\n",
    "- [ ] 2.1.1. Consumer. Requires 2.1.1 and RFC-0002 G1, G-2.\n",
);

#[rstest]
#[serial_test::serial(observability_metrics)]
fn delete_preserves_an_external_reference_while_renumbering_anchors(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TARGET)?;

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(
        &stdout,
        "- [ ] 1.1.1. Consumer. Requires 1.1.1 and RFC-0002 G1, G-2.",
    );
    Ok(())
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn insert_preserves_an_external_reference_while_renumbering_anchors(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n",
        "- [ ] 1.1.2. Consumer. Requires 1.1.1 and ADR-007.\n",
    ))?;
    test_workspace.write_fragment("- [ ] 9.9.9. Inserted task.\n")?;

    let outcome = run_from_args([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])
    .expect("insert command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    // The inserted task takes 1.1.2, so the consumer moves to 1.1.3 and its
    // anchor follows, while the ADR reference is untouched.
    assert_contains(
        &stdout,
        "- [ ] 1.1.3. Consumer. Requires 1.1.2 and ADR-007.",
    );
    Ok(())
}

/// Deleting a phase preserves document spellings and dotted citations while
/// renumbering local anchors, including anchors after punctuation.
#[rstest]
#[case::citation_spaced(
    "Requires 2.1.1 and RFC 2.1.1 and ADR 2.1.1.",
    "Requires 1.1.1 and RFC 2.1.1 and ADR 2.1.1."
)]
#[case::citation_hyphenated(
    "Requires 2.1.1 and RFC-2.1.1 and ADR-2.1.1.",
    "Requires 1.1.1 and RFC-2.1.1 and ADR-2.1.1."
)]
#[case::citation_spaced_hyphen(
    "Requires 2.1.1 and RFC -2.1.1 and ADR -2.1.1.",
    "Requires 1.1.1 and RFC -2.1.1 and ADR -2.1.1."
)]
#[case::citation_parenthesized_spaced(
    "Requires 2.1.1 and (RFC 2.1.1) and (ADR 2.1.1).",
    "Requires 1.1.1 and \\(RFC 2.1.1\\) and \\(ADR 2.1.1\\)."
)]
#[case::citation_parenthesized_hyphenated(
    "Requires 2.1.1 and (RFC-2.1.1) and (ADR-2.1.1).",
    "Requires 1.1.1 and \\(RFC-2.1.1\\) and \\(ADR-2.1.1\\)."
)]
#[case::citation_parenthesized_spaced_hyphen(
    "Requires 2.1.1 and (RFC -2.1.1) and (ADR -2.1.1).",
    "Requires 1.1.1 and \\(RFC -2.1.1\\) and \\(ADR -2.1.1\\)."
)]
#[case::plain(
    "Requires 2.1.1 and RFC-0002 G1.2.",
    "Requires 1.1.1 and RFC-0002 G1.2."
)]
#[case::hyphenated(
    "Requires 2.1.1 and RFC-0002 G-2.1.1.",
    "Requires 1.1.1 and RFC-0002 G-2.1.1."
)]
#[case::hyphenated_compact_comma(
    "Requires 2.1.1 and RFC-0002 G1,G-2.1.1.",
    "Requires 1.1.1 and RFC-0002 G1,G-2.1.1."
)]
#[case::mixed_word_prefix_compact_comma(
    "Requires 2.1.1 and RFC-0002,task-2.1.1.",
    "Requires 1.1.1 and RFC-0002,task-2.1.1."
)]
#[case::spaced_hyphen(
    "Requires 2.1.1 and RFC -0002 G-2.1.1.",
    "Requires 1.1.1 and RFC -0002 G-2.1.1."
)]
#[case::parenthesized(
    "Requires 2.1.1 and (RFC-0002 G-2.1.1).",
    "Requires 1.1.1 and \\(RFC-0002 G-2.1.1\\)."
)]
#[case::keyword_inside_reference(
    "Requires 2.1.1 and RFC-0002 Requires-2 G-2.",
    "Requires 1.1.1 and RFC-0002 Requires-2 G-2."
)]
#[case::wrapped_keyword_inside_reference(
    "Requires 2.1.1 and RFC-0002\\\n  Requires-2 G-2.",
    "Requires 1.1.1 and RFC-0002\\\n  Requires-2 G-2."
)]
#[case::dotted_reference_after_keyword_label(
    "Requires 2.1.1 and RFC-0002 Requires-2 G-2.1.1.",
    "Requires 1.1.1 and RFC-0002 Requires-2 G-2.1.1."
)]
#[case::compact_anchor_after_keyword_reference(
    "Requires RFC-0002 Requires-1,2.1.1.",
    "Requires RFC-0002 Requires-1,1.1.1."
)]
#[case::plain_compact_anchor_after_keyword_reference(
    "Requires RFC-0002 Requires1,2.1.1.",
    "Requires RFC-0002 Requires1,1.1.1."
)]
#[case::wrapped_plain_compact_anchor_after_keyword_reference(
    "Requires RFC-0002\\\n  Requires1,2.1.1.",
    "Requires RFC-0002\\\n  Requires1,1.1.1."
)]
#[case::compact_document_after_keyword_reference(
    "Requires RFC-0002 Requires-1,ADR-003 and 2.1.1.",
    "Requires RFC-0002 Requires-1,ADR-003 and 1.1.1."
)]
#[case::plain_compact_document_after_keyword_reference(
    "Requires RFC-0002 Requires1,ADR-003 and 2.1.1.",
    "Requires RFC-0002 Requires1,ADR-003 and 1.1.1."
)]
#[case::wrapped_plain_compact_document_after_keyword_reference(
    "Requires RFC-0002\\\n  Requires1,ADR-003 and 2.1.1.",
    "Requires RFC-0002\\\n  Requires1,ADR-003 and 1.1.1."
)]
#[case::comma_rfc("Requires RFC, 2.1.1.", "Requires RFC, 1.1.1.")]
#[case::comma_adr("Requires ADR, 2.1.1.", "Requires ADR, 1.1.1.")]
#[case::spaced_document("Requires 2.1.1 and RFC 0002.", "Requires 1.1.1 and RFC 0002.")]
#[case::space_after_reference_hyphen("Requires RFC-0002 G- 2.1.1.", "Requires RFC-0002 G- 1.1.1.")]
#[serial_test::serial(observability_metrics)]
fn delete_preserves_documents_while_renumbering_local_anchors(
    workspace: TestResult<Workspace>,
    #[case] clause: &str,
    #[case] expected: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&format!(
        concat!(
            "# Example\n\n",
            "## 1. Phase one\n\n",
            "### 1.1. Step one\n\n",
            "- [ ] 1.1.1. First task.\n\n",
            "## 2. Phase two\n\n",
            "### 2.1. Step two\n\n",
            "- [ ] 2.1.1. Consumer. {}\n",
        ),
        clause
    ))?;

    let outcome = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])
        .expect("delete command should succeed");
    let stdout = outcome.stdout.unwrap_or_default();

    assert_contains(&stdout, &format!("- [ ] 1.1.1. Consumer. {expected}"));
    Ok(())
}

/// A rewrite rejects an unsupported range with a located diagnostic and leaves
/// an in-place target byte-identical.
#[rstest]
#[case::single_text(
    concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n\n",
        "## 2. Phase two\n\n",
        "### 2.1. Step two\n\n",
        "- [ ] 2.1.1. Consumer. Requires 2.1.1 and RFC-0002 H4-H5.\n",
    ),
    13
)]
#[case::grouped_clause(
    concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n\n",
        "## 2. Phase two\n\n",
        "### 2.1. Step two\n\n",
        "- [ ] 2.1.1. Consumer. Requires 2.1.1 and RFC-0002\\\n",
        "  H4-H5.\n",
    ),
    14
)]
#[serial_test::serial(observability_metrics)]
fn in_place_delete_rejects_an_internal_reference_range(
    workspace: TestResult<Workspace>,
    #[case] target: &str,
    #[case] expected_line: usize,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(target)?;
    let original = test_workspace.read_target()?;

    let error = run_from_args([
        "mapsplice",
        "--in-place",
        "delete",
        test_workspace.target.as_str(),
        "1",
    ])
    .expect_err("an internal reference range must reject the edit");

    let MapspliceError::Roadmap(RoadmapError::InvalidRoadmap { message, location }) = error else {
        return Err(format!("expected a range diagnostic, got {error:?}").into());
    };
    assert_contains(&message, "an internal reference range");
    let Some(reported) = location else {
        return Err("the range rejection should carry a source location".into());
    };
    assert_equal(&reported.line, &expected_line);
    assert_equal(&test_workspace.read_target()?, &original);
    Ok(())
}
