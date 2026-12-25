//! Reparse canonical images to verify every decoded field and its boundaries.

use markdown::mdast::{Image, Node};
use rstest::rstest;

use super::{render_inline, render_inline_export};

#[rstest]
#[case::empty("", "", None)]
#[case::pipes("A|B", "a|b.png", Some("Left|right"))]
#[case::plain("Diagram", "assets/figure.png", Some("Figure 1"))]
#[case::delimiters(
    r"A [plot] *with* \ and &amp; <tags>",
    r"folder/a )<b>\c?x=&amp;",
    Some(r#"A "title" with \ and &amp;"#)
)]
#[case::line_endings("line\nbreak", "a\nb", Some("multi\r\nline"))]
fn image_round_trips_as_one_inline_node(
    #[case] alt: &str,
    #[case] url: &str,
    #[case] title: Option<&str>,
) {
    let image = Node::Image(Image {
        alt: alt.to_owned(),
        url: url.to_owned(),
        title: title.map(str::to_owned),
        position: None,
    });
    let nodes = std::slice::from_ref(&image);
    let rendered = render_inline(nodes).expect("a canonical image should render");
    let parsed = markdown::to_mdast(&rendered, &markdown::ParseOptions::gfm())
        .expect("canonical image Markdown should reparse");
    let Some([Node::Paragraph(paragraph)]) = parsed.children().map(Vec::as_slice) else {
        panic!("expected one paragraph for {rendered:?}, got {parsed:?}");
    };
    let [Node::Image(actual)] = paragraph.children.as_slice() else {
        panic!("expected one image for {rendered:?}, got {paragraph:?}");
    };
    assert_eq!(actual.alt, alt, "alternative text changed in {rendered:?}");
    assert_eq!(actual.url, url, "image destination changed in {rendered:?}");
    assert_eq!(
        actual.title.as_deref(),
        title,
        "image title changed in {rendered:?}"
    );
    assert!(
        render_inline_export(nodes).is_err(),
        "canonical image support must not expand the export contract"
    );
}

#[test]
fn inline_html_still_fails_closed() {
    let html = Node::Html(markdown::mdast::Html {
        value: "<span>".to_owned(),
        position: None,
    });
    let error = render_inline(&[html]).expect_err("raw inline HTML must remain unsupported");
    assert!(
        error.to_string().contains("unsupported inline node `html`"),
        "expected the inline HTML diagnostic, got {error}"
    );
}

/// Exercise canonical list rendering without the preserved source shortcut.
#[test]
fn nested_definition_renders_an_image_without_source() {
    let source = "- Body.[^n]\n\n  [^n]: ![Map](<a b.png> 'Plan')";
    let options = markdown::ParseOptions::gfm();
    let parsed = markdown::to_mdast(source, &options).expect("nested image should parse");
    let Some([list @ Node::List(_)]) = parsed.children().map(Vec::as_slice) else {
        panic!("expected one list, got {parsed:?}");
    };
    let rendered = super::super::render_block(list, 0).expect("nested image should render");
    assert_eq!(
        rendered, "- Body.[^n]\n\n  [^n]: ![Map](<a b.png> \"Plan\")",
        "the image must stay inside the definition and its list item"
    );
}

