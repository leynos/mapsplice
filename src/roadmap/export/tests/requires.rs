//! Unit tests for export dependency scanning and formatted keywords.

use std::collections::HashSet;

use markdown::{
    ParseOptions,
    mdast::{MdxJsxFlowElement, MdxJsxTextElement, Node},
    to_mdast,
};
use rstest::rstest;

use super::{anchors, at, list_item, markdown_nodes, paragraph, task};
use crate::roadmap::export::{
    requires::{
        ItemRequirements,
        from_checkbox,
        from_markdown,
        from_task,
        node_children,
        paragraph_entry_or_clause,
    },
    requires_clause::{RequiresParagraph, classify_paragraph},
};

/// Parse a Markdown fixture and return its root node.
fn root(source: &str) -> Node {
    to_mdast(source, &ParseOptions::gfm()).expect("fixture Markdown should parse")
}

/// Return the first child of the parsed root.
fn first_child(source: &str) -> Node {
    match root(source) {
        Node::Root(root) => root
            .children
            .into_iter()
            .next()
            .expect("fixture should have a root child"),
        other => other,
    }
}

/// Return the first inline child of the first paragraph.
fn first_inline(source: &str) -> Node {
    match first_child(source) {
        Node::Paragraph(paragraph) => paragraph
            .children
            .into_iter()
            .next()
            .expect("fixture paragraph should have a child"),
        other => panic!("fixture should start with a paragraph, got {other:?}"),
    }
}

