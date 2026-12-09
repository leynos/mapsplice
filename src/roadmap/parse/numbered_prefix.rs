//! Source-attested numbered-prefix recognition and typed anchor assembly.
//!
//! Recognition reads the original source bytes of an opening text node rather
//! than the decoded Markdown value, so escaped and entity-encoded prefixes stay
//! ordinary body text. The shared anchor kernel owns the byte grammar; this
//! module maps its components to typed roadmap anchors and splits the decoded
//! remainder for the parser.

use markdown::mdast::Text;

use crate::{
    error::{MapspliceError, Result},
    roadmap::{
        PhaseNumber,
        RoadmapAnchor,
        RoadmapItemLevel,
        StepNumber,
        SubTaskNumber,
        TaskNumber,
        anchor_kernel::{self, AnchorParts},
    },
};

/// A numbered prefix recognized at the start of an opening text node.
pub(super) enum SourcePrefix {
    /// No canonical numbered prefix; the node is ordinary content.
    None,
    /// A canonical anchor and the absolute source offset after `. `.
    Numbered {
        /// Parsed canonical components.
        parts: AnchorParts,
        /// Absolute byte offset just past the separator.
        offset: usize,
    },
}

/// Recognize a numbered prefix in a source byte range.
///
/// A malformed numeric prefix is reported as [`MapspliceError::InvalidAnchor`];
/// the caller decides whether that is a structural rejection or ordinary body.
pub(super) fn source_prefix_span(source: &str, start: usize, end: usize) -> Result<SourcePrefix> {
    let parsed = anchor_kernel::split_numbered_prefix_source(source, start, end).map_err(|_| {
        MapspliceError::InvalidAnchor {
            anchor: source.get(start..end).unwrap_or_default().to_owned(),
        }
    })?;
    Ok(match parsed {
        None => SourcePrefix::None,
        Some((parts, offset)) => SourcePrefix::Numbered { parts, offset },
    })
}

/// Recognize a numbered prefix from the source bytes of an opening text node.
///
/// The text node's own position names the source bytes, which may contain
/// escapes or character references the decoded value no longer shows.
pub(super) fn source_prefix(text: &Text, source: &str) -> Result<SourcePrefix> {
    let Some(position) = text.position.as_ref() else {
        return Ok(SourcePrefix::None);
    };
    source_prefix_span(source, position.start.offset, position.end.offset)
}

/// Build a typed anchor from canonical components.
///
/// The kernel guarantees one to four positive components, so the only possible
/// failure is the typed constructor rejecting a value it cannot represent; the
/// original text is retained for that diagnostic.
pub(super) fn anchor_from_parts(parts: AnchorParts, original: &str) -> Result<RoadmapAnchor> {
    let invalid = || MapspliceError::InvalidAnchor {
        anchor: original.to_owned(),
    };
    let component = |index: usize| parts.component(index).ok_or_else(invalid);
    match parts.count {
        1 => Ok(PhaseNumber::new(component(0)?)?.into()),
        2 => {
            let phase = PhaseNumber::new(component(0)?)?;
            Ok(StepNumber::new(phase, component(1)?)?.into())
        }
        3 => {
            let phase = PhaseNumber::new(component(0)?)?;
            let step = StepNumber::new(phase, component(1)?)?;
            Ok(TaskNumber::new(step, component(2)?)?.into())
        }
        4 => {
            let phase = PhaseNumber::new(component(0)?)?;
            let step = StepNumber::new(phase, component(1)?)?;
            let task = TaskNumber::new(step, component(2)?)?;
            Ok(SubTaskNumber::new(task, component(3)?)?.into())
        }
        _ => Err(invalid()),
    }
}

/// Split one source-attested paragraph prefix into a typed anchor and its
/// trimmed remainder.
///
/// Returns an error when the source has no numbered prefix, the prefix is
/// malformed, or its level differs from `level`.
pub(super) fn split_numbered_prefix(
    source: &str,
    text: &Text,
    level: RoadmapItemLevel,
) -> Result<(RoadmapAnchor, String)> {
    let (parts, offset) = match source_prefix(text, source)? {
        SourcePrefix::None => {
            return Err(MapspliceError::InvalidRoadmap {
                message: format!("expected a numbered {level} prefix in `{}`", text.value),
                location: None,
            });
        }
        SourcePrefix::Numbered { parts, offset } => (parts, offset),
    };
    let anchor = anchor_from_parts(parts, &text.value)?;
    if anchor.level() != level {
        return Err(MapspliceError::InvalidRoadmap {
            message: format!("expected a {level} prefix in `{}`", text.value),
            location: None,
        });
    }
    let start = text
        .position
        .as_ref()
        .map(|position| position.start.offset)
        .ok_or_else(|| MapspliceError::InvalidRoadmap {
            message: format!("numbered {level} prefix has no source position"),
            location: None,
        })?;
    let consumed = offset
        .checked_sub(start)
        .ok_or_else(|| MapspliceError::InvalidRoadmap {
            message: format!("numbered {level} prefix has a reversed source span"),
            location: None,
        })?;
    let expected = format!("{anchor}. ");
    if text.value.get(..consumed) != Some(expected.as_str()) {
        return Err(MapspliceError::InvalidRoadmap {
            message: format!(
                "numbered {level} prefix in `{}` does not match its source text",
                text.value
            ),
            location: None,
        });
    }
    let remainder = text
        .value
        .get(consumed..)
        .ok_or_else(|| MapspliceError::InvalidRoadmap {
            message: format!("numbered {level} prefix exceeds its text"),
            location: None,
        })?;
    Ok((anchor, remainder.trim_start().to_owned()))
}
