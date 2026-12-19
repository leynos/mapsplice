//! Bounded exhaustive enumeration and property coverage for anchorless clauses.
//!
//! The oracle depends only on `next_anchor_candidate` and
//! `classify_dependency_reference` and treats the classifier as a trusted black
//! box: replacing a keyword with eight `;` bytes must remove exactly the
//! recognized tokens it owns, and change nothing else.

use std::ops::Range;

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

/// Number of strings in the bounded enumeration (`sum(12^len for len in 1..=5)`).
const EXHAUSTIVE_COUNT: usize = 271_452;

/// Minimum count of enumerated strings expected to contain a keyword.
const MIN_STRINGS_WITH_KEYWORD: usize = 10_000;

/// Eight `;` bytes replace the keyword, preserving offsets and terminating clauses.
const NEUTRALIZED: &str = ";;;;;;;;";

/// Convert inclusive start and exclusive end pairs into ranges.
fn ranges(pairs: &[(usize, usize)]) -> Vec<Range<usize>> {
    pairs.iter().map(|&(start, end)| start..end).collect()
}

/// Return recognized token ranges and classifications from the classifier.
fn recognized(value: &str) -> Vec<(Range<usize>, DependencyReferenceClassification)> {
    let mut found = Vec::new();
    let mut index = 0;
    while let Some((start, end)) = next_anchor_candidate(value, index) {
        let classification = classify_dependency_reference(value, start, end);
        if classification != DependencyReferenceClassification::NotDependencyReference {
            found.push((start..end, classification));
        }
        index = end;
    }
    found
}

/// Return the keyword byte offset that owns a recognized classification.
fn owner_offset(classification: DependencyReferenceClassification) -> Option<usize> {
    match classification {
        DependencyReferenceClassification::Reference { keyword, .. }
        | DependencyReferenceClassification::InvalidDependencyToken { keyword }
        | DependencyReferenceClassification::NonlocalReference { keyword } => Some(keyword),
        DependencyReferenceClassification::NotDependencyReference => None,
    }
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
/// `L-neutralize` checks both directions with classifications: tokens owned by
/// `keyword` disappear, and every other token keeps its range and
/// classification. Neutralizing keeps the keyword length, so offsets do not
/// shift.
fn oracle_anchorless(value: &str) -> Vec<Range<usize>> {
    let keywords = keyword_occurrences(value);
    let recognized_before = recognized(value);
    for (range, classification) in &recognized_before {
        let owner = owner_offset(*classification).expect("recognized token should have an owner");
        assert!(
            keywords.iter().any(|keyword| keyword.start == owner),
            concat!(
                "recognized token {range:?} in {value:?} names owner offset {owner}, ",
                "which is not a keyword occurrence"
            ),
            range = range,
            value = value,
            owner = owner,
        );
    }
    keywords
        .into_iter()
        .filter(|keyword| {
            let expected_after: Vec<_> = recognized_before
                .iter()
                .filter(|(_, classification)| owner_offset(*classification) != Some(keyword.start))
                .cloned()
                .collect();
            for (removed, classification) in &recognized_before {
                if owner_offset(*classification) == Some(keyword.start) {
                    assert!(
                        removed.start > keyword.end,
                        concat!(
                            "neutralizing {keyword:?} in {value:?} removed token {removed:?} ",
                            "owned by it, which does not start after the keyword"
                        ),
                        keyword = keyword,
                        value = value,
                        removed = removed,
                    );
                }
            }
            let after = neutralize(value, keyword);
            assert_eq!(
                recognized(&after),
                expected_after,
                concat!(
                    "neutralizing {keyword:?} in {value:?} should remove exactly the tokens it ",
                    "owns and keep every other token and its classification"
                ),
                keyword = keyword,
                value = value,
            );
            expected_after.len() == recognized_before.len()
        })
        .collect()
}

/// Return whether keywords are accounted for only by a non-local reference.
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
        actual,
        expected,
        concat!(
            "anchorless keywords for {value:?} should match the ordinary boundary-checked ",
            "keywords for which neutralization leaves recognized tokens unchanged"
        ),
        value = value,
    );
    assert!(
        dependency_keywords(value) == keyword_occurrences(value),
        concat!(
            "production keyword occurrences for {value:?} should match the ordinary ",
            "boundary-checked search"
        ),
        value = value,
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
        concat!(
            "enumeration should find at least {} strings with a ",
            "keyword, found {}"
        ),
        MIN_STRINGS_WITH_KEYWORD,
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

#[path = "anchorless_enumeration_property_tests.rs"]
mod property_tests;
