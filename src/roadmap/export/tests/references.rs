//! Unit tests for exporting reference-style links.
//!
//! Reference links are resolved against the document's own definitions, so a
//! link exports the same whatever syntax expressed it, and definitions never
//! reach the JSON.

use markdown::{
    ParseOptions,
    mdast::{Link, LinkReference, Node, ReferenceKind, Text},
    to_mdast,
    unist::Position,
};
use rstest::rstest;

use super::{serialize, to_schema};
use crate::roadmap::{
    RoadmapDocument,
    export::{
        references::{Definitions, resolve_for_export, resolve_reference},
        text::render_text,
    },
    parse_roadmap,
};

/// Parse a roadmap fixture, failing the test when it is not valid.
fn roadmap(source: &str) -> RoadmapDocument {
    parse_roadmap(source).expect("fixture roadmap should parse")
}

/// Export a roadmap fixture and return its serialized JSON.
fn export(source: &str) -> String {
    let document = to_schema(&roadmap(source)).expect("the roadmap should export");
    serialize(&document).expect("serialization should succeed")
}

/// A roadmap with one task whose body links to a design note.
///
/// The definition label is supplied separately because a collapsed
/// (`[text][]`) or shortcut (`[text]`) reference uses its visible text as the
/// identifier, while a full (`[text][label]`) reference uses the explicit
/// label.
fn linked_roadmap(link: &str, definition_label: &str) -> String {
    format!(
        concat!(
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task.\n",
            "  - {link}\n\n",
            "[{label}]: docs/design.md\n",
        ),
        link = link,
        label = definition_label
    )
}

/// Export a linked roadmap and return its first task entry value.
fn exported_link(link: &str, definition_label: &str) -> String {
    let document = to_schema(&roadmap(&linked_roadmap(link, definition_label)))
        .expect("the roadmap should export");
    let task = document
        .phases
        .first()
        .and_then(|phase| phase.steps.first())
        .and_then(|step| step.tasks.first())
        .expect("the fixture should export one task");
    task.entries
        .first()
        .and_then(|entry| entry.value.clone())
        .expect("the task should export one entry")
}

#[rstest]
#[case::full("See the [design note][design].", "design")]
#[case::collapsed("See the [design note][].", "design note")]
#[case::shortcut("See the [design note].", "design note")]
fn every_reference_form_exports_as_an_inline_link(
    #[case] link: &str,
    #[case] definition_label: &str,
) {
    assert_eq!(
        exported_link(link, definition_label),
        "See the [design note](docs/design.md).",
        "a reference link must export as its inline form for {link:?}"
    );
}

#[test]
fn inline_and_reference_links_export_identically() {
    let inline = export(&linked_roadmap(
        "See the [design note](docs/design.md).",
        "design",
    ));
    let reference = export(&linked_roadmap("See the [design note][design].", "design"));

    assert_eq!(
        inline, reference,
        "the same destination must export the same JSON whatever the link syntax"
    );
}

#[test]
fn shortcut_reference_with_a_bracketed_label_exports() {
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task tracked in [#440].\n\n",
        "[#440]: https://github.com/o/r/issues/440\n",
    );
    let exported = export(source);

    assert!(
        exported.contains("Task tracked in [#440](https://github.com/o/r/issues/440)."),
        "an issue-link shortcut reference must export as an inline link: {exported}"
    );
}

#[test]
fn a_link_title_is_carried_from_the_definition() {
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. See [the note][note].\n\n",
        "[note]: docs/note.md \"Note title\"\n",
    );

    assert!(
        export(source).contains("[the note](docs/note.md \\\"Note title\\\")"),
        "a definition title must survive resolution into the escaped JSON string"
    );
}

#[test]
fn definitions_never_appear_in_the_export() {
    let source = concat!(
        "[preamble]: docs/preamble.md\n\n",
        "## 1. Phase\n\n",
        "See [p][preamble].\n\n",
        "[phase]: docs/phase.md\n\n",
        "### 1.1. Step\n\n",
        "[step]: docs/step.md\n\n",
        "- [ ] 1.1.1. Task.\n\n",
        "  [body]: docs/body.md\n",
    );
    let exported = export(source);

    assert!(
        exported.contains("See [p](docs/preamble.md)."),
        "a reference must resolve to its defined destination: {exported}"
    );
    assert!(
        !exported.contains("docs/phase.md")
            && !exported.contains("docs/step.md")
            && !exported.contains("docs/body.md"),
        "unreferenced definitions must not leak into the export: {exported}"
    );
    assert!(
        !exported.contains("\"value\": \"[preamble]"),
        "a definition block must never become an entry: {exported}"
    );
}

#[test]
fn the_first_definition_wins_for_a_repeated_label() {
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. See [the note][note].\n\n",
        "[note]: docs/first.md\n",
        "[note]: docs/second.md\n",
    );

    assert!(
        export(source).contains("[the note](docs/first.md)"),
        "the first definition must win, as CommonMark requires"
    );
}

/// A definition that is a nested bullet's only child is removed with its
/// bullet, so the emptied item never reaches the strict block mapper.
#[test]
fn a_definition_only_bullet_is_dropped_after_resolution() {
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. See [note].\n\n",
        "  - [note]: docs/note.md\n",
    );

    assert!(
        export(source).contains("[note](docs/note.md)"),
        "the reference must resolve even when its definition is a nested bullet"
    );
}

