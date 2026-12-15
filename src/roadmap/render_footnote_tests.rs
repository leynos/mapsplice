//! Round-trip rendering of GFM footnote references and definitions.
//!
//! A citation is content, not structure: the renderer must return the exact
//! source it was given, whatever marker spelling or definition placement the
//! author used. These cases keep that promise separate from the general
//! renderer suite so both modules stay within the repository's file-size limit.

use markdown::mdast::Node;
use rstest::rstest;

use super::render_roadmap;
use crate::roadmap::parse_roadmap;

/// Footnote references and definitions survive a parse/render round trip at
/// every position the grammar accepts them.
#[rstest]
#[case::task_title_and_trailing_definition(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cited task.[^1]\n\n",
    "[^1]: Background reference.\n",
))]
#[case::phase_and_step_titles(concat!(
    "# Roadmap\n\n",
    "## 1. Cited phase.[^1]\n\n",
    "### 1.1. Cited step.[^2]\n\n",
    "- [ ] 1.1.1. Task.\n\n",
    "[^1]: Phase note.\n\n",
    "[^2]: Step note.\n",
))]
#[case::task_body_and_indented_definition(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Task.[^1]\n\n",
    "  A cited body sentence.[^2]\n\n",
    "  [^2]: Definition owned by the task.\n",
))]
#[case::worded_label(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cites a source.[^background]\n\n",
    "[^background]: A worded reference.\n",
))]
#[case::multi_paragraph_definition(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Task.[^1]\n\n",
    "[^1]: First paragraph.\n\n",
    "    Second paragraph.\n",
))]
#[case::entity_bearing_label(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cites a source.[^a&amp;b]\n\n",
    "[^a&amp;b]: An entity-bearing reference.\n",
))]
#[case::mixed_case_label(concat!(
    "# Roadmap\n\n",
    "## 1. Cited phase.[^Background]\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cites a source.[^Background]\n\n",
    "[^Background]: A mixed-case reference.\n",
))]
#[case::unicode_case_label(concat!(
    "# Roadmap\n\n",
    "## 1. Cited phase.[^É]\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cites a source.[^É]\n\n",
    "[^É]: A Unicode-case reference.\n",
))]
#[case::sharp_s_label(concat!(
    "# Roadmap\n\n",
    "## 1. Cited phase.[^ß]\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cites a source.[^ß]\n\n",
    "[^ß]: A reference whose identifier normalizes to `ss`.\n",
))]
#[case::escaped_label(concat!(
    "# Roadmap\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Cites a source.[^a\\+b]\n\n",
    "[^a\\+b]: An escape-bearing reference.\n",
))]
fn footnote_citations_round_trip_byte_exact(#[case] source: &str) {
    let roadmap = parse_roadmap(source).expect("a cited roadmap should parse");

    let rendered = render_roadmap(&roadmap).expect("a cited roadmap should render");

    assert_eq!(
        rendered, source,
        "citations must survive rendering byte for byte"
    );
}

/// A reference and its definition stay connected after a canonical rewrite.
///
/// The `markdown` crate decodes `label` but matches footnotes on the raw
/// `identifier`. Rendering the decoded `a&b` would disconnect the reference
/// from its unchanged `[^a&amp;b]:` definition, so a reparse-and-render must
/// still produce the original source after the document is rewritten.
#[test]
fn entity_bearing_reference_reparses_into_the_same_citation() {
    let source = concat!(
        "## 1. Phase one [^a&amp;b]\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Cites a source.[^a&amp;b]\n\n",
        "[^a&amp;b]: An entity-bearing reference.\n",
    );
    let roadmap = parse_roadmap(source).expect("a cited roadmap should parse");

    let rendered = render_roadmap(&roadmap).expect("a cited roadmap should render");
    let reparsed = parse_roadmap(&rendered).expect("the rendered roadmap should reparse");
    let rendered_again = render_roadmap(&reparsed).expect("the reparsed roadmap should render");

    assert_eq!(
        rendered, source,
        "the raw identifier must survive rendering, not the decoded label"
    );
    assert_eq!(
        rendered_again, rendered,
        "a second render must not change the citation"
    );
}

