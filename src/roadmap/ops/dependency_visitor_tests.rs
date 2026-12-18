//! Unit coverage for grouped dependency candidate recording.
//!
//! Synthetic adjacent text nodes let a dependency token span two nodes, which
//! a parsed Markdown document cannot currently produce. The visitor records
//! only candidates it can rewrite, so a split candidate must not suppress the
//! anchorless warning for its keyword.

use markdown::{
    mdast::{Node, Text},
    unist::Position,
};
use pretty_assertions::assert_eq;

use super::{
    super::dependency_text::{anchorless_dependency_keywords, dependency_candidates},
    DependencyVisitMode,
    visit_dependency_nodes,
};
use crate::roadmap::{
    model::{RenumberPlan, SourceId},
    source_location::SourceLocation,
};

/// Build a text node with a one-line source position starting at `offset`.
fn text_node(value: &str, offset: usize) -> Node {
    let end = offset + value.len();
    Node::Text(Text {
        value: value.to_owned(),
        position: Some(Position::new(1, offset + 1, offset, 1, end + 1, end)),
    })
}

#[test]
fn candidate_spanning_text_nodes_does_not_silence_keyword() {
    let source = "Requires 1.2";
    let flattened = dependency_candidates(source);
    assert!(
        anchorless_dependency_keywords(source, &flattened).is_empty(),
        "the flattened clause should be anchored when the candidate is recorded"
    );

    let mut nodes = [text_node("Requires 1.", 0), text_node("2", 11)];
    let plan = RenumberPlan::default();
    let mut rewrite_count = 0_u64;
    let mut unresolved = Vec::new();
    let mut unresolved_location = None;
    let mut anchorless = Vec::new();
    visit_dependency_nodes(
        &mut nodes,
        &mut DependencyVisitMode::Rewrite {
            source: SourceId::Target,
            source_text: Some(source),
            plan: &plan,
            rewrite_count: &mut rewrite_count,
            unresolved: &mut unresolved,
            unresolved_location: &mut unresolved_location,
            anchorless: &mut anchorless,
        },
    );

    assert_eq!(
        anchorless,
        vec![Some(SourceLocation { line: 1, column: 1 })],
        "a keyword whose only candidate spans two text nodes should still warn"
    );
    assert_eq!(
        rewrite_count, 0,
        "the split candidate should not be rewritten"
    );
    assert!(
        unresolved.is_empty(),
        "the split candidate should not produce an unresolved reference: {unresolved:?}"
    );
}
