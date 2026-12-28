//! Unit coverage for dependency-reference classification branches.

use rstest::rstest;

use super::{DependencyReferenceClassification, DependencyText, rewrite_text_value};
use crate::roadmap::{
    model::{RenumberPlan, SourceId},
    parse_anchor,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExpectedClassification {
    Reference(&'static str),
    InvalidDependencyToken,
    NotDependencyReference,
}

#[rstest]
#[case::space_separator("Requires 1.2.3", "1.2.3", ExpectedClassification::Reference("1.2.3"))]
#[case::colon_separator("Requires: 1.2.3", "1.2.3", ExpectedClassification::Reference("1.2.3"))]
#[case::hard_wrapped_separator(
    "Requires\n  1.2.3",
    "1.2.3",
    ExpectedClassification::Reference("1.2.3")
)]
#[case::crlf_wrapped_separator(
    "Requires:\r\n  1.2.3",
    "1.2.3",
    ExpectedClassification::Reference("1.2.3")
)]
#[case::comma_separated(
    "Requires 1.2.3, 2.3.4",
    "2.3.4",
    ExpectedClassification::Reference("2.3.4")
)]
#[case::version_like_zero(
    "Requires 1.4.0",
    "1.4.0",
    ExpectedClassification::InvalidDependencyToken
)]
#[case::valid_unresolved_shape(
    "Requires 99.1.1",
    "99.1.1",
    ExpectedClassification::Reference("99.1.1")
)]
#[case::section_sigil("Requires §1.2", "1.2", ExpectedClassification::NotDependencyReference)]
#[case::dependency_reference_section_sigil_in_nearby_prose(
    "See §2.1. Requires 2.1.1",
    "2.1",
    ExpectedClassification::NotDependencyReference
)]
#[case::outside_dependency_clause("See 1.2", "1.2", ExpectedClassification::NotDependencyReference)]
#[case::sentence_terminated(
    "Requires 1.2. Then 2.3",
    "2.3",
    ExpectedClassification::NotDependencyReference
)]
#[case::dependency_reference_semicolon_terminated(
    "Requires 1.2; Then 2.3",
    "2.3",
    ExpectedClassification::NotDependencyReference
)]
#[case::greedy_four_level(
    "Requires 1.2.17.1",
    "1.2.17.1",
    ExpectedClassification::Reference("1.2.17.1")
)]
#[case::punctuated_document_type(
    "Requires RFC, 1 task-2.1.1",
    "2.1.1",
    ExpectedClassification::Reference("2.1.1")
)]
#[case::hyphenated_prefix(
    "Requires task-2.1.1",
    "2.1.1",
    ExpectedClassification::Reference("2.1.1")
)]
#[case::hyphenated_zero_padded(
    "Requires task-007",
    "007",
    ExpectedClassification::InvalidDependencyToken
)]
fn dependency_reference_classification_handles_candidate_context(
    #[case] value: &str,
    #[case] candidate: &str,
    #[case] expected_case: ExpectedClassification,
) {
    let start = value
        .find(candidate)
        .expect("test candidate should appear in the value");
    let end = start + candidate.len();
    let expected = match expected_case {
        ExpectedClassification::Reference(raw) => DependencyReferenceClassification::Reference {
            anchor: parse_anchor(raw).expect("test anchor should parse"),
            keyword: 0,
        },
        ExpectedClassification::InvalidDependencyToken => {
            DependencyReferenceClassification::InvalidDependencyToken { keyword: 0 }
        }
        ExpectedClassification::NotDependencyReference => {
            DependencyReferenceClassification::NotDependencyReference
        }
    };

    assert_eq!(
        DependencyText::new(value).classify_dependency_reference(start, end),
        expected,
        "classification of {candidate:?} in {value:?} must match its clause context"
    );
}

#[rstest]
#[case::letter_prefix("Requires A1.2", "1.2")]
#[case::letter_suffix("Requires 1.2B", "1.2")]
fn dependency_reference_classification_rejects_alphanumeric_boundaries(
    #[case] value: &str,
    #[case] candidate: &str,
) {
    let start = value
        .find(candidate)
        .expect("test candidate should appear in the value");
    let end = start + candidate.len();

    assert_eq!(
        DependencyText::new(value).classify_dependency_reference(start, end),
        DependencyReferenceClassification::NotDependencyReference,
        "{candidate:?} in {value:?} must remain outside standalone anchor boundaries"
    );
}

