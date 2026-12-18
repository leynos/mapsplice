//! Bounded exhaustive enumeration and property coverage for anchorless clauses.
//!
//! The oracle here depends only on `next_anchor_candidate` and
//! `classify_dependency_reference` and must not reimplement clause rules. It
//! treats the production classifier as a trusted black box and derives the
//! expected anchorless keywords from a metamorphic relation: replacing a
//! keyword occurrence with eight `;` bytes must leave every recognized token
//! untouched exactly when that keyword owns no recognized token.

use std::{cell::Cell, ops::Range};

use proptest::{
    prelude::*,
    sample::select,
    test_runner::{Config, TestRunner},
};

use super::{
    DependencyCandidate,
    DependencyReferenceClassification,
    anchorless_dependency_keywords,
    classify_dependency_reference,
    dependency_candidates,
    dependency_keywords,
    next_anchor_candidate,
};

/// Every lexeme in the enumeration alphabet.
const LEXEMES: [&str; 12] = [
    "Requires",
    "PreRequires",
    " ",
    ":",
    ".",
    ";",
    "-",
    "§",
    "none",
    "RFC",
    "1.2",
    "1.4.0",
];

/// Longest lexeme sequence enumerated exhaustively.
const MAX_EXHAUSTIVE_LEN: usize = 5;

/// Number of strings in the bounded enumeration.
///
/// This is `sum(12^len for len in 1..=5)`.
const EXHAUSTIVE_COUNT: usize = 271_452;

/// Minimum count of enumerated strings expected to contain a keyword.
const MIN_STRINGS_WITH_KEYWORD: usize = 10_000;

/// Replacement for a neutralized keyword occurrence.
///
/// The keyword is eight ASCII bytes, so eight `;` bytes preserve every later
/// byte offset and terminate any dependency clause that could cross the
/// occurrence.
const NEUTRALIZED: &str = ";;;;;;;;";

/// Convert inclusive start and exclusive end pairs into ranges.
fn ranges(pairs: &[(usize, usize)]) -> Vec<Range<usize>> {
    pairs.iter().map(|&(start, end)| start..end).collect()
}

/// Return the token ranges the production classifier recognizes in `value`.
///
/// Recognized tokens are those `classify_dependency_reference` does not reject
/// as `NotDependencyReference`, so they cover valid, malformed, and non-local
/// tokens alike.
fn recognized(value: &str) -> Vec<Range<usize>> {
    let mut ranges_found = Vec::new();
    let mut index = 0;
    while let Some((start, end)) = next_anchor_candidate(value, index) {
        if !matches!(
            classify_dependency_reference(value, start, end),
            DependencyReferenceClassification::NotDependencyReference
        ) {
            ranges_found.push(start..end);
        }
        index = end;
    }
    ranges_found
}

/// Return boundary-checked occurrences of the keyword via plain search.
fn keyword_occurrences(value: &str) -> Vec<Range<usize>> {
    let bytes = value.as_bytes();
    let mut occurrences = Vec::new();
    let mut search_start = 0;
    while let Some(offset) = value
        .get(search_start..)
        .and_then(|rest| rest.find("Requires"))
    {
        let position = search_start + offset;
        search_start = position + 1;
        let bounded_before = position == 0
            || !bytes
                .get(position - 1)
                .is_some_and(u8::is_ascii_alphanumeric);
        let bounded_after = !bytes
            .get(position + "Requires".len())
            .is_some_and(u8::is_ascii_alphanumeric);
        if bounded_before && bounded_after {
            occurrences.push(position..position + "Requires".len());
        }
    }
    occurrences
}

/// Replace one keyword occurrence with a clause terminator.
fn neutralize(value: &str, keyword: &Range<usize>) -> String {
    let mut neutralized = String::with_capacity(value.len());
    neutralized.push_str(value.get(..keyword.start).unwrap_or_default());
    neutralized.push_str(NEUTRALIZED);
    neutralized.push_str(value.get(keyword.end..).unwrap_or_default());
    neutralized
}

/// Return anchorless keywords predicted by the metamorphic oracle.
///
/// A keyword owns a recognized token when neutralizing it removes a token from
/// `recognized(value)`. Because `NEUTRALIZED` starts with a terminator, any
/// removed token must start after the keyword and end within `value`, which
/// pins the one-directional ownership claim `L-neutralize`.
fn oracle_anchorless(value: &str) -> Vec<Range<usize>> {
    let recognized_before = recognized(value);
    keyword_occurrences(value)
        .into_iter()
        .filter(|keyword| {
            let after = neutralize(value, keyword);
            let recognized_after = recognized(&after);
            if recognized_after == recognized_before {
                return true;
            }
            for removed in recognized_before
                .iter()
                .filter(|range| !recognized_after.contains(range))
            {
                assert!(
                    removed.start > keyword.end,
                    "neutralizing {keyword:?} in {value:?} removed token {removed:?}, which does \
                     not start after the keyword"
                );
            }
            false
        })
        .collect()
}

