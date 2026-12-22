//! Heading recognition and anchor extraction for roadmap parsing.

use markdown::mdast::{Heading, Node};

use super::{
    super::{PhaseNumber, StepNumber},
    RoadmapAnchor,
    RoadmapError,
    RoadmapItemLevel,
    RoadmapResult,
    numbered_prefix::{source_prefix_span, split_numbered_prefix, zero_component},
};

/// Return whether a heading is a valid phase heading.
pub(super) fn is_phase_heading(heading: &Heading, source_text: &str) -> bool {
    heading.depth == 2 && parse_phase_heading(heading, source_text).is_ok()
}

/// Return whether a heading is a valid step heading.
pub(super) fn is_step_heading(heading: &Heading, source_text: &str) -> bool {
    heading.depth == 3 && parse_step_heading(heading, source_text).is_ok()
}

/// Recognized levels for phase and step headings.
#[derive(Clone, Copy)]
enum HeadingLevel {
    /// A phase heading (`##`).
    Phase,
    /// A step heading (`###`).
    Step,
}

impl HeadingLevel {
    /// Return the heading depth recognized at this level.
    const fn depth(self) -> u8 {
        match self {
            Self::Phase => 2,
            Self::Step => 3,
        }
    }

    /// Return the roadmap item level represented by this heading.
    const fn item_level(self) -> RoadmapItemLevel {
        match self {
            Self::Phase => RoadmapItemLevel::Phase,
            Self::Step => RoadmapItemLevel::Step,
        }
    }

    /// Return the level name used in diagnostics.
    const fn name(self) -> &'static str {
        match self {
            Self::Phase => "phase",
            Self::Step => "step",
        }
    }
}

/// Build the typed anchor for a heading of the requested structural level.
fn parse_heading_anchor(
    heading: &Heading,
    source_text: &str,
    expected: HeadingLevel,
) -> RoadmapResult<(RoadmapAnchor, Vec<Node>)> {
    let (anchor, title) =
        strip_heading_prefix(&heading.children, expected.item_level(), source_text)?;
    if anchor.level() == expected.item_level() {
        Ok((anchor, title))
    } else {
        Err(RoadmapError::InvalidRoadmap {
            message: format!("expected a {} heading", expected.name()),
            location: None,
        })
    }
}

/// Number type extracted from a heading anchor at a structural level.
trait HeadingNumber: Sized {
    /// Structural level expected for this number.
    const LEVEL: HeadingLevel;

    /// Extract this number from a parsed anchor, if its level matches.
    fn from_anchor(anchor: RoadmapAnchor) -> Option<Self>;
}

impl HeadingNumber for PhaseNumber {
    const LEVEL: HeadingLevel = HeadingLevel::Phase;

    fn from_anchor(anchor: RoadmapAnchor) -> Option<Self> {
        match anchor {
            RoadmapAnchor::Phase(number) => Some(number),
            RoadmapAnchor::Step(_) | RoadmapAnchor::Task(_) | RoadmapAnchor::SubTask(_) => None,
        }
    }
}

impl HeadingNumber for StepNumber {
    const LEVEL: HeadingLevel = HeadingLevel::Step;

    fn from_anchor(anchor: RoadmapAnchor) -> Option<Self> {
        match anchor {
            RoadmapAnchor::Step(number) => Some(number),
            RoadmapAnchor::Phase(_) | RoadmapAnchor::Task(_) | RoadmapAnchor::SubTask(_) => None,
        }
    }
}

/// Parse a heading at the level expected by its number type.
fn parse_heading<T: HeadingNumber>(
    heading: &Heading,
    source_text: &str,
) -> RoadmapResult<(T, Vec<Node>)> {
    let (anchor, title) = parse_heading_anchor(heading, source_text, T::LEVEL)?;
    let Some(number) = T::from_anchor(anchor) else {
        return Err(RoadmapError::InvalidRoadmap {
            message: format!("expected a {} heading", T::LEVEL.name()),
            location: None,
        });
    };
    Ok((number, title))
}

/// Parse a phase heading into its number and title nodes.
///
/// Returns an error when the heading does not begin with a phase anchor.
pub(super) fn parse_phase_heading(
    heading: &Heading,
    source_text: &str,
) -> RoadmapResult<(PhaseNumber, Vec<Node>)> {
    parse_heading::<PhaseNumber>(heading, source_text)
}

/// Parse a step heading into its number and title nodes.
///
/// Returns an error when the heading does not begin with a step anchor.
pub(super) fn parse_step_heading(
    heading: &Heading,
    source_text: &str,
) -> RoadmapResult<(StepNumber, Vec<Node>)> {
    parse_heading::<StepNumber>(heading, source_text)
}

/// Build the diagnostic for a zero descendant in a step-level heading.
///
/// Recognition is source-attested and depth-checked: only a depth-three
/// heading whose opening plain-text node begins with a malformed numeric
/// prefix qualifies. Escaped or entity-encoded prefixes and headings at other
/// depths keep their ordinary fallback diagnostics.
pub(super) fn zero_heading_error(heading: &Heading, source_text: &str) -> Option<RoadmapError> {
    let level = zero_heading_component(heading, source_text)?;
    let heading_text = Node::Heading(heading.clone()).to_string();
    let location = heading
        .position
        .as_ref()
        .map(crate::roadmap::source_location::source_location);
    Some(RoadmapError::InvalidRoadmap {
        message: format!("{level} number 0 is invalid in `{heading_text}`"),
        location,
    })
}

/// Return the zero-descendant level named by a step heading's source prefix.
fn zero_heading_component(heading: &Heading, source_text: &str) -> Option<&'static str> {
    if heading.depth != HeadingLevel::Step.depth() {
        return None;
    }
    let Some(Node::Text(text)) = heading.children.first() else {
        return None;
    };
    let position = text.position.as_ref()?;
    let raw = source_text.get(position.start.offset..position.end.offset)?;
    if source_prefix_span(source_text, position.start.offset, position.end.offset).is_ok() {
        return None;
    }
    zero_component(raw)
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
