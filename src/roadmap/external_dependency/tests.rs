//! Exercise qualified-selector grammar and local-versus-foreign context.

use rstest::rstest;

use super::{
    ExternalClauseError,
    ExternalSelector,
    ProjectAlias,
    ReferenceContext,
    is_nonlocal_reference_context,
};

#[rstest]
#[case::hyphenated("OrthoConfig-2")]
#[case::underscored("Tools_1")]
#[case::plain("Tools")]
fn valid_aliases_share_the_ascii_grammar(#[case] alias: &str) {
    assert!(
        ProjectAlias::parse(alias).is_some(),
        "alias `{alias}` should be accepted"
    );
}

#[rstest]
#[case::digit_first("2-ortho")]
#[case::hyphen_first("-ortho")]
#[case::dot("Ortho.2")]
#[case::empty("")]
#[case::non_ascii("Équipe")]
fn invalid_aliases_are_rejected(#[case] alias: &str) {
    assert!(
        ProjectAlias::parse(alias).is_none(),
        "alias `{alias}` should be rejected"
    );
}

#[rstest]
fn complete_clauses_keep_order_and_range_endpoints() {
    let selectors =
        ExternalSelector::parse_clause("and depends on Tools_1 2.1, 3.1 through 3.2, and 4.1.")
            .expect("complete list should parse")
            .expect("complete list should be a dependency clause");
    let [first, range, last]: [ExternalSelector; 3] =
        selectors.try_into().expect("three selectors");
    assert_eq!(
        first.project.into_string(),
        "Tools_1",
        "the project should apply to every selector"
    );
    assert_eq!(
        first.start.to_string(),
        "2.1",
        "the first selector should keep its anchor"
    );
    assert_eq!(
        range.end.map(|anchor| anchor.to_string()),
        Some("3.2".to_owned()),
        "the range should keep its inclusive endpoint"
    );
    assert_eq!(
        last.start.to_string(),
        "4.1",
        "the final selector should keep its order"
    );
    let joined = ExternalSelector::parse_clause("Depends on Tools 5.1 and 5.2.")
        .expect("plain and list should parse")
        .expect("plain and list should be a dependency clause");
    assert_eq!(
        joined.len(),
        2,
        "the conjunction should separate two selectors"
    );
}

#[rstest]
fn a_following_sentence_does_not_extend_the_selector_list() {
    let parsed = ExternalSelector::parse_clause("Depends on Tools 2.1. It must land first.")
        .expect("a complete list followed by prose should parse")
        .expect("the first sentence should be a dependency clause");

    assert_eq!(
        parsed.len(),
        1,
        "only the first sentence should contribute a selector"
    );
    assert_eq!(
        parsed
            .first()
            .expect("one selector should be present")
            .start
            .to_string(),
        "2.1",
        "the selector should retain its anchor"
    );
}

#[rstest]
#[case::letter_segment("depends on Tools 2.x.")]
#[case::missing_range_end("Depends on Tools 2.1 through .")]
#[case::mixed_list("Depends on Tools 2.1, and 3.x.")]
#[case::missing_range_end_without_space("Depends on Tools 11.1 through.")]
#[case::double_full_stop_before_prose("Depends on Tools 2.1.. It must land first.")]
fn malformed_selectors_fail_explicitly(#[case] value: &str) {
    assert!(
        matches!(
            ExternalSelector::parse_clause(value),
            Err(ExternalClauseError::InvalidSelector(_))
        ),
        "malformed selector in `{value}` should be an error"
    );
}

#[rstest]
#[case::digit_first("Depends on 2-ortho 2.1.")]
#[case::hyphen_first("Depends on -ortho 2.1.")]
#[case::dot("Depends on Ortho.Config 2.1.")]
fn malformed_aliases_fail_explicitly(#[case] value: &str) {
    assert!(
        matches!(
            ExternalSelector::parse_clause(value),
            Err(ExternalClauseError::InvalidAlias(_))
        ),
        "malformed project alias in `{value}` should be an error"
    );
}

#[rstest]
#[case::ordinary_prose("Tools 2.1.")]
#[case::numeric_local("Depends on 9.1.")]
#[case::double_space_numeric_local("Depends on  9.1.")]
#[case::unnumbered_prose("Depends on Tools support.")]
#[case::prose_with_later_number("Depends on the migration in phase 2.")]
fn nonclauses_remain_ordinary_prose(#[case] value: &str) {
    assert_eq!(
        ExternalSelector::parse_clause(value),
        Ok(None),
        "`{value}` should remain prose"
    );
}

#[rstest]
#[case::qualified("Requires 2.1 and Depends on Tools_1 ", true)]
#[case::range_end("Requires 2.1 and depends on Tools_1 3.1 through ", true)]
#[case::foreign_continuation("Requires 2.1 and depends on Tools_1 3.1 and ", true)]
#[case::later_local("Requires 2.1 and depends on Tools_1 3.1 and local task ", false)]
#[case::no_alias("Requires 2.1 and depends on ", false)]
#[case::numeric_local("Requires 2.1 and depends on 2.1 ", false)]
#[case::word_fragment("Requires 2.1 and independs on Tools_1 ", false)]
fn project_qualifier_has_a_bounded_selector_scope(#[case] context: &str, #[case] expected: bool) {
    assert_eq!(
        ReferenceContext(context).has_project_qualified_prefix(),
        expected,
        "scope of `{context}` should be {expected}"
    );
}

