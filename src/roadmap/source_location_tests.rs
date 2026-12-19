//! Unit checks for source-coordinate mapping across decoded and wrapped text.

use markdown::{
    ParseOptions,
    mdast::{Node, Text},
    to_mdast,
};
use proptest::prelude::*;

use super::{SourceLocation, source_location_at};

/// Return the offset of the second occurrence of `token`, when present.
fn second_occurrence(value: &str, token: &str) -> Option<usize> {
    let first = value.find(token)?;
    let rest = first + token.len();
    value.get(rest..)?.find(token).map(|offset| rest + offset)
}

/// Return the first text node nested under `node`.
fn first_text(node: &Node) -> Option<&Text> {
    match node {
        Node::Text(text) => Some(text),
        Node::Root(root) => root.children.iter().find_map(first_text),
        Node::Blockquote(blockquote) => blockquote.children.iter().find_map(first_text),
        Node::Paragraph(paragraph) => paragraph.children.iter().find_map(first_text),
        _ => None,
    }
}

/// Return the first text node of the document's second block.
fn node_text(source: &str) -> Text {
    let Node::Root(root) = to_mdast(source, &ParseOptions::gfm()).expect("fixture should parse")
    else {
        panic!("fixture should parse to a root");
    };
    let Some(block) = root.children.get(1) else {
        panic!("the second block should exist");
    };
    first_text(block)
        .cloned()
        .expect("the second block should contain text")
}

/// Return the location of every `Requires` occurrence in the second block.
fn requires_locations(source: &str, mapping_source: Option<&str>) -> Vec<SourceLocation> {
    let text = node_text(source);
    let mut locations = Vec::new();
    let mut search_start = 0usize;
    while let Some(relative) = text
        .value
        .get(search_start..)
        .and_then(|remainder| remainder.find("Requires"))
    {
        let start = search_start + relative;
        let location = source_location_at(&text, mapping_source, start..start + 8)
            .expect("a keyword in the node should have a location");
        locations.push(location);
        search_start = start + 8;
    }
    locations
}

#[test]
fn decoded_entity_occurrences_map_to_distinct_source_columns() {
    let source = "Intro.\n\nRequ&#105;res none. Requires none.\n";
    assert_eq!(
        requires_locations(source, Some(source)),
        vec![
            SourceLocation { line: 3, column: 1 },
            SourceLocation {
                line: 3,
                column: 21
            }
        ],
        "each keyword should point at its own distinct source column"
    );
}

#[test]
fn escaped_prefix_maps_to_its_decoded_value_position() {
    let source = "Intro.\n\n\\*Requires none.\n";
    assert_eq!(
        requires_locations(source, Some(source)),
        vec![SourceLocation { line: 3, column: 3 }],
        "the backslash escape should map the decoded prefix to its source bytes"
    );
}

#[test]
fn multibyte_prefix_uses_byte_columns() {
    let source = "Intro.\n\nα Requires none.\n";
    let locations = requires_locations(source, Some(source));
    let fallback = requires_locations(source, None);
    assert_eq!(
        locations,
        vec![SourceLocation { line: 3, column: 4 }],
        "the column should count the two UTF-8 bytes of α before the keyword"
    );
    assert_eq!(
        fallback, locations,
        "the fallback should count bytes in the decoded value as well"
    );
}

#[test]
fn tab_prefix_uses_markdown_expanded_columns() {
    let source = "Intro.\n\nA\tRequires none.\n";
    assert_eq!(
        requires_locations(source, Some(source)),
        vec![SourceLocation { line: 3, column: 5 }],
        "a tab should advance to the next four-byte tab stop"
    );
}

#[test]
fn blockquote_continuation_markers_map_to_source_columns() {
    let cases = [
        (
            "Intro.\n\n> Requires none.\n> Requires none.\n",
            [
                SourceLocation { line: 3, column: 3 },
                SourceLocation { line: 4, column: 3 },
            ],
        ),
        (
            "Intro.\n\n> > Requires none.\n> > Requires none.\n",
            [
                SourceLocation { line: 3, column: 5 },
                SourceLocation { line: 4, column: 5 },
            ],
        ),
        (
            "Intro.\n\n> Requires none.\n> &#32;Requires none.\n",
            [
                SourceLocation { line: 3, column: 3 },
                SourceLocation { line: 4, column: 8 },
            ],
        ),
        (
            "Intro.\n\n> > Requires none.\n> > &#32;Requires none.\n",
            [
                SourceLocation { line: 3, column: 5 },
                SourceLocation {
                    line: 4,
                    column: 10,
                },
            ],
        ),
        (
            "Intro.\n\nRequires none.\n  &#32;Requires none.\n",
            [
                SourceLocation { line: 3, column: 1 },
                SourceLocation { line: 4, column: 8 },
            ],
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(
            requires_locations(source, Some(source)),
            expected,
            "both keywords should follow their source prefixes: {source:?}"
        );
    }
}

#[test]
fn stripped_continuation_whitespace_precedes_decoded_references() {
    let cases = [
        (
            "Intro.\n\n> Requires none.\n>\tRequires none.\n",
            [
                SourceLocation { line: 3, column: 3 },
                SourceLocation { line: 4, column: 5 },
            ],
        ),
        (
            "Intro.\n\n> Requires none.\n>\t&#9;Requires none.\n",
            [
                SourceLocation { line: 3, column: 3 },
                SourceLocation { line: 4, column: 9 },
            ],
        ),
        (
            "Intro.\n\n> Requires none.\n> \t&#32;Requires none.\n",
            [
                SourceLocation { line: 3, column: 3 },
                SourceLocation {
                    line: 4,
                    column: 10,
                },
            ],
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(
            requires_locations(source, Some(source)),
            expected,
            "raw tab prefixes should not consume decoded references: {source:?}"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        .. ProptestConfig::default()
    })]

    /// The continuation line's indentation is stripped from the text value,
    /// so the value alone would place the token too early. The reported
    /// column must come from the source line instead.
    #[test]
    fn wrapped_token_reports_its_source_column(
        indent in 0usize..4,
        token in prop_oneof![Just("1.1.1"), Just("12.3.4"), Just("2.0.7")],
        prefix in "[a-z]{1,12}",
        line_ending in prop_oneof![Just("\n"), Just("\r\n")],
    ) {
        let padding = " ".repeat(indent);
        // The clause carries text before its first token so a mapping that
        // assumed the token opened the line cannot pass, and the line
        // ending varies because CRLF shifts nothing but the trailing byte
        // of each line the locator walks.
        let source = format!(
            concat!(
                "Intro.{line_ending}{line_ending}",
                "Requires {prefix} {token}{line_ending}",
                "{padding}and {token}.{line_ending}",
            ),
            prefix = prefix.as_str(),
            token = token,
            padding = padding,
            line_ending = line_ending,
        );
        let text = node_text(&source);
        let start = second_occurrence(&text.value, token)
            .expect("the generated clause should repeat its token");
        let location = source_location_at(&text, Some(&source), start..start + token.len())
            .expect("a token inside the node's span should have a location");
        prop_assert_eq!(location.line, 4);
        prop_assert_eq!(location.column, indent + 5);
    }
}
