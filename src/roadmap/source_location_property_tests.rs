//! Property checks for source coordinates against parser and tab oracles.

use proptest::prelude::*;

use super::{SourceLocation, tests::expected_dependency_location};

/// A generated source containing endings, tabs and multibyte scalars.
fn coordinate_source() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            Just('\r'),
            Just('\n'),
            Just('\t'),
            Just('a'),
            Just('é'),
            Just('🙂'),
        ],
        0..40,
    )
    .prop_map(|characters| characters.into_iter().collect())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 96,
        .. ProptestConfig::default()
    })]

    /// Classification coordinates agree with the pinned Markdown parser at
    /// every character boundary, and the batch dependency call agrees with
    /// the independent tab-expanded partition.
    #[test]
    fn classification_coordinates_match_markdown_at_every_boundary(
        source in coordinate_source(),
    ) {
        let parser = markdown::Location::new(source.as_bytes());
        let start = markdown::unist::Point::new(1, 1, 0);
        let offsets: Vec<usize> = (0..=source.len())
            .filter(|&offset| source.is_char_boundary(offset))
            .collect();
        let batch = super::fold_offsets(&start, &source, &offsets);
        for (offset, actual) in offsets.into_iter().zip(batch) {
            let expected = parser.to_point(offset).map(|point| SourceLocation {
                line: point.line,
                column: point.column,
            });
            prop_assert_eq!(
                super::location_at(&source, offset),
                expected,
                "single offset {} of {:?}",
                offset,
                source,
            );
            let dependency = expected_dependency_location(&source, offset);
            prop_assert_eq!(
                actual,
                Some(dependency),
                "dependency offset {} of {:?}",
                offset,
                source,
            );
        }
    }

    /// Dependency coordinates agree with an independent tab-expanded line
    /// partition, and the batch agrees with single-offset calls.
    #[test]
    fn dependency_coordinates_match_the_tab_partition(
        source in coordinate_source(),
    ) {
        let start = markdown::unist::Point::new(1, 1, 0);
        let offsets: Vec<usize> = (0..=source.len())
            .filter(|&offset| source.is_char_boundary(offset))
            .collect();
        let batch = super::fold_offsets(&start, &source, &offsets);
        for (offset, actual) in offsets.into_iter().zip(batch) {
            let expected = expected_dependency_location(&source, offset);
            prop_assert_eq!(actual, Some(expected), "offset {} of {:?}", offset, source);
            prop_assert_eq!(
                super::fold_offsets(&start, &source, &[offset]),
                vec![Some(expected)],
                "single offset {} of {:?}",
                offset,
                source,
            );
        }
    }
}