#[rstest]
#[case::dependency_reference_rewrites_multiple_moved_references(
    "Requires 2.1.1, 2.1.1.",
    "Requires 1.1.1, 1.1.1.",
    2
)]
#[case::hard_wrapped_requires_rewrites_moved_references(
    "Requires:\r\n  2.1.1,\n  2.1.1.",
    "Requires:\r\n  1.1.1,\n  1.1.1.",
    2
)]
#[case::dependency_reference_preserves_invalid_version_token(
    "Requires 1.4.0.",
    "Requires 1.4.0.",
    0
)]
#[case::dependency_reference_preserves_section_reference("Requires §2.1.", "Requires §2.1.", 0)]
#[case::dependency_reference_preserves_prose_number(
    "Count 27. Requires none.",
    "Count 27. Requires none.",
    0
)]
#[case::external_range(
    "Requires 2.1.1 and depends on Tools 2.1.1 through 2.1.2.",
    "Requires 1.1.1 and depends on Tools 2.1.1 through 2.1.2.",
    1
)]
#[case::capitalized_external_range(
    "Requires 2.1.1 and Depends on Tools 2.1.1 through 2.1.2.",
    "Requires 1.1.1 and Depends on Tools 2.1.1 through 2.1.2.",
    1
)]
#[case::unqualified_depends_on_rewrites_both_local_anchors(
    "Requires 2.1.1 and depends on 2.1.1.",
    "Requires 1.1.1 and depends on 1.1.1.",
    2
)]
#[case::rfc_citation("Requires 2.1.1 and RFC 2.1.1.", "Requires 1.1.1 and RFC 2.1.1.", 1)]
#[case::adr_citation("Requires 2.1.1 and ADR 2.1.1.", "Requires 1.1.1 and ADR 2.1.1.", 1)]
#[case::archive(
    "Requires 2.1.1 and reuses prototype archive work 2.1.1.",
    "Requires 1.1.1 and reuses prototype archive work 2.1.1.",
    1
)]
#[case::archive_followed_by_local_task(
    "Requires 2.1.1 and reuses prototype archive work 2.1.1 and local task 2.1.1.",
    "Requires 1.1.1 and reuses prototype archive work 2.1.1 and local task 1.1.1.",
    2
)]
#[case::external_range_followed_by_local_task(
    "Requires 2.1.1 and depends on Tools 2.1.1 through 2.1.2 and local task 2.1.1.",
    "Requires 1.1.1 and depends on Tools 2.1.1 through 2.1.2 and local task 1.1.1.",
    2
)]
#[case::internal_keyword_before_compact_anchor(
    "Requires RFC-0002 Requires-1,2.1.1.",
    "Requires RFC-0002 Requires-1,1.1.1.",
    1
)]
#[case::plain_internal_keyword_before_compact_anchor(
    "Requires RFC-0002 Requires1,2.1.1.",
    "Requires RFC-0002 Requires1,1.1.1.",
    1
)]
#[case::internal_keyword_before_document_and_anchor(
    "Requires RFC-0002 Requires-1,ADR-003 and 2.1.1.",
    "Requires RFC-0002 Requires-1,ADR-003 and 1.1.1.",
    1
)]
#[case::plain_internal_keyword_before_document_and_anchor(
    "Requires RFC-0002 Requires1,ADR-003 and 2.1.1.",
    "Requires RFC-0002 Requires1,ADR-003 and 1.1.1.",
    1
)]
#[case::internal_keyword_before_dotted_reference(
    "Requires RFC-0002 Requires-2 G-2.1.1 and local task 2.1.1.",
    "Requires RFC-0002 Requires-2 G-2.1.1 and local task 1.1.1.",
    1
)]
#[case::internal_keyword_before_later_clause(
    "Requires RFC-0002 Requires-2 G-2.1.1. Requires 2.1.1.",
    "Requires RFC-0002 Requires-2 G-2.1.1. Requires 1.1.1.",
    1
)]
#[case::dependency_reference_ignores_blocks_clause("Blocks 2.1.1.", "Blocks 2.1.1.", 0)]
fn dependency_reference_text_rewrite_scopes_mapped_references(
    #[case] value: &str,
    #[case] expected: &str,
    #[case] expected_count: u64,
) {
    let mut plan = RenumberPlan::default();
    plan.record_mapping(
        SourceId::Target,
        parse_anchor("2.1.1").expect("old test anchor should parse"),
        parse_anchor("1.1.1").expect("new test anchor should parse"),
    )
    .expect("mapping should be recorded");

    let report = rewrite_text_value(value, SourceId::Target, &plan);

    assert_eq!(
        report.value, expected,
        "only local references should be rewritten"
    );
    assert_eq!(
        report.rewrite_count, expected_count,
        "each rewritten local reference should be counted"
    );
    assert_eq!(
        report.unresolved,
        [],
        "mapped references should leave no unresolved anchors"
    );
}

