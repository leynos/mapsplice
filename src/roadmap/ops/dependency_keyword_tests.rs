//! Unit coverage for dependency keyword ownership and anchorless detection.
//!
//! The tables pin decisions D1 (what counts as a keyword occurrence and which
//! keyword owns a token), D2 (malformed tokens own their keyword), D3
//! (anchorless and silent clauses), and D16 (non-local citations own their
//! keyword). The structural inline-group rows of D3, whose keyword and number
//! are separated only by the Markdown AST, are pinned at group level in
//! `rewrite_anchorless_tests.rs`.

use std::ops::Range;

use googletest::prelude::*;
use pretty_assertions::assert_eq;
use rstest::rstest;

use super::{
    DependencyCandidate,
    anchorless_dependency_keywords,
    dependency_candidates,
    dependency_keywords,
    nonlocal_reference_owners,
};
use crate::roadmap::parse_anchor;

/// Convert inclusive start and exclusive end pairs into ranges.
fn ranges(pairs: &[(usize, usize)]) -> Vec<Range<usize>> {
    pairs.iter().map(|&(start, end)| start..end).collect()
}

/// One expected ownership row: token span, anchor text, and keyword span.
type OwnerRow<'a> = ((usize, usize), Option<&'a str>, (usize, usize));

/// Build an expected candidate from its token, anchor, and keyword spans.
fn expected_candidate(
    token: (usize, usize),
    anchor: Option<&str>,
    keyword: (usize, usize),
) -> DependencyCandidate {
    DependencyCandidate {
        range: token.0..token.1,
        anchor: anchor.map(|raw| parse_anchor(raw).expect("table anchor should parse")),
        keyword: keyword.0..keyword.1,
    }
}

/// Ownership rows covering D1, D2, D3, and D16 candidate contexts.
#[rstest]
#[case::one_keyword_one_token(
    "Requires 1.2.3",
    &[((9, 14), Some("1.2.3"), (0, 8))],
    &[]
)]
#[case::two_keywords_each_with_token(
    "Requires 1.2.3 and Requires 2.3.4",
    &[((9, 14), Some("1.2.3"), (0, 8)), ((28, 33), Some("2.3.4"), (19, 27))],
    &[]
)]
#[case::token_owned_by_second_keyword(
    "Requires;Requires 1.2",
    &[((18, 21), Some("1.2"), (9, 17))],
    &[]
)]
#[case::pre_requires_between_keyword_and_token(
    "Requires PreRequires 1.2.3",
    &[],
    &[]
)]
#[case::terminator_between_keyword_and_token(
    "Requires 1.2.3; 2.3.4",
    &[((9, 14), Some("1.2.3"), (0, 8))],
    &[]
)]
#[case::colon_separator(
    "Requires: 1.2.3",
    &[((10, 15), Some("1.2.3"), (0, 8))],
    &[]
)]
#[case::malformed_token_owns_keyword(
    "Requires 1.4.0",
    &[((9, 14), None, (0, 8))],
    &[]
)]
#[case::section_sigil_is_not_a_candidate("Requires §1.2", &[], &[])]
#[case::rfc_citation_is_nonlocal("Requires RFC 9110", &[], &[(0, 8)])]
#[case::adr_citation_is_nonlocal("Requires ADR 3", &[], &[(0, 8)])]
#[case::archive_work_citation_is_nonlocal(
    "Requires archive work 2.1.1",
    &[],
    &[(0, 8)]
)]
#[case::local_and_nonlocal_tokens_share_keyword(
    "Requires 2.1.1 and depends on Tools 2.1.1",
    &[((9, 14), Some("2.1.1"), (0, 8))],
    &[(0, 8)]
)]
fn candidate_owner_cases(
    #[case] value: &str,
    #[case] expected_candidates: &[OwnerRow<'_>],
    #[case] expected_nonlocal: &[(usize, usize)],
) {
    let candidates = dependency_candidates(value);
    let expected: Vec<DependencyCandidate> = expected_candidates
        .iter()
        .map(|&(token, anchor, keyword)| expected_candidate(token, anchor, keyword))
        .collect();
    assert_that!(
        &candidates,
        eq(&expected),
        "candidate ownership for {value:?}"
    );
    let keywords = dependency_keywords(value);
    for candidate in &candidates {
        assert_that!(
            &keywords,
            contains(eq(&candidate.keyword)),
            "candidate {:?} should be owned by a keyword occurrence in {value:?}",
            candidate.range
        );
    }
    assert_eq!(
        nonlocal_reference_owners(value),
        ranges(expected_nonlocal),
        "non-local owners for {value:?}"
    );
}