#[rstest]
#[case::rfc("Requires 2.1 and RFC ", true)]
#[case::adr("Requires 2.1 and ADR ", true)]
// A dotted citation after the hyphenated type leaves `RFC-` before its numeric
// suffix, which must stay nonlocal just like the spaced form.
#[case::rfc_hyphen("Requires 2.1 and RFC-", true)]
#[case::adr_hyphen("Requires 2.1 and ADR-", true)]
#[case::rfc_parenthesized("Requires 2.1 and (RFC ", true)]
#[case::adr_parenthesized("Requires 2.1 and (ADR ", true)]
#[case::rfc_hyphen_parenthesized("Requires 2.1 and (RFC-", true)]
#[case::adr_hyphen_parenthesized("Requires 2.1 and [ADR-", true)]
#[case::rfc_spaced_hyphen("Requires 2.1 and RFC -", true)]
#[case::adr_spaced_hyphen("Requires 2.1 and ADR -", true)]
#[case::rfc_spaced_hyphen_parenthesized("Requires 2.1 and (RFC -", true)]
#[case::adr_spaced_hyphen_parenthesized("Requires 2.1 and [ADR -", true)]
#[case::malformed_spaced_hyphen_direct("Requires 2.1 and RFC - ", false)]
#[case::malformed_hyphen_separated_direct("Requires 2.1 and RFC- ", false)]
// A comma after the document word ends the cue, so the number stays an anchor.
#[case::rfc_comma("Requires 2.1 and RFC, ", false)]
#[case::adr_comma("Requires 2.1 and ADR, ", false)]
#[case::rfc_comma_parenthesized("Requires 2.1 and (RFC), ", false)]
// A dotted internal reference leaves a `G-` prefix before its numeric suffix.
#[case::rfc_dotted_reference("Requires 2.1 and RFC-0002 G-", true)]
#[case::rfc_spaced_reference_suffix("Requires 2.1 and RFC-0002 G- ", false)]
#[case::adr_spaced_reference_suffix("Requires 2.1 and ADR 003 G- ", false)]
#[case::rfc_tabbed_reference_suffix("Requires 2.1 and RFC-0002 G-\t", false)]
#[case::rfc_wrapped_reference_suffix("Requires 2.1 and RFC-0002 G-\n", false)]
#[case::rfc_comma_after_reference_suffix("Requires 2.1 and RFC-0002 G-,", false)]
#[case::rfc_spaced_dotted_reference("Requires 2.1 and RFC 0002 G-", true)]
#[case::rfc_spaced_hyphen_dotted_reference("Requires 2.1 and RFC -0002 G-", true)]
#[case::rfc_spaced_hyphen_compact_comma("Requires 2.1 and RFC -0002 G1,G-", true)]
#[case::adr_spaced_hyphen_dotted_reference("Requires 2.1 and ADR -003 G-", true)]
#[case::rfc_parenthesized_dotted_reference("Requires 2.1 and (RFC-0002 G-", true)]
#[case::rfc_parenthesized_document("Requires 2.1 and (RFC-0002) G-", true)]
#[case::rfc_bracketed_document("Requires 2.1 and [RFC-0002] G-", true)]
#[case::rfc_parenthesized_spaced_document("Requires 2.1 and (RFC 0002 G-", true)]
#[case::rfc_punctuated_prefix("Requires 2.1 and RFC-0002 (G-", true)]
#[case::malformed_spaced_hyphen("Requires 2.1 and RFC - 0002 G-", false)]
#[case::rfc_second_dotted_reference("Requires 2.1 and RFC-0002 G1, G-", true)]
#[case::rfc_compact_comma_dotted_reference("Requires 2.1 and RFC-0002 G1,G-", true)]
#[case::rfc_compact_comma_chain("Requires 2.1 and RFC-0002 G1,G2,G-", true)]
#[case::rfc_spaced_compact_comma_dotted_reference("Requires 2.1 and RFC 0002 G1,G-", true)]
#[case::adr_dotted_reference("Requires 2.1 and ADR 003 G-", true)]
#[case::ordinary_hyphen_prefix("Requires 2.1 and task-", false)]
#[case::hyphen_prefix_without_document("Requires 2.1 and other task-", false)]
#[case::compact_hyphen_prefix_without_document("Requires 2.1 and other,task-", false)]
#[case::compact_reference_without_document("Requires 2.1 and G1,G-", false)]
#[case::rfc_compact_comma_word_prefix("Requires 2.1 and RFC-0002,task-", true)]
#[case::rfc_connector_word_prefix("Requires 2.1 and RFC-0002 and task-", true)]
#[case::rfc_prose_ends_word_prefix_context("Requires 2.1 and RFC-0002 and the task-", false)]
#[case::archive("See archive work ", true)]
#[case::archive_range("See archive work 3.2.3 through ", true)]
#[case::archive_conjunction("See archive work 3.1.4 and ", true)]
#[case::archive_comma("See archive work 3.1.4, ", true)]
#[case::later_local("See archive work 3.1.4 and local task ", false)]
#[case::word_fragment("See unarchive work ", false)]
#[case::numeric_local("Requires 2.1 and depends on 2.1 ", false)]
fn citation_scope_is_bounded(#[case] context: &str, #[case] expected: bool) {
    assert_eq!(
        is_nonlocal_reference_context(context),
        expected,
        "citation scope of `{context}` should be {expected}"
    );
}