#[test]
fn dependency_reference_reports_unresolved_valid_reference() {
    let plan = RenumberPlan::default();

    let report = rewrite_text_value("Requires 99.1.1.", SourceId::Target, &plan);

    assert_eq!(report.value, "Requires 99.1.1.");
    assert_eq!(report.rewrite_count, 0);
    assert_eq!(
        report.unresolved,
        [parse_anchor("99.1.1").expect("test anchor should parse")]
    );
}

/// A rewrite must reject an unsupported internal-reference range, matching
/// export, by reporting its location rather than silently editing past it.
#[test]
fn rewrite_reports_an_unsupported_range() {
    let plan = RenumberPlan::default();

    let report = rewrite_text_value("Requires RFC-0002 H4-H5.", SourceId::Target, &plan);

    assert_eq!(
        report.unsupported_range,
        Some(18..23),
        "the range H4-H5 must be reported so the edit can be rejected"
    );
}

/// A rewrite without a range leaves the range field empty.
#[test]
fn rewrite_without_a_range_reports_none() {
    let plan = RenumberPlan::default();

    let report = rewrite_text_value("Requires RFC-0002 G1.", SourceId::Target, &plan);

    assert_eq!(
        report.unsupported_range, None,
        "a single internal reference must not produce an unsupported range"
    );
}

// A range of internal references is reported at the range, not the document,
// so the diagnostic underlines `H4-H5` rather than the `RFC-0002` before it.
mod unsupported_range_span {
    //! The unsupported-range token must cover the range text.

    use rstest::rstest;

    use super::super::{ClauseTokenKind, clause_tokens};

    #[rstest]
    #[case::hyphenated("Requires RFC-0002 H4-H5")]
    #[case::spaced("Requires RFC 0002 H4-H5")]
    fn an_unsupported_range_token_spans_the_range_not_the_document(#[case] value: &str) {
        let tokens = clause_tokens(value);

        let unsupported = tokens
            .iter()
            .find(|token| matches!(token.kind, ClauseTokenKind::UnsupportedRange))
            .unwrap_or_else(|| panic!("the range in {value:?} should yield a token"));
        assert_eq!(
            value.get(unsupported.range.clone()),
            Some("H4-H5"),
            "the token span should select the range text in {value:?}"
        );
    }
}

#[rstest]
#[case::compact("Requires RFC-0002 Requires-1,ADR-003.")]
#[case::plain_compact("Requires RFC-0002 Requires1,ADR-003.")]
#[case::embedded("Requires RFC-0002 PreRequiresGate1,ADR-003.")]
#[case::spaced("Requires RFC-0002 Requires-1, ADR-003.")]
#[case::plain_spaced("Requires RFC-0002 Requires1, ADR-003.")]
fn internal_keyword_does_not_hide_the_next_document(#[case] value: &str) {
    let documents: Vec<_> = super::clause_tokens(value)
        .into_iter()
        .filter_map(|token| match token.kind {
            super::ClauseTokenKind::External(reference) => Some(reference.document),
            _ => None,
        })
        .collect();
    assert_eq!(
        documents,
        ["RFC-0002", "ADR-003"],
        "an internal Requires label must not replace the keyword that owns the next document"
    );
}

#[test]
fn internal_keyword_does_not_export_dotted_citation_as_an_anchor() {
    let value = "Requires RFC-0002 Requires-2 G-2.1.1 and local task 2.1.1.";
    let tokens = super::clause_tokens(value);
    let anchors: Vec<_> = tokens
        .iter()
        .filter_map(|token| match token.kind {
            super::ClauseTokenKind::Anchor(_) => value.get(token.range.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        anchors,
        ["2.1.1"],
        "the shared export scanner must collect only the separate local anchor from {value:?}"
    );
    assert_eq!(
        tokens.last().map(|token| token.range.start),
        value.rfind("2.1.1"),
        "the collected anchor must be the separate local occurrence in {value:?}"
    );
}
