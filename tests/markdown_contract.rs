//! Contract tests for the pinned `markdown` parser.
//!
//! `mapsplice` trusts documented `markdown` 1.0.0 fields: mdast node kinds,
//! `Position` byte offsets and columns, `ListItem::checked`, `List::ordered`
//! and `Text::value` decoding. The parser is an external dependency, so these
//! tests pin the behaviour the roadmap parser relies on instead of proving the
//! dependency. A failure here means the dependency's semantics changed and the
//! adapter relation in `docs/verification.md` needs review.

use markdown::{
    ParseOptions,
    mdast::{List, ListItem, Node, Root, Text},
    to_mdast,
    unist::Position,
};

/// Parse one GFM document and return its mdast root.
fn parse(source: &str) -> Root {
    let Node::Root(root) =
        to_mdast(source, &ParseOptions::gfm()).expect("contract fixture should parse")
    else {
        panic!("a Markdown document must parse into a root node");
    };
    root
}

/// Return the top-level lists of a document.
fn top_level_lists(root: &Root) -> Vec<&List> {
    root.children
        .iter()
        .filter_map(|node| match node {
            Node::List(list) => Some(list),
            _ => None,
        })
        .collect()
}

/// Return the list items of a list.
fn items(list: &List) -> Vec<&ListItem> {
    list.children
        .iter()
        .filter_map(|node| match node {
            Node::ListItem(item) => Some(item),
            _ => None,
        })
        .collect()
}

/// Return the first text node below an item's opening paragraph.
fn head_text(item: &ListItem) -> &Text {
    let Some(Node::Paragraph(paragraph)) = item.children.first() else {
        panic!("a checklist item must open with a paragraph");
    };
    let Some(Node::Text(text)) = paragraph.children.first() else {
        panic!("the opening paragraph must start with plain text");
    };
    text
}

/// Return the source slice named by a position.
fn slice<'source>(source: &'source str, position: &Position) -> &'source str {
    source
        .get(position.start.offset..position.end.offset)
        .expect("parser positions must be ordered character boundaries")
}

