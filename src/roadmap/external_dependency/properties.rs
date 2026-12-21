//! Property tests for external project aliases and dependency clauses.

use proptest::{prelude::*, test_runner::TestCaseError};

use super::{ExternalSelector, ProjectAlias};

const ALIAS_START_BYTES: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const ALIAS_TAIL_BYTES: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_-";

#[derive(Clone, Debug, Eq, PartialEq)]
struct SelectorCase {
    start: String,
    end: Option<String>,
}

fn character_from(bytes: &'static [u8]) -> impl Strategy<Value = char> {
    prop::sample::select(bytes.to_vec()).prop_map(char::from)
}

fn valid_alias() -> impl Strategy<Value = String> {
    (
        character_from(ALIAS_START_BYTES),
        prop::collection::vec(character_from(ALIAS_TAIL_BYTES), 0..16),
    )
        .prop_map(|(first, tail)| std::iter::once(first).chain(tail).collect())
}

fn invalid_start_character() -> impl Strategy<Value = char> {
    any::<char>().prop_filter(
        "the first alias character is not an ASCII letter",
        |character| !character.is_ascii_alphabetic(),
    )
}

fn invalid_tail_character() -> impl Strategy<Value = char> {
    any::<char>().prop_filter(
        "the alias tail character is outside its grammar",
        |character| !character.is_ascii_alphanumeric() && !matches!(character, '-' | '_'),
    )
}

fn invalid_first_alias() -> impl Strategy<Value = String> {
    (
        invalid_start_character(),
        prop::collection::vec(character_from(ALIAS_TAIL_BYTES), 0..16),
    )
        .prop_map(|(first, tail)| std::iter::once(first).chain(tail).collect())
}

fn invalid_tail_alias() -> impl Strategy<Value = String> {
    (
        character_from(ALIAS_START_BYTES),
        prop::collection::vec(character_from(ALIAS_TAIL_BYTES), 0..8),
        invalid_tail_character(),
        prop::collection::vec(character_from(ALIAS_TAIL_BYTES), 0..8),
    )
        .prop_map(|(first, prefix, invalid, suffix)| {
            std::iter::once(first)
                .chain(prefix)
                .chain(std::iter::once(invalid))
                .chain(suffix)
                .collect()
        })
}

fn anchor() -> impl Strategy<Value = String> {
    prop::collection::vec(1_u32..=999, 1..=4).prop_map(|components| {
        components
            .into_iter()
            .map(|component| component.to_string())
            .collect::<Vec<_>>()
            .join(".")
    })
}

fn clause(alias: &str, selectors: &[String]) -> String {
    format!("Depends on {alias} {}.", selectors.join(", "))
}