#[rstest]
#[case::plain("Requires 1.1.1.", RequiresParagraph::ClauseOnly)]
#[case::strong("**Requires** 1.1.1.", RequiresParagraph::ClauseOnly)]
#[case::strong_with_prose("**Requires** further review.", RequiresParagraph::ClauseOnly)]
#[case::keyword_only("Requires", RequiresParagraph::ClauseOnly)]
#[case::longer_word("Required 1.1.1.", RequiresParagraph::Content)]
#[case::unrelated("Notes.", RequiresParagraph::Content)]
#[case::connector("Requires 1.1.1 and 1.1.2.", RequiresParagraph::ClauseOnly)]
#[case::escaped_strong("\\*\\*Requires\\*\\* further review.", RequiresParagraph::Content)]
#[case::trailing_prose(
    "Requires 1.1.1. Success: keep this.",
    RequiresParagraph::ClauseWithProse("Success: keep this.".to_owned())
)]
#[case::formatted_prose(
    "Requires 1.1.1. Success: **keep this**.",
    RequiresParagraph::ClauseWithProse("Success: **keep this**.".to_owned())
)]
#[case::formatted_before_prose(
    "Requires 1.1.1. **Success**: keep this.",
    RequiresParagraph::ClauseWithProse("**Success**: keep this.".to_owned())
)]
#[case::citation_before_anchor("Requires [^note] 1.1.1. See source.\n\n[^note]: Source.\n", RequiresParagraph::ClauseWithProse("[^note] See source.".to_owned()))]
#[case::citation_after_anchor("Requires 1.1.1.[^note] See source.\n\n[^note]: Source.\n", RequiresParagraph::ClauseWithProse("[^note] See source.".to_owned()))]
#[case::clause_only_citation("Requires 1.1.1.[^note]\n\n[^note]: Source.\n", RequiresParagraph::ClauseWithProse("[^note]".to_owned()))]
#[case::soft_wrapped_reference("Requires 1.1.1 and RFC\n0002 G1.", RequiresParagraph::ClauseOnly)]
#[case::doubled_space_reference("Requires 1.1.1 and RFC  0002 G1.", RequiresParagraph::ClauseOnly)]
// The plain `RFC-0002` satisfies a substring test, but the second occurrence
// inside the code span is not a dependency. The clause must end at the real
// reference and keep `and \`RFC-0002\`.` as prose, not a lone backtick.
#[case::code_span_after_real_reference(
    "Requires RFC-0002 and `RFC-0002`.",
    RequiresParagraph::ClauseWithProse("and `RFC-0002`.".to_owned())
)]
// A reference wrapped in emphasis or a link is not scanned by the collector:
// the formatting node breaks the `Requires` context, so it is not a dependency.
// It must not be dropped either, so it stays whole as prose after the collected
// token, connector and all.
#[case::strong_reference(
    "Requires RFC-0002 and **ADR-0003**.",
    RequiresParagraph::ClauseWithProse("and **ADR-0003**.".to_owned())
)]
#[case::emphasis_reference(
    "Requires RFC-0002 and *ADR-0003*.",
    RequiresParagraph::ClauseWithProse("and *ADR-0003*.".to_owned())
)]
#[case::link_reference(
    "Requires RFC-0002 and [ADR-0003](https://example.test).",
    RequiresParagraph::ClauseWithProse("and [ADR-0003](https://example.test).".to_owned())
)]
// A formatted anchor is likewise not collected, so it stays whole as prose
// rather than leaving a dangling `**`.
#[case::strong_anchor(
    "Requires **1.1.1**.",
    RequiresParagraph::ClauseWithProse("**1.1.1**.".to_owned())
)]
// A code span after the clause is prose, not a delimiter to absorb.
#[case::code_span_after_clause(
    "Requires RFC-0002 and `notes`.",
    RequiresParagraph::ClauseWithProse("and `notes`.".to_owned())
)]
#[case::formatted_clause_only(
    "Requires RFC-0002. **Requires ADR-0003.**",
    RequiresParagraph::ClauseOnly
)]
#[case::formatted_prose_after_second_clause(
    "Requires RFC-0002. Requires ADR-0003. **Success:** keep.",
    RequiresParagraph::ClauseWithProse("**Success:** keep.".to_owned())
)]
// Two clauses in one paragraph are both dependencies, but the sentence between
// them is ordinary content. It must be exported, not discarded.
#[case::two_clauses_keep_middle_prose(
    "Requires RFC-0002. Success: keep this. Requires ADR-0003.",
    RequiresParagraph::ClauseWithProse("Success: keep this.".to_owned())
)]
#[case::two_clauses_keep_tail_prose(
    "Requires RFC-0002. Requires ADR-0003. Done: all set.",
    RequiresParagraph::ClauseWithProse("Done: all set.".to_owned())
)]
// A `Requires` inside a code span is prose, not a clause boundary. The second
// word must survive in the exported entry with its backticks intact.
#[case::code_span_keyword_is_prose(
    "Requires RFC-0002. Notes: `Requires`.",
    RequiresParagraph::ClauseWithProse("Notes: `Requires`.".to_owned())
)]
// A formatted anchor in a multi-clause paragraph keeps its closing `**` with
// its opening one, rather than leaving a stray marker as prose.
#[case::adjacent_emphasis("Requires 1.1.1. **Success: keep**Requires ADR-003*Tail*", RequiresParagraph::ClauseWithProse("**Success: keep** *Tail*".to_owned()))]
#[case::adjacent_strong("Requires 1.1.1. **Success: keep**Requires ADR-003**Tail**", RequiresParagraph::ClauseWithProse("**Success: keep** **Tail**".to_owned()))]
#[case::two_clauses_formatted_anchor(
    "Requires **1.1.1**. Requires 1.1.2.",
    RequiresParagraph::ClauseWithProse("**1.1.1**.".to_owned())
)]
// A reference stranded after formatted text is not collected, so the text
// around it stays prose rather than being dropped.
#[case::reference_after_formatted_text_is_prose(
    "Requires RFC-0002 and **notes** ADR-0003.",
    RequiresParagraph::ClauseWithProse("and **notes** ADR-0003.".to_owned())
)]
// A `Requires` word inside ordinary prose owns no dependency token, so it must
// survive in the exported entry rather than be treated as a clause boundary.
#[case::prose_requires_word_is_kept(
    "Requires RFC-0002. Notes: the word Requires means a dependency.",
    RequiresParagraph::ClauseWithProse(
        "Notes: the word Requires means a dependency.".to_owned()
    )
)]
// A later `Requires` that does own a token is still a removable clause.
#[case::genuine_second_clause_is_removed(
    "Requires RFC-0002. Notes: done. Requires ADR-0003.",
    RequiresParagraph::ClauseWithProse("Notes: done.".to_owned())
)]
// A token before a keyword that opens a later clause, split off by formatted
// text, is not a dependency. It stays in the prose, and the genuine later
// clause after it is still removed.
#[case::token_before_later_keyword_is_prose(
    "Requires RFC-0002 **Note** ADR-0003 Requires RFC-0004.",
    RequiresParagraph::ClauseWithProse("**Note** ADR-0003".to_owned())
)]
// Strong-emphasis prose after a clause is preserved verbatim; the entry parser
// then recognizes a bold label the same way it does for ordinary content.
#[case::strong_label_prose(
    "Requires RFC-0002. **Success:** keep this.",
    RequiresParagraph::ClauseWithProse("**Success:** keep this.".to_owned())
)]
// A bold label in the first of two fragments joined around a second clause must
// still be recognized; the joined string does not appear in the source.
#[case::strong_label_before_second_clause(
    "Requires RFC-0002. **Success:** keep this. Requires ADR-0003. Tail.",
    RequiresParagraph::ClauseWithProse("**Success:** keep this. Tail.".to_owned())
)]
fn classify_paragraph_separates_clauses_from_content(
    #[case] source: &str,
    #[case] expected: RequiresParagraph,
) {
    let result = classify_paragraph(&paragraph(source).children).expect("text should render");

    assert_eq!(result, expected, "unexpected classification for {source:?}");
}

