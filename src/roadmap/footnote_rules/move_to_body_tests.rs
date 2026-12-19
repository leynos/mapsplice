//! Unit tests for definition placement across merged task lists.

use std::{collections::BTreeSet, sync::Arc};

use markdown::{ParseOptions, mdast::Node, to_mdast};

use super::{move_definitions_to_body, partition_definitions};
use crate::roadmap::{
    PhaseNumber,
    RoadmapAnchor,
    RoadmapFragment,
    StepNumber,
    footnote_rules::labels::collect_definition_labels,
    model::{ItemIdentity, MarkdownNodes, SourceId, StepSection},
    parse_fragment,
};

/// Parse Markdown into top-level mdast nodes.
fn parsed_nodes(source: &str) -> Vec<Node> {
    match to_mdast(source, &ParseOptions::gfm()).expect("fixture should parse") {
        Node::Root(root) => root.children,
        other => vec![other],
    }
}

/// Build a preserved Markdown node collection from source.
fn markdown_nodes(source: &str) -> MarkdownNodes {
    let source_text: Arc<str> = Arc::from(source);
    MarkdownNodes::from_nodes_in(parsed_nodes(source), &source_text)
}

/// Build a step numbered `1.1` with parsed tasks and trailing definitions.
fn step_with_tasks_and_trailing(tasks_source: &str, trailing_source: &str) -> StepSection {
    let RoadmapFragment::Task(tasks) =
        parse_fragment(tasks_source).expect("task fixture should parse")
    else {
        panic!("fixture must contain tasks");
    };
    let phase = PhaseNumber::new(1).expect("phase one is valid");
    let number = StepNumber::new(phase, 1).expect("step one is valid");
    StepSection {
        identity: ItemIdentity {
            source: SourceId::Target,
            anchor: RoadmapAnchor::Step(number),
        },
        number,
        title: MarkdownNodes::new(),
        body: MarkdownNodes::new(),
        tasks,
        task_list_source: None,
        trailing: markdown_nodes(trailing_source),
    }
}

/// Collect top-level definition identifiers from a node slice.
fn top_level_labels(nodes: &[Node]) -> Vec<String> {
    nodes
        .iter()
        .filter_map(|node| match node {
            Node::FootnoteDefinition(definition) => Some(definition.identifier.clone()),
            _ => None,
        })
        .collect()
}

/// Collect top-level definition identifiers from placed items.
fn placed_labels(items: &[(Node, Option<String>)]) -> Vec<String> {
    items
        .iter()
        .filter_map(|(node, _)| match node {
            Node::FootnoteDefinition(definition) => Some(definition.identifier.clone()),
            _ => None,
        })
        .collect()
}

/// Collect every text value beneath `nodes` in document order.
fn text_values(nodes: &[Node], texts: &mut Vec<String>) {
    for node in nodes {
        if let Node::Text(text) = node {
            texts.push(text.value.clone());
        } else if let Some(children) = node.children() {
            text_values(children, texts);
        }
    }
}

/// Build two same-label definitions with distinct preserved sources.
fn duplicate_definitions() -> Vec<(Node, Option<String>)> {
    parsed_nodes(concat!("[^dup]: First copy.\n\n", "[^dup]: Second copy.\n",))
        .into_iter()
        .zip([Some("first".to_owned()), Some("second".to_owned())])
        .collect()
}

#[test]
fn mixed_nested_definition_splits_conflicting_label_into_trailing() {
    let mut step = step_with_tasks_and_trailing(
        "- [ ] 1.1.1. Task one.\n\n  [^n]: Task source.\n",
        concat!(
            "[^outer]: Original outer.\n\n",
            "    [^n]: Nested duplicate.\n",
        ),
    );

    move_definitions_to_body(&mut step);

    assert_eq!(
        top_level_labels(step.body.nodes()),
        vec!["outer".to_owned()],
        "the non-conflicting outer definition must move to the body"
    );
    assert_eq!(
        top_level_labels(step.trailing.nodes()),
        vec!["n".to_owned()],
        "the conflicting nested definition must stay in trailing"
    );
    let mut body_labels = BTreeSet::new();
    collect_definition_labels(step.body.nodes(), &mut body_labels);
    assert_eq!(
        body_labels,
        BTreeSet::from(["outer".to_owned()]),
        "the body must not carry the conflicting nested definition"
    );
    assert!(
        step.body.original_blocks().iter().all(Option::is_none),
        "a split subtree must drop stale preserved source"
    );
}

#[test]
fn partition_definitions_keeps_same_label_order() {
    let all_allowed = BTreeSet::new();
    let (body, trailing) = partition_definitions(duplicate_definitions(), &all_allowed);
    assert!(
        trailing.is_empty(),
        "non-conflicting definitions must all move to the body"
    );
    assert_eq!(
        body.iter()
            .map(|(_, source)| source.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("first"), Some("second")],
        "definitions sharing a label must retain source order and bytes"
    );
    let mut texts = Vec::new();
    for (node, _) in &body {
        text_values(std::slice::from_ref(node), &mut texts);
    }
    assert_eq!(
        texts,
        vec!["First copy.".to_owned(), "Second copy.".to_owned()],
        "the body must retain the duplicate definitions in source order"
    );

    let duplicate_labels = BTreeSet::from(["dup".to_owned()]);
    let (conflicting_body, conflicting_trailing) =
        partition_definitions(duplicate_definitions(), &duplicate_labels);
    assert!(
        conflicting_body.is_empty(),
        "conflicting definitions must all stay in trailing"
    );
    assert_eq!(
        conflicting_trailing
            .iter()
            .map(|(_, source)| source.as_deref())
            .collect::<Vec<_>>(),
        vec![Some("first"), Some("second")],
        "conflicting definitions sharing a label must stay in source order"
    );
}

#[test]
fn nested_alternating_destinations_keep_source_order() {
    let nodes = parsed_nodes(concat!(
        "[^a]: Parent.\n\n",
        "    [^b]: Child.\n\n",
        "        [^a]: Grandchild.\n",
    ))
    .into_iter()
    .map(|node| (node, None))
    .collect();
    let excluded = BTreeSet::from(["a".to_owned()]);

    let (body, trailing) = partition_definitions(nodes, &excluded);

    assert_eq!(
        placed_labels(&body),
        vec!["b".to_owned()],
        "the free nested definition must move to the body"
    );
    assert_eq!(
        placed_labels(&trailing),
        vec!["a".to_owned(), "a".to_owned()],
        "both conflicting definitions must remain in trailing"
    );
    let mut trailing_texts = Vec::new();
    for (trailing_node, _) in &trailing {
        text_values(std::slice::from_ref(trailing_node), &mut trailing_texts);
    }
    assert_eq!(
        trailing_texts,
        vec!["Parent.".to_owned(), "Grandchild.".to_owned()],
        "same-label definitions must keep the parent before its grandchild"
    );
    let mut body_texts = Vec::new();
    for (body_node, _) in &body {
        text_values(std::slice::from_ref(body_node), &mut body_texts);
    }
    assert_eq!(
        body_texts,
        vec!["Child.".to_owned()],
        "the extracted body definition must retain its content"
    );
}