fn selectors_from_clause(value: &str) -> Result<Vec<ExternalSelector>, TestCaseError> {
    match ExternalSelector::parse_clause(value) {
        Ok(Some(selectors)) => Ok(selectors),
        Ok(None) => Err(TestCaseError::fail(format!(
            "generated dependency clause should be recognized: {value:?}"
        ))),
        Err(error) => Err(TestCaseError::fail(format!(
            "generated valid dependency clause should parse: {value:?}; error: {error:?}"
        ))),
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        .. ProptestConfig::default()
    })]

    #[test]
    fn accepts_generated_aliases_in_the_ascii_grammar(alias in valid_alias()) {
        prop_assert!(
            ProjectAlias::parse(&alias).is_some(),
            "ProjectAlias::parse should accept generated valid alias {:?}",
            alias,
        );
    }

    #[test]
    fn rejects_generated_aliases_with_nonletter_starts(alias in invalid_first_alias()) {
        prop_assert!(
            ProjectAlias::parse(&alias).is_none(),
            "ProjectAlias::parse should reject alias with a nonletter start {:?}",
            alias,
        );
    }

    #[test]
    fn rejects_generated_aliases_with_disallowed_tail_characters(alias in invalid_tail_alias()) {
        prop_assert!(
            ProjectAlias::parse(&alias).is_none(),
            "ProjectAlias::parse should reject alias with a disallowed tail character {:?}",
            alias,
        );
    }

    #[test]
    fn round_trips_generated_selector_lists_and_ranges(
        alias in valid_alias(),
        first_start in anchor(),
        first_end in anchor(),
        following in prop::collection::vec((anchor(), any::<bool>(), anchor()), 1..4),
    ) {
        let mut expected = vec![SelectorCase {
            start: first_start,
            end: Some(first_end),
        }];
        expected.extend(following.into_iter().map(|(start, is_range, end)| SelectorCase {
            start,
            end: is_range.then_some(end),
        }));
        let members = expected
            .iter()
            .map(|selector| {
                selector.end.as_ref().map_or_else(
                    || selector.start.clone(),
                    |end| format!("{} through {end}", selector.start),
                )
            })
            .collect::<Vec<_>>();
        let source = clause(&alias, &members);
        let parsed_selectors = selectors_from_clause(&source)?;

        prop_assert_eq!(
            parsed_selectors.len(),
            expected.len(),
            "parsed selector count should match generated list in {:?}",
            source,
        );
        for (index, (actual_selector, expected_selector)) in
            parsed_selectors.iter().zip(&expected).enumerate()
        {
            prop_assert_eq!(
                actual_selector.project.clone().into_string(),
                alias.as_str(),
                "selector {} should retain the clause project alias in {:?}",
                index,
                source,
            );
            prop_assert_eq!(
                actual_selector.start.to_string(),
                expected_selector.start.as_str(),
                "selector {} should retain its starting anchor in {:?}",
                index,
                source,
            );
            let actual_end = actual_selector.end.map(|anchor| anchor.to_string());
            prop_assert_eq!(
                actual_end.as_deref(),
                expected_selector.end.as_deref(),
                "selector {} should retain its range endpoint in {:?}",
                index,
                source,
            );
        }
    }

    #[test]
    fn rejects_generated_partial_range_members(
        alias in valid_alias(),
        generated_selectors in prop::collection::vec(anchor(), 1..5),
    ) {
        let mut selectors = generated_selectors;
        let source = clause(&alias, &selectors);
        let valid_result = ExternalSelector::parse_clause(&source);
        prop_assert!(
            valid_result.as_ref().is_ok_and(Option::is_some),
            "clause before injecting a partial range should be valid: {:?}; got {:?}",
            source,
            valid_result,
        );
        let Some(last_selector) = selectors.pop() else {
            return Err(TestCaseError::fail(
                "the selector generator should produce at least one member",
            ));
        };
        selectors.push(format!("{last_selector} through ."));
        let malformed = clause(&alias, &selectors);
        let result = ExternalSelector::parse_clause(&malformed);

        prop_assert!(
            result.is_err(),
            "partial range member should reject the entire clause: {:?}; got {:?}",
            malformed,
            result,
        );
    }

    #[test]
    fn rejects_generated_invalid_anchor_members(
        alias in valid_alias(),
        generated_selectors in prop::collection::vec(anchor(), 1..5),
    ) {
        let mut selectors = generated_selectors;
        let source = clause(&alias, &selectors);
        let valid_result = ExternalSelector::parse_clause(&source);
        prop_assert!(
            valid_result.as_ref().is_ok_and(Option::is_some),
            "clause before injecting an invalid anchor should be valid: {:?}; got {:?}",
            source,
            valid_result,
        );
        let Some(_) = selectors.pop() else {
            return Err(TestCaseError::fail(
                "the selector generator should produce at least one member",
            ));
        };
        selectors.push("0.0".to_owned());
        let malformed = clause(&alias, &selectors);
        let result = ExternalSelector::parse_clause(&malformed);

        prop_assert!(
            result.is_err(),
            "invalid anchor member should reject the entire clause: {:?}; got {:?}",
            malformed,
            result,
        );
    }
}