/// Escaped asterisks are ordinary prose that happens to render exactly like a
/// bold keyword. If classification read the rendered prefix, this paragraph
/// would be dropped as a dependency clause and an edit to its text would never
/// surface as export drift.
#[test]
fn escaped_literal_asterisks_export_as_content() {
    let paragraph = paragraph("\\*\\*Requires\\*\\* further review.");

    let entry = paragraph_entry_or_clause(&paragraph)
        .expect("literal text should classify")
        .expect("escaped asterisks are content, not a clause");

    assert_eq!(
        entry,
        (None, "**Requires** further review.".to_owned()),
        "escaped asterisks should be exported as unlabelled content"
    );
}

/// A formatting node after the clause must not stop keyword recognition or
/// swallow the labelled prose that follows the dependency clause.
#[test]
fn formatted_prose_after_a_clause_keeps_its_label() {
    let paragraph = paragraph("Requires 1.1.1. Success: **keep this**.");

    let entry = paragraph_entry_or_clause(&paragraph)
        .expect("text should classify")
        .expect("prose after a clause is content");

    assert_eq!(
        entry,
        (Some("Success".to_owned()), "**keep this**.".to_owned()),
        "the Success entry should keep its label and formatted value"
    );
}

/// A bold label in the first fragment of prose joined around a second clause
/// must still be exported as the entry key.
#[rstest]
#[case::strong_label_before_second_clause(
    "Requires RFC-0002. **Success:** keep this. Requires ADR-0003. Tail."
)]
#[case::escaped_strong_before_second_clause(
    "Requires RFC-0002. \\*\\*Success:\\*\\* keep this. Requires ADR-0003. Tail."
)]
fn a_multi_clause_bold_label_survives_joining(#[case] source: &str) {
    let paragraph = paragraph(source);

    let entry = paragraph_entry_or_clause(&paragraph)
        .expect("text should classify")
        .expect("prose after a clause is content");

    if source.contains("\\*\\*") {
        assert_eq!(
            entry.0, None,
            "escaped literal asterisks must stay unlabelled for {source:?}"
        );
    } else {
        assert_eq!(
            entry.0.as_deref(),
            Some("Success"),
            "a real bold label should survive fragment joining for {source:?}"
        );
    }
}

