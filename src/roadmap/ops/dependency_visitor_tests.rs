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
    super::{
        dependency_text::{anchorless_dependency_keywords, dependency_candidates},
        dependency_walker::visit_dependency_nodes,
    },
    CollectedDependency,
    DependencyVisitMode,
};
use crate::roadmap::{
    RoadmapAnchor,
    model::{RenumberPlan, SourceId},
    parse_anchor,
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

/// Run Rewrite mode over a node group with a one-anchor plan.
fn rewrite_group(
    nodes: &mut [Node],
    source: &str,
    old: &str,
    new: &str,
) -> (u64, Vec<RoadmapAnchor>, Vec<Option<SourceLocation>>) {
    let mut plan = RenumberPlan::default();
    plan.record_mapping(
        SourceId::Target,
        parse_anchor(old).expect("old fixture anchor should parse"),
        parse_anchor(new).expect("new fixture anchor should parse"),
    )
    .expect("fixture mapping should record");
    let mut rewrite_count = 0_u64;
    let mut unresolved = Vec::new();
    let mut unresolved_location = None;
    let mut anchorless = Vec::new();
    visit_dependency_nodes(
        nodes,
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
    (rewrite_count, unresolved, anchorless)
}

#[test]
fn collect_and_rewrite_share_candidates_but_only_rewrite_reports_anchorless() {
    let source = "Requires 1.1.1. Requires none.";
    let mut nodes = [
        text_node("Requires 1.1.1. ", 0),
        text_node("Requires none.", 16),
    ];
    let before = nodes.clone();
    let mut references = Vec::new();
    visit_dependency_nodes(
        &mut nodes,
        &mut DependencyVisitMode::Collect {
            references: &mut references,
            source_text: Some(source),
            skip_checkbox_items: false,
        },
    );
    let expected_candidate = CollectedDependency {
        anchor: Some(parse_anchor("1.1.1").expect("fixture anchor should parse")),
        zero_component: None,
        location: Some(SourceLocation {
            line: 1,
            column: 10,
        }),
    };
    assert_eq!(
        references,
        vec![expected_candidate.clone()],
        "Collect should record the candidate and no anchorless clause"
    );
    assert_eq!(
        nodes, before,
        "Collect must leave the visited nodes unchanged"
    );

    let (rewrite_count, unresolved, anchorless) =
        rewrite_group(&mut nodes, source, "1.1.1", "2.1.1");
    assert_eq!(
        anchorless,
        vec![Some(SourceLocation {
            line: 1,
            column: 17
        })],
        "Rewrite should record the anchorless keyword location"
    );
    assert_eq!(
        rewrite_count, 1,
        "Rewrite should still rewrite the shared candidate"
    );
    assert!(
        unresolved.is_empty(),
        "the mapped candidate should not be unresolved: {unresolved:?}"
    );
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

/// Number of clauses in the scaling regression paragraph.
const SCALING_CLAUSES: usize = 10_000;

/// One repeatable anchorless clause for the scaling regression.
const SCALING_CLAUSE: &str = "Requires none. ";

#[test]
fn many_anchorless_clauses_in_one_text_node_map_in_one_pass() {
    let source = SCALING_CLAUSE.repeat(SCALING_CLAUSES);
    let mut nodes = [text_node(&source, 0)];
    let plan = RenumberPlan::default();
    let mut rewrite_count = 0_u64;
    let mut unresolved = Vec::new();
    let mut unresolved_location = None;
    let mut anchorless = Vec::new();
    visit_dependency_nodes(
        &mut nodes,
        &mut DependencyVisitMode::Rewrite {
            source: SourceId::Target,
            source_text: Some(source.as_str()),
            plan: &plan,
            rewrite_count: &mut rewrite_count,
            unresolved: &mut unresolved,
            unresolved_location: &mut unresolved_location,
            anchorless: &mut anchorless,
        },
    );

    assert_eq!(
        anchorless.len(),
        SCALING_CLAUSES,
        "every clause in the paragraph should produce one anchorless warning"
    );
    for (index, location) in anchorless.iter().enumerate() {
        let column = index * SCALING_CLAUSE.len() + 1;
        let expected = Some(SourceLocation { line: 1, column });
        assert_eq!(
            *location, expected,
            "clause {index} should map to its source column"
        );
    }
    assert_eq!(
        rewrite_count, 0,
        "anchorless clauses should not be rewritten"
    );
    assert!(
        unresolved.is_empty(),
        "anchorless clauses should not produce unresolved anchors: {unresolved:?}"
    );
}
