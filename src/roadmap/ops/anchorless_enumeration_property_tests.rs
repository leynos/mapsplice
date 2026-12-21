//! Property coverage for anchorless keyword enumeration.
//!
//! The strategies sample structured and uniform lexeme sequences and check the
//! same metamorphic oracle as the bounded enumeration, keeping the exhaustive
//! corpus and generated cases in separate files.

use std::cell::Cell;

use proptest::{
    prelude::*,
    sample::select,
    test_runner::{Config, TestRunner},
};

use super::{
    LEXEMES,
    anchorless_dependency_keywords,
    assert_anchorless_agrees,
    dependency_candidates,
    dependency_keywords,
    is_nonlocal_only,
    oracle_anchorless,
};

/// Arbitrary sequence of up to twenty-four lexemes.
fn lexeme_sequence_strategy() -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(select(LEXEMES.to_vec()), 0..=24)
}

/// Draw an arbitrary prefix plus one of three weighted suffix shapes.
///
/// Arm `0` is empty; `1` appends ` Requires 1.2`, `2` appends ` Requires none.`,
/// and `3` appends ` Requires RFC 1.2`. The weighted suffix keeps the anchored,
/// anchorless, and non-local-only counters non-vacuous.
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
                concat!(
                    "oracle anchorless prediction for {value:?} should match the production ",
                    "unowned keywords"
                ),
                value = value,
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
