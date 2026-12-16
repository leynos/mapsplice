//! Unit coverage for dependency-reference classification branches.

use proptest::prelude::*;
use rstest::rstest;

use super::{DependencyReferenceClassification, classify_dependency_reference, rewrite_text_value};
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
        ExpectedClassification::Reference(raw) => DependencyReferenceClassification::Reference(
            parse_anchor(raw).expect("test anchor should parse"),
        ),
        ExpectedClassification::InvalidDependencyToken => {
            DependencyReferenceClassification::InvalidDependencyToken
        }
        ExpectedClassification::NotDependencyReference => {
            DependencyReferenceClassification::NotDependencyReference
        }
    };

    assert_eq!(classify_dependency_reference(value, start, end), expected);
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
        classify_dependency_reference(value, start, end),
        DependencyReferenceClassification::NotDependencyReference,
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

fn generated_task_anchor() -> impl Strategy<Value = String> {
    (1_u32..=999, 1_u32..=999, 1_u32..=999)
        .prop_map(|(phase, step, task)| format!("{phase}.{step}.{task}"))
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

    assert_eq!(report.unsupported_range, None);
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

// Property: an external reference is one token, and no anchor is read from
// inside it, whatever its padding, type, or internal references.
mod clause_scan_properties {
    //! Generated checks that external references and anchors stay disjoint.

    use proptest::prelude::*;

    use super::super::{ClauseTokenKind, clause_tokens};

    /// A generated external reference: type, padding, and reference names.
    #[derive(Clone, Debug)]
    struct Generated {
        /// Document type, `RFC` or `ADR`.
        kind: &'static str,
        /// Zero padding width of the document number.
        width: usize,
        /// Internal reference names, each `LETTER`-digits.
        refs: Vec<String>,
    }

    /// Generate an external reference with optional padding and references.
    fn generated() -> impl Strategy<Value = Generated> {
        (
            prop_oneof![Just("RFC"), Just("ADR")],
            1usize..4,
            prop::collection::vec("[A-Z]{1,2}-?[0-9]{1,3}", 0..4),
        )
            .prop_map(|(kind, width, refs)| Generated { kind, width, refs })
    }

    /// Render the generated reference and the clause that contains it.
    fn clause(generated: &Generated, separator: &str) -> (String, String) {
        let number = format!("{:0>width$}", 2, width = generated.width);
        let document = format!("{}-{number}", generated.kind);
        let mut reference = format!("{}{separator}{number}", generated.kind);
        for name in &generated.refs {
            reference.push_str(", ");
            reference.push_str(name);
        }
        (format!("Requires {reference} and 1.1.1."), document)
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

        /// The document number never leaks out as an anchor, and the trailing
        /// roadmap anchor is still found exactly once.
        #[test]
        fn external_references_do_not_yield_anchor_tokens(
            generated in generated(),
            separator in prop_oneof![Just("-"), Just(" ")],
        ) {
            let (value, document) = clause(&generated, separator);
            let tokens = clause_tokens(&value);
            // The whole sequence must be exactly one external token followed by
            // the trailing anchor. Filtering by kind would let a stray
            // `Anchor(None)` through, which export rejects and so must the scan.
            prop_assert_eq!(tokens.len(), 2, "exactly two tokens in {:?}", value);
            let external = tokens
                .first()
                .map(|token| (&token.kind, token.range.clone()));
            match external {
                Some((ClauseTokenKind::External(reference), external_range)) => {
                    prop_assert_eq!(&reference.document, &document, "normalized document");
                    prop_assert_eq!(reference.refs.len(), generated.refs.len(), "ref count");
                    prop_assert_eq!(external_range.start, "Requires ".len(), "external start");
                }
                other => prop_assert!(false, "unexpected first token {other:?}"),
            }
            match tokens.get(1).map(|token| &token.kind) {
                Some(ClauseTokenKind::Anchor(Some(anchor))) => {
                    prop_assert_eq!(anchor.to_string(), "1.1.1".to_owned(), "trailing anchor");
                }
                other => prop_assert!(false, "unexpected second token {other:?}"),
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        .. ProptestConfig::default()
    })]

    #[test]
    fn rewrite_preserves_foreign_and_citation_anchors(
        local_components in (1_u32..=50, 1_u32..=999, 1_u32..=999),
        project_alias in "[A-Za-z][A-Za-z0-9_-]{0,8}",
        foreign_end in generated_task_anchor(),
        citation_kind in prop_oneof![Just("RFC"), Just("ADR")],
        citation_anchor in generated_task_anchor(),
        archive_anchor in generated_task_anchor(),
        local_before_foreign in any::<bool>(),
    ) {
        let (phase, step, task) = local_components;
        let old_anchor = format!("{phase}.{step}.{task}");
        let new_anchor = format!("{}.{step}.{task}", phase + 50);
        let foreign_clause = format!(
            "Depends on {project_alias} {old_anchor} through {foreign_end}"
        );
        let citation = format!("{citation_kind} {citation_anchor}");
        let archive_citation = format!("archive work {archive_anchor}");
        let (local_and_foreign, rewritten_local_and_foreign) = if local_before_foreign {
            (
                format!("{old_anchor} and {foreign_clause}"),
                format!("{new_anchor} and {foreign_clause}"),
            )
        } else {
            (
                format!("{foreign_clause} and local prerequisite {old_anchor}"),
                format!("{foreign_clause} and local prerequisite {new_anchor}"),
            )
        };
        let source = format!(
            "Requires {local_and_foreign} and {citation} and reuses prototype {archive_citation} and local task {old_anchor}."
        );
        let expected = format!(
            "Requires {rewritten_local_and_foreign} and {citation} and reuses prototype {archive_citation} and local task {new_anchor}."
        );
        let old = parse_anchor(&old_anchor)
            .map_err(|error| TestCaseError::fail(format!("generated local anchor should parse: {error}")))?;
        let new = parse_anchor(&new_anchor)
            .map_err(|error| TestCaseError::fail(format!("generated mapped anchor should parse: {error}")))?;
        let mut plan = RenumberPlan::default();
        plan.record_mapping(SourceId::Target, old, new)
            .map_err(|error| TestCaseError::fail(format!("generated anchor mapping should be recorded: {error}")))?;

        let report = rewrite_text_value(&source, SourceId::Target, &plan);

        prop_assert_eq!(
            &report.value,
            &expected,
            "only the two local anchors should change in generated clause {:?}",
            source,
        );
        prop_assert!(
            report.value.contains(&foreign_clause),
            "foreign selector list should remain byte-identical in {:?}",
            source,
        );
        prop_assert!(
            report.value.contains(&citation),
            "{citation_kind} citation should remain byte-identical in {:?}",
            source,
        );
        prop_assert!(
            report.value.contains(&archive_citation),
            "archive-work citation should remain byte-identical in {:?}",
            source,
        );
        prop_assert_eq!(
            report.rewrite_count,
            u64::from(old_anchor != new_anchor) * 2,
            "rewrite count should equal the number of changed local anchors in {:?}",
            source,
        );
        prop_assert!(
            report.unresolved.is_empty(),
            "mapped local anchors should leave no unresolved references in {:?}",
            source,
        );
    }
}
