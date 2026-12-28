//! Unit tests for invisible blocks, including comment-only HTML.
//!
//! HTML comments carry tooling directives such as
//! `markdownlint-disable-next-line` or a `roadmap:end` marker. They render
//! nothing, so the export skips them exactly as it skips a thematic break,
//! while visible HTML keeps failing with a source location.

use markdown::mdast::{Html, Node};
use rstest::rstest;

use super::{anchors, at, list_item, markdown, markdown_nodes, task};
use crate::roadmap::export::{
    blocks::{list_item_entries, task_content},
    invisible::is_invisible_block,
    region::{entries, step_content},
};

#[test]
fn entries_skip_comment_only_html_blocks() {
    let source = concat!(
        "<!-- markdownlint-disable-next-line MD013 -->\n",
        "Intro paragraph.\n\n",
        "<!-- roadmap:end -->\n",
    );

    let exported = entries(&markdown_nodes(source)).expect("comments should export silently");

    assert_eq!(
        exported.len(),
        1,
        "the comment blocks should contribute no entries: {exported:?}"
    );
    assert_eq!(
        at(&exported, 0).value.as_deref(),
        Some("Intro paragraph."),
        "the paragraph beside the comments should survive"
    );
}

#[test]
fn step_content_skips_a_comment_before_the_question() {
    let source = concat!("<!-- roadmap:start -->\n\n", "What is it?\n");

    let (question, exported) =
        step_content(&markdown_nodes(source)).expect("comments should export silently");

    assert_eq!(
        question.as_deref(),
        Some("What is it?"),
        "the question should still be the first unlabelled paragraph"
    );
    assert!(
        exported.is_empty(),
        "a comment should not become an entry: {exported:?}"
    );
}

#[test]
fn task_content_skips_comments_in_the_task_body() {
    let source = concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  <!-- roadmap:end -->\n\n",
        "  Body paragraph.\n",
    );

    let (exported, _) =
        task_content(&task(source), &anchors(source)).expect("comment should export silently");

    assert_eq!(
        exported.len(),
        1,
        "the comment should contribute no entry: {exported:?}"
    );
    assert_eq!(
        at(&exported, 0).value.as_deref(),
        Some("Body paragraph."),
        "the body paragraph beside the comment should survive"
    );
}

#[test]
fn task_content_skips_a_comment_between_checkbox_details() {
    let source = concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Task one.\n",
        "  - [ ] Detail one.\n\n",
        "    <!-- roadmap:end -->\n\n",
        "    - [ ] Nested detail.\n",
    );

    let (_, details) =
        task_content(&task(source), &anchors(source)).expect("comment should export silently");

    assert_eq!(
        details.len(),
        1,
        "the comment should not become a detail: {details:?}"
    );
    assert_eq!(
        at(&at(&details, 0).details, 0).title,
        "Nested detail.",
        "the nested detail below the comment should survive"
    );
}

/// HTML that is not a comment, or a comment mixed with markup, keeps failing
/// with its source location rather than disappearing from the export.
#[rstest]
#[case::element("<div>content</div>\n", "unsupported block in phase or step content")]
#[case::comment_then_element(
    "<!-- note -->\n\n<div>content</div>\n",
    "unsupported block in phase or step content"
)]
#[case::unterminated_comment("<!-- open\n", "unsupported block in phase or step content")]
fn entries_reject_visible_html(#[case] source: &str, #[case] expected_message: &str) {
    let error = entries(&markdown_nodes(source)).expect_err("visible HTML should be rejected");

    assert!(
        error.to_string().contains(expected_message),
        "unexpected error: {error}"
    );
}

/// A comment-only bullet renders nothing and has no clause, so it contributes
/// no entry rather than an empty one.
#[test]
fn a_bullet_of_only_comments_contributes_no_entry() {
    let item = list_item("- <!-- roadmap:end -->\n");

    let entries = list_item_entries(&item).expect("a comment-only bullet should be inert");

    assert!(
        entries.is_empty(),
        "a comment-only bullet should export nothing: {entries:?}"
    );
}

/// A comment leading a bullet does not displace the paragraph that owns the
/// clause, so the bullet keeps its label and value.
#[test]
fn a_comment_before_a_bullet_paragraph_does_not_steal_its_clause() {
    let item = list_item(concat!("- <!-- roadmap:end -->\n", "  Label: value.\n",));

    let entries = list_item_entries(&item).expect("the bullet should keep its paragraph");

    assert_eq!(entries.len(), 1, "the bullet should export one entry");
    assert_eq!(
        at(&entries, 0).key.as_deref(),
        Some("Label"),
        "the paragraph after the comment should own the clause"
    );
    assert_eq!(
        at(&entries, 0).value.as_deref(),
        Some("value."),
        "the paragraph after the comment must retain its value"
    );
}

#[rstest]
#[case::single("<!-- note -->")]
#[case::surrounding_space("  <!-- note -->  ")]
#[case::two_comments("<!-- one -->\n<!-- two -->")]
#[case::multiline("<!--\n  multi-line\n  note\n-->")]
#[case::trailing_whitespace("<!-- note -->\n\n")]
fn comment_only_html_is_invisible(#[case] source: &str) {
    let html = html_node(source);

    assert!(
        is_invisible_block(&html),
        "comment-only HTML should be invisible: {source:?}"
    );
}

#[rstest]
#[case::element("<div>content</div>")]
#[case::comment_with_element("<!-- note --><div>")]
#[case::element_then_comment("<div><!-- note --></div>")]
#[case::unterminated("<!-- open")]
#[case::abrupt_empty("<!-->")]
#[case::abrupt_empty_then_markup("<!--><div>content</div><!-- tail -->")]
#[case::abrupt_dash_empty("<!--->")]
#[case::bang_close_then_markup("<!-- note --!><div>content</div><!-- tail -->")]
#[case::bang_close_alone("<!-- note --!>")]
#[case::empty("")]
fn visible_or_malformed_html_is_not_invisible(#[case] source: &str) {
    let html = html_node(source);

    assert!(
        !is_invisible_block(&html),
        "visible HTML should stay visible: {source:?}"
    );
}

#[test]
fn thematic_break_is_invisible() {
    let node = markdown("---\n")
        .into_iter()
        .next()
        .expect("a thematic break should parse");

    assert!(
        is_invisible_block(&node),
        "a thematic break contributes no value"
    );
}

/// Build an HTML block node carrying exactly the supplied source.
fn html_node(source: &str) -> Node {
    Node::Html(Html {
        value: source.to_owned(),
        position: None,
    })
}