/// Return whether a string has keywords accounted for only by a non-local
/// reference: at least one keyword, no recorded candidate, and no anchorless
/// keyword.
fn is_nonlocal_only(
    keywords: &[Range<usize>],
    recorded: &[DependencyCandidate],
    unowned: &[Range<usize>],
) -> bool {
    !keywords.is_empty() && recorded.is_empty() && unowned.is_empty()
}

/// Assert the production anchorless keywords agree with the metamorphic oracle.
fn assert_anchorless_agrees(value: &str) {
    let recorded = dependency_candidates(value);
    let actual = anchorless_dependency_keywords(value, &recorded);
    let expected = oracle_anchorless(value);
    assert_eq!(
        actual, expected,
        "anchorless keywords for {value:?} should match the ordinary boundary-checked keywords \
         for which neutralization leaves recognized tokens unchanged"
    );
    assert!(
        dependency_keywords(value) == keyword_occurrences(value),
        "production keyword occurrences for {value:?} should match the ordinary boundary-checked \
         search"
    );
}

/// Count the enumerated strings, keywords, anchored, and anchorless outcomes.
#[derive(Default)]
struct EnumerationStats {
    /// Strings visited.
    strings: usize,
    /// Strings containing at least one keyword occurrence.
    with_keyword: usize,
    /// Strings with at least one anchored or malformed token.
    anchored: usize,
    /// Strings with at least one anchorless keyword.
    anchorless: usize,
}

/// Named strings the enumeration must include to prove its own reach.
#[derive(Default)]
struct Witnesses {
    /// `Requires;Requires 1.2`, a token owned by the second keyword.
    second_keyword_owner: bool,
    /// `Requires 1.2 Requires`, an anchorless keyword after an anchored one.
    anchorless_after_anchored: bool,
    /// `Requires RFC 1.2`, a keyword accounted for only by a non-local reference.
    nonlocal_only: bool,
}

/// Enumerate every lexeme sequence up to `MAX_EXHAUSTIVE_LEN` and check it.
fn enumerate_all() -> EnumerationStats {
    let mut stats = EnumerationStats::default();
    let mut stack: Vec<&str> = Vec::new();
    let mut witnesses = Witnesses::default();
    visit_sequences(MAX_EXHAUSTIVE_LEN, &mut stack, &mut stats, &mut witnesses);
    assert_eq!(
        stats.strings, EXHAUSTIVE_COUNT,
        "enumeration should visit every lexeme sequence of length one to {MAX_EXHAUSTIVE_LEN}"
    );
    assert!(
        witnesses.second_keyword_owner
            && witnesses.anchorless_after_anchored
            && witnesses.nonlocal_only,
        "enumeration should include the three named witnesses"
    );
    stats
}

/// Recursively extend `stack` through the lexeme alphabet and check each value.
fn visit_sequences(
    remaining: usize,
    stack: &mut Vec<&'static str>,
    stats: &mut EnumerationStats,
    witnesses: &mut Witnesses,
) {
    for lexeme in LEXEMES {
        stack.push(lexeme);
        let value = stack.concat();
        check_enumerated(&value, stats, witnesses);
        if remaining > 1 {
            visit_sequences(remaining - 1, stack, stats, witnesses);
        }
        stack.pop();
    }
}

/// Check one enumerated value against the oracle and record its shape.
fn check_enumerated(value: &str, stats: &mut EnumerationStats, witnesses: &mut Witnesses) {
    stats.strings += 1;
    assert_anchorless_agrees(value);
    let keywords = dependency_keywords(value);
    let recorded = dependency_candidates(value);
    let anchorless = anchorless_dependency_keywords(value, &recorded);
    stats.with_keyword += usize::from(!keywords.is_empty());
    stats.anchored += usize::from(!recorded.is_empty());
    stats.anchorless += usize::from(!anchorless.is_empty());
    witnesses.second_keyword_owner |= value == "Requires;Requires 1.2";
    witnesses.anchorless_after_anchored |= value == "Requires 1.2 Requires";
    witnesses.nonlocal_only |= value == "Requires RFC 1.2";
}

