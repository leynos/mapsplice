//! Reparse canonical images to verify every decoded field and its boundaries.

use markdown::mdast::{Image, Node};
use rstest::rstest;

use super::{render_inline, render_inline_export};

#[rstest]
#[case::empty("", "", None)]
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
