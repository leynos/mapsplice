//! Generated checks that a wrapped token reports its source coordinates.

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

/// Return the first text node of the document's second block.
fn node_text(source: &str) -> Text {
    let Node::Root(root) = to_mdast(source, &ParseOptions::gfm()).expect("fixture should parse")
    else {
        panic!("fixture should parse to a root");
    };
    let Some(Node::Paragraph(paragraph)) = root.children.get(1) else {
        panic!("the second block should be a paragraph");
    };
    let Some(Node::Text(text)) = paragraph.children.first() else {
        panic!("the paragraph should start with text");
    };
    text.clone()
}

#[test]
fn decoded_entity_occurrences_map_to_distinct_source_columns() {
    let source = "Intro.\n\nRequ&#105;res none. Requires none.\n";
    let text = node_text(source);
    let first = text
        .value
        .find("Requires")
        .expect("decoded text should contain the first keyword");
    let second = second_occurrence(&text.value, "Requires")
        .expect("decoded text should contain the second keyword");

    let first_location = source_location_at(&text, Some(source), first..first + 8)
        .expect("the first keyword should have a location");
    let second_location = source_location_at(&text, Some(source), second..second + 8)
        .expect("the second keyword should have a location");

    assert_eq!(
        first_location,
        SourceLocation { line: 3, column: 1 },
        "the entity-encoded keyword should point at its own source column"
    );
    assert_eq!(
        second_location,
        SourceLocation {
            line: 3,
            column: 21
        },
        "the literal keyword should point at its own source column"
    );
}

#[test]
fn escaped_prefix_maps_to_its_decoded_value_position() {
    let source = "Intro.\n\n\\*Requires none.\n";
    let text = node_text(source);
    let keyword = text
        .value
        .find("Requires")
        .expect("decoded text should contain the keyword");
    let location = source_location_at(&text, Some(source), keyword..keyword + 8)
        .expect("the keyword should have a location");

    assert_eq!(
        location,
        SourceLocation { line: 3, column: 3 },
        "the backslash escape should map the decoded prefix to its source bytes"
    );
}

#[test]
fn multibyte_prefix_uses_byte_columns() {
    let source = "Intro.\n\nα Requires none.\n";
    let text = node_text(source);
    let keyword = text
        .value
        .find("Requires")
        .expect("decoded text should contain the keyword");
    let location = source_location_at(&text, Some(source), keyword..keyword + 8)
        .expect("the keyword should have a location");
    let fallback = source_location_at(&text, None, keyword..keyword + 8)
        .expect("the keyword should have a fallback location");

    assert_eq!(
        location,
        SourceLocation { line: 3, column: 4 },
        "the column should count the two UTF-8 bytes of α before the keyword"
    );
    assert_eq!(
        fallback, location,
        "the fallback should count bytes in the decoded value as well"
    );
}

#[test]
fn tab_prefix_uses_markdown_expanded_columns() {
    let source = "Intro.\n\nA\tRequires none.\n";
    let text = node_text(source);
    let keyword = text
        .value
        .find("Requires")
        .expect("decoded text should contain the keyword");
    let location = source_location_at(&text, Some(source), keyword..keyword + 8)
        .expect("the keyword should have a location");

    assert_eq!(
        location,
        SourceLocation { line: 3, column: 5 },
        "a tab should advance to the next four-byte tab stop"
    );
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
