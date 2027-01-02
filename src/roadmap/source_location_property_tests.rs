//! Property checks for source coordinates against parser and tab oracles.

use markdown::{
    ParseOptions,
    mdast::{Node, Text},
    to_mdast,
};
use proptest::prelude::*;

use super::{SourceLocation, source_locations_at, tests::DependencyOracle};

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
            Just('\\'),
            Just('&'),
            Just(';'),
            Just('#'),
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

    /// Decoded-to-raw alignment maps an escaped or entity-prefixed keyword
    /// back to the raw source column of its literal spelling.
    #[test]
    fn escaped_and_entity_prefixes_map_to_the_raw_keyword_column(
        tokens in proptest::collection::vec(
            prop_oneof![
                Just("a"),
                Just("é"),
                Just(" "),
                Just("\\*"),
                Just("\\>"),
                Just("\\\\"),
                Just("&#97;"),
                Just("&#x61;"),
                Just("&amp;"),
            ],
            0..12,
        ),
    ) {
        let prefix: String = tokens.concat();
        let source = format!("Intro.\n\n{prefix}Requires none.\n");
        let raw_offset = source
            .find("Requires")
            .expect("the generated source contains the literal keyword");
        let expected = DependencyOracle::new(&source).location_at(raw_offset);
        let document = to_mdast(&source, &ParseOptions::gfm())
            .expect("the generated paragraph should parse");
        let text = keyword_text(&document).expect("the paragraph should have a keyword text node");
        let start = text
            .value
            .find("Requires")
            .expect("the decoded value contains the keyword");
        let range = start..start + "Requires".len();
        let mapped = source_locations_at(text, Some(&source), std::slice::from_ref(&range));
        prop_assert_eq!(
            mapped,
            vec![Some(SourceLocation { line: expected.line, column: expected.column })],
            "prefix {:?} in {:?}",
            prefix,
            source,
        );
    }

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
            let dependency = DependencyOracle::new(&source).location_at(offset);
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
            let expected = DependencyOracle::new(&source).location_at(offset);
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

/// Return the first text node whose decoded value contains `Requires`.
fn keyword_text(node: &Node) -> Option<&Text> {
    match node {
        Node::Text(text) if text.value.contains("Requires") => Some(text),
        Node::Root(root) => root.children.iter().find_map(keyword_text),
        Node::Blockquote(blockquote) => blockquote.children.iter().find_map(keyword_text),
        Node::Paragraph(paragraph) => paragraph.children.iter().find_map(keyword_text),
        _ => None,
    }
}