/// A citation with an upper-case entity label stays matched after a canonical
/// render even though the label case-folds.
///
/// Canonical inline rendering case-folds the reference's identifier, so
/// `[^A&amp;B]` renders as its identifier `[^a&amp;b]` while the definition keeps
/// `[^A&amp;B]:`. Matching is case-insensitive, so the reference still resolves
/// to that definition: the render is not byte-exact, which is how plain title
/// text already normalizes an entity, but it never disconnects the citation.
#[test]
fn upper_case_entity_reference_stays_matched_across_a_render() {
    let source = concat!(
        "## 1. Phase one [^A&amp;B]\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Cites a source.[^A&amp;B]\n\n",
        "[^A&amp;B]: An entity-bearing reference.\n",
    );
    let roadmap = parse_roadmap(source).expect("a cited roadmap should parse");

    let rendered = render_roadmap(&roadmap).expect("a cited roadmap should render");
    let reparsed = parse_roadmap(&rendered).expect("the rendered roadmap should reparse");
    let rendered_again = render_roadmap(&reparsed).expect("the reparsed roadmap should render");

    assert_eq!(
        rendered_again, rendered,
        "a later render must not drift the citation further"
    );
    assert!(
        rendered.contains("[^a&amp;b]") && rendered.contains("[^A&amp;B]:"),
        "the reference must keep matching its definition by identifier:\n{rendered}"
    );
}

/// When preserved source is unavailable, a definition is rendered canonically.
///
/// Each of the definition's paragraphs stays separate across a reparse, and the
/// opener carries the spelling a reparse will still match: the raw `identifier`
/// for entity- or escape-bearing labels, and the written `label` when it differs
/// only by case. This drives `render_footnote_definition` and
/// `markdown_footnote_label` directly, which the byte-exact cases do not reach
/// because they reuse preserved source.
#[rstest]
#[case::numeric("1", "1", "[^1]:")]
#[case::mixed_case_keeps_label("Background", "background", "[^Background]:")]
#[case::entity_keeps_identifier("a&b", "a&amp;b", "[^a&amp;b]:")]
#[case::escaped_bracket_keeps_identifier("a]b", "a\\]b", "[^a\\]b]:")]
fn canonical_definition_keeps_paragraphs_separate_and_matches_its_reference(
    #[case] label: &str,
    #[case] identifier: &str,
    #[case] expected_opener: &str,
) {
    let definition = Node::FootnoteDefinition(markdown::mdast::FootnoteDefinition {
        children: vec![
            Node::Paragraph(markdown::mdast::Paragraph {
                children: vec![Node::Text(markdown::mdast::Text {
                    value: "First paragraph.".to_owned(),
                    position: None,
                })],
                position: None,
            }),
            Node::Paragraph(markdown::mdast::Paragraph {
                children: vec![Node::Text(markdown::mdast::Text {
                    value: "Second paragraph.".to_owned(),
                    position: None,
                })],
                position: None,
            }),
        ],
        identifier: identifier.to_owned(),
        label: Some(label.to_owned()),
        position: None,
    });

    let rendered = super::render_block(&definition, 0).expect("a definition should render");

    assert_eq!(
        rendered,
        format!("{expected_opener}\n    First paragraph.\n\n    Second paragraph."),
        "the identifier {identifier:?} must stay matched and the paragraphs kept apart"
    );
}

/// A one-paragraph definition renders compactly on the opener's line.
#[test]
fn canonical_single_paragraph_definition_stays_on_one_line() {
    let definition = Node::FootnoteDefinition(markdown::mdast::FootnoteDefinition {
        children: vec![Node::Paragraph(markdown::mdast::Paragraph {
            children: vec![Node::Text(markdown::mdast::Text {
                value: "Background.".to_owned(),
                position: None,
            })],
            position: None,
        })],
        identifier: "note".to_owned(),
        label: Some("note".to_owned()),
        position: None,
    });

    let rendered = super::render_block(&definition, 0).expect("a definition should render");

    assert_eq!(
        rendered, "[^note]: Background.",
        "a one-paragraph definition must stay on the opener line"
    );
}

/// Rendering a definition at an outer indent adds that indent to every line.
#[test]
fn canonical_definition_honours_outer_indent() {
    let definition = Node::FootnoteDefinition(markdown::mdast::FootnoteDefinition {
        children: vec![Node::Paragraph(markdown::mdast::Paragraph {
            children: vec![Node::Text(markdown::mdast::Text {
                value: "Background.".to_owned(),
                position: None,
            })],
            position: None,
        })],
        identifier: "note".to_owned(),
        label: Some("note".to_owned()),
        position: None,
    });

    let rendered = super::render_block(&definition, 2).expect("a definition should render");

    assert_eq!(
        rendered, "  [^note]: Background.",
        "an outer indent must prefix the whole definition"
    );
}

