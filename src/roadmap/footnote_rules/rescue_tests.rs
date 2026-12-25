//! Unit tests for rescue placement rules without CLI setup.

use markdown::{ParseOptions, mdast::Node, to_mdast};

use super::place_phase_definitions;
use crate::roadmap::{
    PhaseNumber,
    RoadmapAnchor,
    RoadmapDocument,
    error::{RoadmapError, RoadmapResult},
    model::{ItemIdentity, MarkdownNodes, PhaseSection, SourceId},
};

/// Parse one footnote definition with its preserved source.
fn rescued_definition(source: &str) -> RoadmapResult<(Node, Option<String>)> {
    let tree = to_mdast(source, &ParseOptions::gfm()).map_err(|error| RoadmapError::Markdown {
        message: error.to_string(),
    })?;
    let Node::Root(root) = tree else {
        return Err(RoadmapError::InvalidRoadmap {
            message: "fixture must parse as a root".to_owned(),
            location: None,
        });
    };
    let node = root
        .children
        .into_iter()
        .next()
        .ok_or_else(|| RoadmapError::InvalidRoadmap {
            message: "fixture must contain a definition".to_owned(),
            location: None,
        })?;
    Ok((node, Some(source.trim_end_matches('\n').to_owned())))
}

/// Build an empty phase numbered one.
fn empty_phase() -> RoadmapResult<PhaseSection> {
    let number = PhaseNumber::new(1)?;
    Ok(PhaseSection {
        identity: ItemIdentity {
            source: SourceId::Target,
            anchor: RoadmapAnchor::Phase(number),
        },
        number,
        title: MarkdownNodes::new(),
        body: MarkdownNodes::new(),
        steps: Vec::new(),
        trailing: MarkdownNodes::new(),
    })
}

/// Return an error when `actual` blocks differ from `expected`.
fn check_original_blocks(
    actual: &[Option<String>],
    expected: &[Option<String>],
    message: &str,
) -> RoadmapResult<()> {
    if actual == expected {
        Ok(())
    } else {
        Err(RoadmapError::InvalidRoadmap {
            message: format!("{message}: expected {expected:?}, got {actual:?}"),
            location: None,
        })
    }
}

#[test]
fn place_phase_definitions_uses_preamble_when_no_phase_remains() -> RoadmapResult<()> {
    let mut roadmap = RoadmapDocument::new();
    let rescued = vec![rescued_definition("[^1]: Preamble definition.\n")?];

    place_phase_definitions(&mut roadmap, 0, rescued);

    check_original_blocks(
        roadmap.preamble.original_blocks(),
        &[Some("[^1]: Preamble definition.".to_owned())],
        "the rescued definition must move into the preamble with its bytes",
    )
}

#[test]
fn place_phase_definitions_prepends_a_following_phase_body() -> RoadmapResult<()> {
    let mut roadmap = RoadmapDocument::new();
    roadmap.phases.push(empty_phase()?);
    let rescued = vec![rescued_definition("[^1]: Following definition.\n")?];

    place_phase_definitions(&mut roadmap, 0, rescued);

    let phase = roadmap
        .phases
        .first()
        .ok_or_else(|| RoadmapError::InvalidRoadmap {
            message: "the following phase must survive placement".to_owned(),
            location: None,
        })?;
    check_original_blocks(
        phase.body.original_blocks(),
        &[Some("[^1]: Following definition.".to_owned())],
        "a following phase must receive the rescued definition before its body",
    )
}
