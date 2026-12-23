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
    CollectedToken,
    DependencyVisitMode,
    collect_clause_tokens,
    visit_dependency_nodes,
};
use crate::roadmap::{
    RoadmapAnchor,
    model::{RenumberPlan, SourceId},
    parse_anchor,
    source_location::SourceLocation,
};

/// Run Rewrite mode over a node group with an empty plan.
fn rewrite_group(
    nodes: &mut [Node],
    source: &str,
) -> (
    u64,
    Vec<RoadmapAnchor>,
    Option<SourceLocation>,
    Vec<Option<SourceLocation>>,
) {
    let plan = RenumberPlan::default();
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
            unsupported_range_error: &mut None,
            anchorless: &mut anchorless,
        },
    );
    (rewrite_count, unresolved, unresolved_location, anchorless)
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
    let anchor = parse_anchor("1.1.1").expect("fixture anchor should parse");
    let expected_candidate = CollectedToken::Anchor {
        anchor: Some(anchor),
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

    let (rewrite_count, unresolved, unresolved_location, anchorless) =
        rewrite_group(&mut nodes, source);
    assert_eq!(
        unresolved_location,
        Some(SourceLocation {
            line: 1,
            column: 10
        }),
        "Rewrite should locate an unresolved candidate at the Collect location"
    );
    assert_eq!(
        unresolved,
        vec![anchor],
        "Rewrite should expose the same candidate as an unresolved reference"
    );
    assert_eq!(
        anchorless,
        vec![Some(SourceLocation {
            line: 1,
            column: 17
        })],
        "Rewrite should record the anchorless keyword location"
    );
    assert_eq!(
        rewrite_count, 0,
        "an unmapped candidate should not count as rewritten"
    );
}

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
    let mut unsupported_range_error = None;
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
            unsupported_range_error: &mut unsupported_range_error,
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
    let mut unsupported_range_error = None;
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
            unsupported_range_error: &mut unsupported_range_error,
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

#[rstest::rstest]
#[case::single(false)]
#[case::grouped(true)]
fn positionless_internal_reference_ranges_still_fail(#[case] grouped: bool) {
    let mut text = Text {
        value: "Requires RFC-0002 H4-H5".to_owned(),
        position: None,
    };
    let plan = RenumberPlan::default();
    let mut rewrite_count = 0;
    let mut unresolved = Vec::new();
    let mut unresolved_location = None;
    let mut unsupported_range_error = None;
    let mut anchorless = Vec::new();
    let mut mode = DependencyVisitMode::Rewrite {
        source: SourceId::Target,
        source_text: None,
        plan: &plan,
        rewrite_count: &mut rewrite_count,
        unresolved: &mut unresolved,
        unresolved_location: &mut unresolved_location,
        unsupported_range_error: &mut unsupported_range_error,
        anchorless: &mut anchorless,
    };
    if grouped {
        let mut nodes = [
            Node::Text(text.clone()),
            Node::Break(markdown::mdast::Break { position: None }),
            Node::Text(Text {
                value: " and evidence".to_owned(),
                position: None,
            }),
        ];
        visit_dependency_nodes(&mut nodes, &mut mode);
        assert_eq!(
            nodes[0],
            Node::Text(text),
            "the unsupported range must retain its source bytes"
        );
    } else {
        super::visit_single_text(&mut text, &mut mode);
        assert_eq!(
            text.value, "Requires RFC-0002 H4-H5",
            "the unsupported range must retain its source bytes"
        );
    }
    let error = unsupported_range_error.expect("an unlocated range must still record an error");
    assert!(
        matches!(
            error,
            crate::roadmap::error::RoadmapError::InvalidRoadmap { location: None, .. }
        ),
        "the range must be rejected even when its source location is absent: {error:?}"
    );
    assert!(
        error.to_string().contains("each reference separately"),
        "the diagnostic must explain the supported alternative: {error}"
    );
}

/// Repeated documents retain their first position across paragraphs.
#[rstest::rstest]
#[case::distinct_lists("Requires RFC 02 G1, RFC-02 G2.\n\nRequires RFC-02 G1.", vec![vec!["G1"], vec!["G2"]])]
#[case::empty_lists("Requires RFC-02, RFC 02 G1, RFC-02.", vec![vec![], vec!["G1"]])]
#[case::ordered_lists("Requires RFC-02 G1 G2, RFC-02 G2 G1.", vec![vec!["G1","G2"], vec!["G2","G1"]])]
fn collected_documents_keep_first_occurrence(
    #[case] source: &str,
    #[case] expected: Vec<Vec<&str>>,
) {
    let root = markdown::to_mdast(source, &markdown::ParseOptions::gfm())
        .expect("document requirement fixture should parse");
    let nodes = root.children().expect("root should have children");
    let tokens = collect_clause_tokens(nodes, Some(source), true);
    let lists: Vec<_> = tokens
        .into_iter()
        .map(|token| {
            let CollectedToken::External { external, .. } = token else {
                panic!("expected only design documents for {source:?}, found {token:?}");
            };
            assert_eq!(external.document, "RFC-02", "wrong document for {source:?}");
            external.refs
        })
        .collect();
    assert_eq!(
        lists, expected,
        "wrong ordered reference lists for {source:?}"
    );
}