/// Escaped pipes in image fields must stay inside the first GFM table cell.
#[test]
fn image_pipes_preserve_the_adjacent_table_cell() {
    let source = concat!(
        "| Map | Note |\n",
        "| --- | --- |\n",
        r#"| ![A\|B](<a\|b.png> "Left\|right") | keep |"#,
    );
    let options = markdown::ParseOptions::gfm();
    let parsed = markdown::to_mdast(source, &options).expect("image table should parse");
    let Some([table @ Node::Table(_)]) = parsed.children().map(Vec::as_slice) else {
        panic!("expected a GFM table, got {parsed:?}");
    };
    let rendered = super::super::render_block(table, 0).expect("image table should render");
    let reparsed = markdown::to_mdast(&rendered, &options).expect("image table should reparse");
    let Some([Node::Table(actual)]) = reparsed.children().map(Vec::as_slice) else {
        panic!("expected one table after rendering {rendered:?}");
    };
    let [_, Node::TableRow(row)] = actual.children.as_slice() else {
        panic!("expected a header and one data row in {rendered:?}");
    };
    let [Node::TableCell(first), second @ Node::TableCell(_)] = row.children.as_slice() else {
        panic!("expected exactly two cells in {rendered:?}");
    };
    let [Node::Image(image)] = first.children.as_slice() else {
        panic!("expected an intact image in the first cell of {rendered:?}");
    };
    assert_eq!(image.alt, "A|B", "alternative text changed in {rendered:?}");
    assert_eq!(image.url, "a|b.png", "destination changed in {rendered:?}");
    assert_eq!(
        image.title.as_deref(),
        Some("Left|right"),
        "image title changed in {rendered:?}"
    );
    assert_eq!(
        second.to_string(),
        "keep",
        "adjacent note lost in {rendered:?}"
    );
}

const CITED_PREAMBLE: &str = concat!(
    "# Roadmap\n\n",
    "- Map.[^n] Requires 2.1.1.\n\n",
    "  [^n]: ![Atlas](<a b.png> 'Plan')\n\n",
    "## 1. Old\n\n### 1.1. Old step\n\n- [ ] 1.1.1. Remove.\n\n",
    "## 2. Next\n\n### 2.1. Next step\n\n- [ ] 2.1.1. Keep.\n",
);

/// A dependency edit must still emit the nested image when the owning document
/// is unavailable. The original single-quoted title distinguishes source reuse
/// from the canonical renderer's double-quoted title.
#[test]
fn dependency_rewrite_renders_a_nested_image_without_document_source() {
    use crate::roadmap::{
        RoadmapOperation,
        apply_command,
        parse_anchor,
        parse_roadmap,
        render_roadmap,
    };

    let mut roadmap = parse_roadmap(CITED_PREAMBLE).expect("the cited preamble should parse");
    // Retain the block cache so that the real rewrite must invalidate the list.
    let mut preamble = std::mem::take(&mut roadmap.preamble);
    roadmap
        .preamble
        .append_nodes_with_source(preamble.take_nodes_with_source());
    assert!(
        roadmap.preamble.source().is_none(),
        "document source must be absent"
    );
    let operation = RoadmapOperation::Delete {
        anchor: parse_anchor("1").expect("phase anchor should parse"),
    };
    let count =
        apply_command(&mut roadmap, operation, None).expect("phase deletion should succeed");
    assert_eq!(count, 1, "the preamble dependency must be rewritten once");
    let rendered = render_roadmap(&roadmap).expect("the rewritten list should render canonically");
    assert!(
        rendered.contains("Requires 1.1.1."),
        "dependency did not move in {rendered:?}"
    );
    assert!(
        rendered.contains(r#""Plan""#),
        "expected a canonical title in {rendered:?}"
    );
    let reparsed = parse_roadmap(&rendered).expect("the rewritten roadmap should reparse");
    let image = nested_preamble_image(reparsed.preamble.nodes())
        .expect("expected the image inside the list's footnote");
    assert_eq!(image.url, "a b.png", "the image destination changed");
    assert_eq!(image.alt, "Atlas", "the alternative text changed");
    assert_eq!(
        image.title.as_deref(),
        Some("Plan"),
        "the image title changed"
    );
}

/// Locate the image only in the definition belonging to the preamble list item.
fn nested_preamble_image(nodes: &[Node]) -> Option<&Image> {
    let list = nodes.iter().find(|node| matches!(node, Node::List(_)))?;
    let item = list.children()?.first()?;
    let definition = item
        .children()?
        .iter()
        .find(|node| matches!(node, Node::FootnoteDefinition(_)))?;
    let paragraph = definition.children()?.first()?;
    match paragraph.children()?.as_slice() {
        [Node::Image(image)] => Some(image),
        _ => None,
    }
}
