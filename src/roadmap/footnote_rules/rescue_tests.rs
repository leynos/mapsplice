//! Unit tests for rescue placement rules without CLI setup.

use markdown::{ParseOptions, mdast::Node, to_mdast};

use super::place_phase_definitions;
use crate::roadmap::{
    PhaseNumber,
    RoadmapAnchor,
    RoadmapDocument,
    model::{ItemIdentity, MarkdownNodes, PhaseSection, SourceId},
};

/// Parse one footnote definition with its preserved source.
fn rescued_definition(source: &str) -> (Node, Option<String>) {
    let Node::Root(root) = to_mdast(source, &ParseOptions::gfm()).expect("fixture should parse")
    else {
        panic!("fixture must parse as a root");
    };
    let node = root
        .children
        .into_iter()
        .next()
        .expect("fixture must contain a definition");
    (node, Some(source.trim_end_matches('\n').to_owned()))
}

/// Build an empty phase numbered one.
fn empty_phase() -> PhaseSection {
    let number = PhaseNumber::new(1).expect("phase one is valid");
    PhaseSection {
        identity: ItemIdentity {
            source: SourceId::Target,
            anchor: RoadmapAnchor::Phase(number),
        },
        number,
        title: MarkdownNodes::new(),
        body: MarkdownNodes::new(),
        steps: Vec::new(),
        trailing: MarkdownNodes::new(),
    }
}

#[test]
fn place_phase_definitions_uses_preamble_when_no_phase_remains() {
    let mut roadmap = RoadmapDocument::new();
    let rescued = vec![rescued_definition("[^1]: Preamble definition.\n")];

    place_phase_definitions(&mut roadmap, 0, rescued);

    assert_eq!(
        roadmap.preamble.original_blocks(),
        &[Some("[^1]: Preamble definition.".to_owned())],
        "the rescued definition must move into the preamble with its bytes"
    );
}

#[test]
fn place_phase_definitions_prepends_a_following_phase_body() {
    let mut roadmap = RoadmapDocument::new();
    roadmap.phases.push(empty_phase());
    let rescued = vec![rescued_definition("[^1]: Following definition.\n")];

    place_phase_definitions(&mut roadmap, 0, rescued);

    let phase = roadmap
        .phases
        .first()
        .expect("the following phase must survive placement");
    assert_eq!(
        phase.body.original_blocks(),
        &[Some("[^1]: Following definition.".to_owned())],
        "a following phase must receive the rescued definition before its body"
    );
}
