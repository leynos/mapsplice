//! Heading recognition and anchor extraction for roadmap parsing.

use markdown::mdast::{Heading, Node};

use super::{
    super::{PhaseNumber, StepNumber},
    RoadmapAnchor,
    RoadmapError,
    RoadmapItemLevel,
    RoadmapResult,
    numbered_prefix::split_numbered_prefix,
};

/// Return whether a heading is a valid phase heading.
pub(super) fn is_phase_heading(heading: &Heading, source_text: &str) -> bool {
    heading.depth == 2 && parse_phase_heading(heading, source_text).is_ok()
}

/// Return whether a heading is a valid step heading.
pub(super) fn is_step_heading(heading: &Heading, source_text: &str) -> bool {
    heading.depth == 3 && parse_step_heading(heading, source_text).is_ok()
}

/// Parse a phase heading into its number and title nodes.
///
/// Returns an error when the heading does not begin with a phase anchor.
pub(super) fn parse_phase_heading(
    heading: &Heading,
    source_text: &str,
) -> RoadmapResult<(PhaseNumber, Vec<Node>)> {
    let (anchor, title) =
        strip_heading_prefix(&heading.children, RoadmapItemLevel::Phase, source_text)?;
    match anchor {
        RoadmapAnchor::Phase(number) => Ok((number, title)),
        _ => Err(RoadmapError::InvalidRoadmap {
            message: "expected a phase heading".to_owned(),
            location: None,
        }),
    }
}

/// Parse a step heading into its number and title nodes.
///
/// Returns an error when the heading does not begin with a step anchor.
pub(super) fn parse_step_heading(
    heading: &Heading,
    source_text: &str,
) -> RoadmapResult<(StepNumber, Vec<Node>)> {
    let (anchor, title) =
        strip_heading_prefix(&heading.children, RoadmapItemLevel::Step, source_text)?;
    match anchor {
        RoadmapAnchor::Step(number) => Ok((number, title)),
        _ => Err(RoadmapError::InvalidRoadmap {
            message: "expected a step heading".to_owned(),
            location: None,
        }),
    }
}

/// Remove and validate the numeric anchor at the start of a heading.
///
/// Returns its anchor and title nodes, or an error when the opening text is
/// absent, unsupported, or uses the wrong roadmap level.
fn strip_heading_prefix(
    children: &[Node],
    level: RoadmapItemLevel,
    source_text: &str,
) -> RoadmapResult<(RoadmapAnchor, Vec<Node>)> {
    let Some(Node::Text(text)) = children.first() else {
        return Err(RoadmapError::InvalidRoadmap {
            message: "roadmap headings must start with plain text".to_owned(),
            location: None,
        });
    };
    let (anchor, remainder) = split_numbered_prefix(source_text, text, level)?;
    let mut title = children.to_vec();
    if let Some(Node::Text(title_text)) = title.first_mut() {
        title_text.value = remainder;
    }
    Ok((anchor, title))
}