#[test]
fn from_markdown_reports_a_dangling_dependency() {
    let title = markdown_nodes("Requires 9.9.9.");

    let error = from_markdown(&title, &[], &HashSet::new())
        .expect_err("an unknown dependency anchor is dangling");

    assert!(
        error.to_string().contains("9.9.9"),
        "unexpected error: {error}"
    );
}

#[test]
fn from_task_excludes_dependencies_owned_by_nested_sub_tasks() {
    let source = concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Task one. Requires 1.1.2.\n\n",
        "  - [ ] 1.1.1.1. Sub-task one. Requires 1.1.3.\n\n",
        "- [ ] 1.1.2. Task two.\n",
    );

    let dependencies =
        from_task(&task(source), &anchors(source)).expect("task dependencies should scan");

    assert_eq!(
        dependencies,
        ItemRequirements {
            requires: vec!["1.1.2".to_owned()],
            design_document_requires: Vec::new(),
        },
        "a task should exclude dependencies owned by its nested sub-tasks"
    );
}

#[test]
fn from_checkbox_deduplicates_repeated_dependencies() {
    let anchors = anchors(concat!(
        "# Example\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Task one.\n",
    ));
    let item = list_item("- [ ] Detail. Requires 1.1.1. Requires 1.1.1.\n");

    let dependencies =
        from_checkbox(&item, None, &anchors).expect("checkbox dependencies should scan");

    assert_eq!(
        dependencies,
        ItemRequirements {
            requires: vec!["1.1.1".to_owned()],
            design_document_requires: Vec::new(),
        },
        "a checkbox should deduplicate a repeated dependency"
    );
}

#[test]
fn formatted_requires_keyword_is_rejected_where_the_scanner_cannot_reach_it() {
    let nodes = markdown_nodes("*See **Requires** 1.1.1.*");

    let error = from_markdown(&nodes, &[], &HashSet::new())
        .expect_err("a nested formatted keyword cannot be scanned");

    assert!(
        error
            .to_string()
            .contains("formatted `Requires` keyword cannot be scanned"),
        "unexpected error: {error}"
    );
}

/// Dependency scanning descends into every roadmap container node.
///
/// A footnote definition is the one container-shaped block it treats as a leaf,
/// because citation text is not roadmap content.
#[test]
fn node_children_covers_every_parsed_container() {
    let containers = [
        root("### heading"),
        first_child("> quoted"),
        first_child("- item"),
        first_inline("*emphasis*"),
        first_inline("~~deleted~~"),
        first_inline("[link](https://example.com)"),
        first_inline("[reference][id]\n\n[id]: https://example.com\n"),
        first_child("| a |\n| --- |\n| b |\n"),
        first_child("plain"),
    ];

    for container in &containers {
        assert!(
            node_children(container).is_some(),
            "expected children for {container:?}"
        );
    }

    let parsed = first_child("| a |\n| --- |\n| b |\n");
    let Node::Table(table) = parsed else {
        panic!("fixture should contain a table");
    };
    let first_row = at(&table.children, 0);
    assert!(node_children(first_row).is_some());
    let Node::TableRow(row) = first_row else {
        panic!("table should contain a row");
    };
    assert!(node_children(at(&row.children, 0)).is_some());
}

/// A footnote definition is citation material, so its descendants are not
/// searched for a formatted keyword.
#[test]
fn node_children_stops_at_a_footnote_definition() {
    let definition = first_child("[^1]: note");

    assert!(
        node_children(&definition).is_none(),
        "a footnote definition must be a leaf for keyword inspection"
    );
}

#[test]
fn node_children_covers_mdx_elements() {
    let flow = Node::MdxJsxFlowElement(MdxJsxFlowElement {
        children: Vec::new(),
        position: None,
        name: None,
        attributes: Vec::new(),
    });
    let text = Node::MdxJsxTextElement(MdxJsxTextElement {
        children: Vec::new(),
        position: None,
        name: None,
        attributes: Vec::new(),
    });

    assert!(node_children(&flow).is_some());
    assert!(node_children(&text).is_some());
}