#[test]
fn anchorless_enumeration_matches_metamorphic_oracle() {
    let stats = enumerate_all();
    assert!(
        stats.with_keyword >= MIN_STRINGS_WITH_KEYWORD,
        "enumeration should find at least {MIN_STRINGS_WITH_KEYWORD} strings with a keyword, \
         found {}",
        stats.with_keyword
    );
    assert!(
        stats.anchored > 0,
        "enumeration should include anchored outcomes, found {}",
        stats.anchored
    );
    assert!(
        stats.anchorless > 0,
        "enumeration should include anchorless outcomes, found {}",
        stats.anchorless
    );
}

/// Arbitrary sequence of up to twenty-four lexemes.
fn lexeme_sequence_strategy() -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(select(LEXEMES.to_vec()), 0..=24)
}

/// Draw a lexeme sequence with one of four structured shapes:
///
/// - `0`: arbitrary sequence (covers malformed tokens, section sigils, and keyword-free inputs);
/// - `1`: arbitrary prefix plus ` Requires 1.2` (guaranteed anchored);
/// - `2`: arbitrary prefix plus ` Requires none.` (guaranteed anchorless);
/// - `3`: arbitrary prefix plus ` Requires RFC 1.2` (guaranteed non-local only).
///
/// The pure uniform draw virtually never produces the last three shapes at
/// this length, so the strategy weights them explicitly rather than leaving
/// the counters vacuous.
fn structured_sequence_strategy() -> impl Strategy<Value = Vec<&'static str>> {
    (
        0u8..4,
        prop::collection::vec(select(LEXEMES.to_vec()), 0..=24),
    )
        .prop_map(|(arm, mut prefix)| {
            let suffix: &[&'static str] = match arm {
                0 => &[],
                1 => &[" ", "Requires", " ", "1.2"],
                2 => &[" ", "Requires", " ", "none", "."],
                _ => &[" ", "Requires", " ", "RFC", " ", "1.2"],
            };
            prefix.truncate(24usize.saturating_sub(suffix.len()));
            prefix.extend_from_slice(suffix);
            prefix
        })
}

#[test]
fn anchorless_property_matches_metamorphic_oracle() {
    let has_keyword = Cell::new(0usize);
    let anchorless = Cell::new(0usize);
    let anchored = Cell::new(0usize);
    let nonlocal_only = Cell::new(0usize);

    let strategy = (structured_sequence_strategy(), lexeme_sequence_strategy());

    let config = Config {
        cases: 256,
        failure_persistence: None,
        ..Config::default()
    };
    let mut runner = TestRunner::new(config);
    let result = runner.run(&strategy, |(structured, uniform)| {
        for sequence in [structured, uniform] {
            let value = sequence.concat();
            assert_anchorless_agrees(&value);
            let keywords = dependency_keywords(&value);
            let recorded = dependency_candidates(&value);
            let unowned = anchorless_dependency_keywords(&value, &recorded);
            let expected_anchorless = oracle_anchorless(&value);

            if !keywords.is_empty() {
                has_keyword.set(has_keyword.get() + 1);
            }
            if !unowned.is_empty() {
                anchorless.set(anchorless.get() + 1);
            }
            if !recorded.is_empty() {
                anchored.set(anchored.get() + 1);
            }
            if is_nonlocal_only(&keywords, &recorded, &unowned) {
                nonlocal_only.set(nonlocal_only.get() + 1);
            }
            assert!(
                expected_anchorless == unowned,
                "oracle anchorless prediction for {value:?} should match the production unowned \
                 keywords"
            );
        }
        Ok(())
    });
    result.expect("structured and uniform lexeme sequences should satisfy the oracle");

    assert!(
        has_keyword.get() > 0,
        "property run should generate strings with a keyword"
    );
    assert!(
        anchorless.get() > 0,
        "property run should generate anchorless outcomes"
    );
    assert!(
        anchored.get() > 0,
        "property run should generate anchored outcomes"
    );
    assert!(
        nonlocal_only.get() > 0,
        "property run should generate non-local-only outcomes"
    );
}

#[test]
fn anchorless_witnesses_are_distinguishable() {
    let cases = [
        ("Requires;Requires 1.2", ranges(&[(0, 8)])),
        ("Requires 1.2 Requires", ranges(&[(13, 21)])),
        ("Requires RFC 1.2", ranges(&[])),
    ];
    for (value, expected) in cases {
        let recorded = dependency_candidates(value);
        assert_eq!(
            anchorless_dependency_keywords(value, &recorded),
            expected,
            "named witness {value:?} should produce its pinned anchorless keywords"
        );
    }
}