/// An item that was already empty in the source must still be rejected, so
/// resolution prunes only structure it emptied and never weakens strictness.
///
/// An empty bullet nested under a task body is itself outside the supported
/// grammar, so the exact failure depends on where the grammar rejects it. The
/// property under test is that resolution does not silently drop it and let
/// the export succeed.
#[test]
fn an_originally_empty_bullet_is_still_rejected() {
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  -\n",
        "  - A valid body bullet.\n",
    );
    let result = to_schema(&roadmap(source));

    assert!(
        result.is_err(),
        "an originally empty bullet must still fail rather than export silently"
    );
}

/// A definition in a task body precedes the step's trailing content in the
/// source, so it must win even though the trailing collection is a separate
/// node collection.
#[test]
fn a_task_body_definition_beats_later_step_trailing_content() {
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. See [the note][note].\n\n",
        "  [note]: docs/task-body.md\n\n",
        "After the task list, [the note][note] again.\n\n",
        "[note]: docs/trailing.md\n",
    );
    let exported = export(source);

    assert!(
        exported.contains("[the note](docs/task-body.md)"),
        "the task-body definition is earlier in the source and must win: {exported}"
    );
    assert!(
        !exported.contains("docs/trailing.md"),
        "the later trailing definition must be ignored: {exported}"
    );
}

/// A definition in an earlier step body precedes a phase's trailing content.
#[test]
fn an_earlier_step_definition_beats_later_phase_trailing_content() {
    let source = concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "[note]: docs/step-body.md\n\n",
        "- [ ] 1.1.1. See [the note][note].\n\n",
        "### 1.2. Other step\n\n",
        "- [ ] 1.2.1. Task.\n\n",
        "[note]: docs/phase-trailing.md\n",
    );
    let exported = export(source);

    assert!(
        exported.contains("[the note](docs/step-body.md)"),
        "the earlier step-body definition must win: {exported}"
    );
    assert!(
        !exported.contains("docs/phase-trailing.md"),
        "the later phase-trailing definition must be ignored: {exported}"
    );
}

#[test]
fn resolution_leaves_the_original_document_unchanged() {
    let parsed = roadmap(&linked_roadmap("See the [design note][design].", "design"));

    resolve_for_export(&parsed).expect("the roadmap should resolve");

    let original_export = serialize(&to_schema(&parsed).expect("the original should export"))
        .expect("serialization should succeed");
    assert!(
        original_export.contains("[design note](docs/design.md)"),
        "resolving must not depend on mutating the caller's document"
    );
}

#[test]
fn an_undefined_reference_fails_with_its_source_location() {
    let definitions = Definitions::new();
    let mut node = Node::LinkReference(LinkReference {
        children: vec![Node::Text(Text {
            value: "orphan".to_owned(),
            position: None,
        })],
        position: Some(Position::new(1, 1, 0, 1, 7, 6)),
        reference_kind: ReferenceKind::Full,
        identifier: "missing".to_owned(),
        label: Some("missing".to_owned()),
    });

    let error = resolve_reference(&mut node, &definitions)
        .expect_err("an undefined reference must fail rather than vanish");

    let diagnostic = error.to_string();
    assert!(
        diagnostic.contains("link reference `missing` has no definition"),
        "unexpected error: {diagnostic}"
    );
    assert!(
        diagnostic.contains("line 1, column 1"),
        "the diagnostic must carry the reference's location: {diagnostic}"
    );
}

/// A resolved link renders its label in export mode, without the definition.
#[test]
fn a_resolved_link_renders_like_an_inline_link() {
    let source = "See the [design note][design].\n\n[design]: docs/design.md\n";
    let Node::Root(root) = to_mdast(source, &ParseOptions::gfm()).expect("fixture should parse")
    else {
        panic!("the fixture must parse into a root");
    };
    let mut definitions = Definitions::new();
    definitions.collect_from(&root.children);
    let mut children = root.children;
    for node in &mut children {
        resolve_children(node, &definitions);
    }
    let Some(Node::Paragraph(paragraph)) = children.first() else {
        panic!("the fixture should keep its paragraph");
    };

    let rendered = render_text(&paragraph.children).expect("the inline link should render");

    assert_eq!(
        rendered, "See the [design note](docs/design.md).",
        "a resolved reference must render as the expected inline link"
    );
}

/// Resolve one node and then every child beneath it.
fn resolve_children(node: &mut Node, definitions: &Definitions) {
    resolve_reference(node, definitions).expect("every reference should resolve");
    if let Some(children) = node.children_mut() {
        for child in children {
            resolve_children(child, definitions);
        }
    }
}

/// An inline link is not a reference and passes through untouched.
#[test]
fn an_inline_link_is_left_as_written() {
    let definitions = Definitions::new();
    let mut node = Node::Link(Link {
        children: Vec::new(),
        position: None,
        url: "docs/design.md".to_owned(),
        title: None,
    });

    resolve_reference(&mut node, &definitions).expect("an inline link needs no resolution");

    assert!(
        matches!(node, Node::Link(_)),
        "an inline link must stay an inline link"
    );
}