/// A canonically rendered definition must reparse into the same two paragraphs,
/// which a blank line between blocks is what guarantees.
#[test]
fn canonical_definition_reparses_into_two_paragraphs() {
    let source = "[^1]: First paragraph.\n\n    Second paragraph.\n";
    let roadmap = parse_roadmap(&format!("## 1. Phase one\n\n{source}")).expect("phase parses");
    let definition = roadmap
        .phases
        .first()
        .and_then(|phase| phase.body.nodes().first())
        .cloned()
        .expect("the phase body should hold the definition");

    let rendered = super::render_block(&definition, 0).expect("a definition should render");
    let reparsed = markdown::to_mdast(&rendered, &markdown::ParseOptions::gfm())
        .expect("rendered definition parses");
    let reparsed_definition = reparsed.children().and_then(|children| children.first());
    let paragraph_count = reparsed_definition
        .and_then(Node::children)
        .map_or(0, |children| {
            children
                .iter()
                .filter(|node| matches!(node, Node::Paragraph(_)))
                .count()
        });
    assert_eq!(
        paragraph_count, 2,
        "the blank separator must keep both paragraphs distinct"
    );
}

/// A one-paragraph definition that opens a list item stays compact across a
/// reparse, and both items survive.
///
/// The item's first block is rendered after the marker; a one-paragraph
/// definition keeps the `1. [^note]: body` form on the marker line, so both the
/// first and the following item must still reparse as two items.
#[test]
fn definition_as_first_list_item_block_stays_compact() {
    let source = concat!(
        "Intro.\n\n",
        "1. [^note]: Citation body.\n\n",
        "3. Other item.\n",
    );
    let parsed =
        markdown::to_mdast(source, &markdown::ParseOptions::gfm()).expect("fixture should parse");
    let Node::Root(document) = parsed else {
        panic!("a document parses into a root node");
    };
    let list = document
        .children
        .iter()
        .find_map(|node| match node {
            Node::List(list) => Some(list),
            _ => None,
        })
        .expect("the fixture should contain a list");

    let rendered = super::render_list(list, 0).expect("the list should render");
    let reparsed = markdown::to_mdast(&format!("{rendered}\n"), &markdown::ParseOptions::gfm())
        .expect("the rendered list should reparse");

    let items = reparsed
        .children()
        .and_then(|children| children.first())
        .and_then(Node::children)
        .map_or(0, Vec::len);
    assert_eq!(
        items, 2,
        "both list items must survive a definition opening the first one:\n{rendered}"
    );
    assert!(
        rendered.contains("1. [^note]: Citation body."),
        "a one-paragraph definition must stay on the marker line:\n{rendered}"
    );
}

/// A multi-paragraph definition opening a list item indents every continuation
/// line by the marker width, so the item and its definition reparse intact.
///
/// The list is built directly, because a two-paragraph definition as an item's
/// first block is awkward to spell as Markdown; this exercises the continuation
/// path in `render_first_item_block` that the compact case does not reach.
#[test]
fn multi_block_definition_as_first_list_item_block_indents_continuations() {
    let paragraph = |text: &str| {
        Node::Paragraph(markdown::mdast::Paragraph {
            children: vec![Node::Text(markdown::mdast::Text {
                value: text.to_owned(),
                position: None,
            })],
            position: None,
        })
    };
    let definition = Node::FootnoteDefinition(markdown::mdast::FootnoteDefinition {
        children: vec![paragraph("Citation body."), paragraph("Second paragraph.")],
        identifier: "note".to_owned(),
        label: Some("note".to_owned()),
        position: None,
    });
    let item = Node::ListItem(markdown::mdast::ListItem {
        children: vec![definition],
        position: None,
        spread: false,
        checked: None,
    });
    let list = markdown::mdast::List {
        children: vec![item],
        position: None,
        ordered: true,
        start: Some(1),
        spread: false,
    };

    let rendered = super::render_list(&list, 0).expect("the list should render");

    assert!(
        rendered.contains("1. [^note]:\n       Citation body.\n\n       Second paragraph."),
        "every continuation line must be indented by the marker width:\n{rendered}"
    );
    let reparsed = markdown::to_mdast(&format!("{rendered}\n"), &markdown::ParseOptions::gfm())
        .expect("the rendered list should reparse");
    let definitions = reparsed
        .children()
        .and_then(|children| children.first())
        .and_then(Node::children)
        .and_then(|items| items.first())
        .and_then(Node::children)
        .map_or(0, |children| {
            children
                .iter()
                .filter(|node| matches!(node, Node::FootnoteDefinition(_)))
                .count()
        });
    assert_eq!(
        definitions, 1,
        "the definition must reparse nested under the first item:\n{rendered}"
    );
}