/// Table of keyword occurrences respected by the boundary rule.
#[rstest]
#[case::internal_label("Requires RFC-0002 Requires-2.", &[(0, 8)])]
#[case::standalone_label("Requires-2.", &[(0, 8)])]
#[case::later_clause("Requires RFC-0002 Requires-2. Requires none.", &[(0, 8), (30, 38)])]
#[case::single("Requires 1.2.3", &[(0, 8)])]
#[case::two_in_a_row("Requires;Requires 1.2", &[(0, 8), (9, 17)])]
#[case::lowercase_is_ignored("requires none.", &[])]
#[case::pre_requires_prefix_is_ignored("PreRequires 1.2", &[])]
#[case::requirements_word_is_ignored("Requirements 1.2", &[])]
#[case::table_cell("| Requires |", &[(2, 10)])]
#[case::touching_alphanumerics_are_ignored("RequiresRequires", &[])]
#[case::later_occurrence_after_prefix("PreRequires 1.2 Requires none.", &[(16, 24)])]
fn dependency_keyword_cases(#[case] value: &str, #[case] expected: &[(usize, usize)]) {
    assert_eq!(
        dependency_keywords(value),
        ranges(expected),
        "keyword occurrences for {value:?}"
    );
}

/// Anchorless rows covering every D3 and D16 text-level clause class.
#[rstest]
// D3: anchorless and warning clauses.
#[case::none_clause("Requires none.", &[(0, 8)])]
#[case::colon_tbd("Requires: TBD", &[(0, 8)])]
#[case::bare_keyword("Requires", &[(0, 8)])]
#[case::keyword_full_stop("Requires.", &[(0, 8)])]
#[case::section_sigil_token("Requires §1.2", &[(0, 8)])]
#[case::hyphenated_token("Requires-1.2", &[(0, 8)])]
#[case::version_prefix("Requires v1.2", &[(0, 8)])]
#[case::suffix_digit("Requires none1.2", &[(0, 8)])]
#[case::table_cell("| Requires |", &[(2, 10)])]
#[case::semicolon_ends_clause("Requires none; see 1.2.1", &[(0, 8)])]
#[case::semicolon_after_keyword("Requires; 2.3.4", &[(0, 8)])]
#[case::anchorless_after_anchored("Requires 1.2 Requires", &[(13, 21)])]
#[case::anchored_after_anchorless("Requires none and Requires 1.2.3", &[(0, 8)])]
#[case::semicolon_between_keywords("Requires none; Requires 1.2.3", &[(0, 8)])]
#[case::pre_requires_shadows_token("Requires PreRequires 1.2.3", &[(0, 8)])]
#[case::pre_requires_before_anchorless(
    "PreRequires 1.2 Requires none.",
    &[(16, 24)]
)]
#[case::two_anchorless_occurrences("Requires none. Requires TBD.", &[(0, 8), (15, 23)])]
#[case::anchored_then_anchorless("Requires 1.2.3 Requires none.", &[(15, 23)])]
#[case::second_keyword_anchorless("Requires;Requires 1.2", &[(0, 8)])]
// D3: silent clauses.
#[case::lowercase_requires("requires 1.2.3", &[])]
#[case::lowercase_clause("requires none.", &[])]
#[case::pre_requires_keyword("PreRequires 1.2", &[])]
#[case::requirements_word("Requirements 1.2", &[])]
#[case::empty_value("", &[])]
#[case::anchored_clause("Requires 1.2.3", &[])]
#[case::anchored_list("Requires 1.2.3, 2.3.4", &[])]
#[case::malformed_token_is_recognized("Requires 1.4.0.", &[])]
#[case::anchored_two_keywords("Requires 1.2.3 and Requires 2.3.4.", &[])]
#[case::terminator_rejects_second_token("Requires 1.2.3; 2.3.4", &[])]
#[case::local_and_nonlocal_tokens("Requires 2.1.1 and depends on Tools 2.1.1.", &[])]
// D16: non-local citations account for their keyword.
#[case::rfc_citation_only("Requires RFC 9110.", &[])]
#[case::adr_citation_only("Requires ADR 3.", &[])]
#[case::archive_work_only("Requires archive work 2.1.1.", &[])]
#[case::project_qualified_only("Requires depends on Tools 2.1.1.", &[])]
#[case::rfc_citation_in_text("Requires RFC 1.2", &[])]
#[case::anchored_and_nonlocal_sharing_keyword("Requires 1.2 and Requires RFC 1.2", &[])]
#[case::rfc_then_anchorless("Requires RFC 9110. Requires none.", &[(19, 27)])]
#[case::anchored_nonlocal_and_anchorless(
    "Requires 1.2.3 and Requires RFC 1.2 Requires none.",
    &[(36, 44)]
)]
fn anchorless_cases(#[case] value: &str, #[case] expected: &[(usize, usize)]) {
    let recorded = dependency_candidates(value);
    assert_eq!(
        anchorless_dependency_keywords(value, &recorded),
        ranges(expected),
        "anchorless keywords for {value:?}"
    );
}