/// Return the opening paragraph position of an item.
fn paragraph_position(item: &ListItem) -> &Position {
    let Some(Node::Paragraph(paragraph)) = item.children.first() else {
        panic!("a checklist item must open with a paragraph");
    };
    paragraph
        .position
        .as_ref()
        .expect("a parsed paragraph must carry a position")
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn same_marker_items_share_one_list() {
    let source = "- [ ] 1.1.1. One\n- [ ] 1.1.2. Two\n";
    let root = parse(source);
    let lists = top_level_lists(&root);

    assert_eq!(
        lists.len(),
        1,
        "two items with the same marker must share one list"
    );
    assert_eq!(
        items(lists[0]).len(),
        2,
        "the shared list must contain both items"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn changing_the_bullet_marker_starts_a_second_list() {
    let source = "- [ ] 1.1.1. One\n* [ ] 1.1.2. Two\n";
    let root = parse(source);
    let lists = top_level_lists(&root);

    assert_eq!(
        lists.len(),
        2,
        "changing the bullet marker must split the list; the classifier may therefore treat each \
         list independently"
    );
    assert_eq!(
        head_text(items(lists[0])[0]).value,
        "1.1.1. One",
        "the first marker group must retain its item"
    );
    assert_eq!(
        head_text(items(lists[1])[0]).value,
        "1.1.2. Two",
        "the second marker group must retain its item"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn a_blank_line_between_same_marker_items_keeps_one_loose_list() {
    let source = "- [ ] 1.1.1. One\n\n- [ ] 1.1.2. Two\n";
    let root = parse(source);
    let lists = top_level_lists(&root);

    assert_eq!(
        lists.len(),
        1,
        "a blank separator must not split a same-marker list"
    );
    let list = lists[0];
    assert!(list.spread, "the separated list must be marked loose");
    let second = items(list)[1];
    assert_eq!(
        second
            .position
            .as_ref()
            .expect("item must have a position")
            .start
            .offset,
        18,
        "the blank line stays inside the list span; the second item starts after it"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn mixed_body_and_addendum_items_share_one_list() {
    let source = concat!(
        "- [ ] 1.1.2. Parent.\n",
        "  - A non-structural body bullet.\n",
        "  - [ ] 1.1.2.1. Sub one.\n",
    );
    let root = parse(source);
    let lists = top_level_lists(&root);
    let parent = items(lists[0])[0];
    let Some(Node::List(nested)) = parent.children.get(1) else {
        panic!("the parent task must contain one nested list");
    };
    let nested_items = items(nested);

    assert_eq!(
        nested_items.len(),
        2,
        "the #149 body/addendum shape must remain one list with two items"
    );
    assert_eq!(
        nested_items[0].checked, None,
        "an ordinary body bullet has no checkbox state"
    );
    assert_eq!(
        nested_items[1].checked,
        Some(false),
        "the addendum sub-task carries its checkbox state"
    );
    assert_eq!(
        head_text(nested_items[0]).value,
        "A non-structural body bullet.",
        "the body bullet's decoded text is its whole paragraph"
    );
    assert_eq!(
        head_text(nested_items[1]).value,
        "1.1.2.1. Sub one.",
        "the addendum begins with its fourth-level prefix"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn positions_are_byte_offsets_and_byte_columns() {
    let source = "## 1. Phase α\n\n- [ ] 1.1.1. Tαsk\n";
    let root = parse(source);
    let heading = &root.children[0];
    assert_eq!(
        heading.position().map(|position| position.start.offset),
        Some(0),
        "the heading starts at byte zero"
    );
    assert_eq!(
        heading.position().map(|position| position.end.offset),
        Some(14),
        "α is two UTF-8 bytes, so the heading ends at byte fourteen"
    );

    let lists = top_level_lists(&root);
    let item = items(lists[0])[0];
    let text = head_text(item);
    let position = text.position.as_ref().expect("text must have a position");
    assert_eq!(
        position.start.offset, 22,
        "the heading's multibyte character shifts every later byte offset"
    );
    assert_eq!(
        position.end.offset, 34,
        "the text ends after the multibyte α in the task title"
    );
    assert_eq!(
        position.start.column, 7,
        "columns are byte columns in markdown 1.0.0, not scalar indices"
    );
    assert_eq!(
        position.end.column, 19,
        "the end column counts the two bytes of α, so it differs from a scalar index"
    );
    assert_eq!(
        slice(source, paragraph_position(item)),
        "1.1.1. Tαsk",
        "the source span must slice back to the decoded heading text exactly"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn crlf_positions_count_carriage_return_bytes() {
    let source = "## 1. Phase\r\n\r\n### 1.1. Step\r\n\r\n- [ ] 1.1.1. Task\r\n";
    let root = parse(source);
    let lists = top_level_lists(&root);
    let item = items(lists[0])[0];
    let position = head_text(item)
        .position
        .as_ref()
        .expect("text must have a position");

    assert_eq!(
        position.start.offset, 38,
        "each CRLF pair contributes two bytes to the offsets"
    );
    assert_eq!(
        item.position
            .as_ref()
            .expect("item must have a position")
            .end
            .offset,
        49,
        "the item span ends before the final CRLF"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn escaped_numbered_prefix_decodes_but_the_source_keeps_its_backslashes() {
    let source = "- [ ] 1\\.1\\.1\\. Not structural\n";
    let root = parse(source);
    let lists = top_level_lists(&root);
    let item = items(lists[0])[0];
    let text = head_text(item);
    let position = text.position.as_ref().expect("text must have a position");

    assert_eq!(
        text.value, "1.1.1. Not structural",
        "escaped periods decode in the text value"
    );
    assert_eq!(
        slice(source, position),
        "1\\.1\\.1\\. Not structural",
        "the source span still contains the escape bytes; recognition must read the source, not \
         the decoded value"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn entity_encoded_numbered_prefix_decodes_but_the_source_keeps_its_entities() {
    let source = "- [ ] 1&#46;1&#46;1&#46; Not structural\n";
    let root = parse(source);
    let lists = top_level_lists(&root);
    let item = items(lists[0])[0];
    let text = head_text(item);
    let position = text.position.as_ref().expect("text must have a position");

    assert_eq!(
        text.value, "1.1.1. Not structural",
        "character references decode in the text value"
    );
    assert_eq!(
        slice(source, position),
        "1&#46;1&#46;1&#46; Not structural",
        "the source span still contains the reference bytes; a literal-looking prefix must not \
         acquire a structural role"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the contract fixture asserts the exact document shape"
)]
fn unordered_lists_report_ordered_false_and_a_tight_list_is_unspread() {
    let source = "- [ ] 1.1.1. One\n- [ ] 1.1.2. Two\n";
    let root = parse(source);
    let list = top_level_lists(&root)[0];

    assert!(!list.ordered, "a dash list is unordered");
    assert!(!list.spread, "adjacent items form a tight list");
    assert_eq!(items(list)[0].checked, Some(false), "unchecked task marker");
    assert_eq!(items(list)[1].checked, Some(false), "unchecked task marker");
}
