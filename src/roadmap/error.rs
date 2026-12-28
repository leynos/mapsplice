//! Roadmap-domain errors.
//!
//! These variants describe failures in the roadmap grammar, anchor grammar,
//! dependency rules, completion edits, Markdown parsing, and rendering. They
//! carry no export-contract or filesystem details: those concerns belong to the
//! export command and the filesystem adapter, which convert their own failures
//! into the crate-level command error at the boundary.

use thiserror::Error;

use super::{
    anchor::{RoadmapAnchor, RoadmapItemLevel},
    source_location::SourceLocation,
};

/// Convenient result alias for roadmap-domain operations.
pub type RoadmapResult<T> = std::result::Result<T, RoadmapError>;

/// Errors raised while parsing, validating, mutating, or rendering roadmaps.
#[derive(Debug, Error)]
pub enum RoadmapError {
    /// The provided anchor string is invalid.
    #[error("invalid roadmap anchor `{anchor}`")]
    InvalidAnchor {
        /// Unparsable anchor text.
        anchor: String,
    },

    /// The document structure is not a supported roadmap.
    #[error("{prefix}{message}", prefix = location.map_or_else(String::new, |source_location| format!("{source_location}: ")))]
    InvalidRoadmap {
        /// Human-readable validation error.
        message: String,
        /// Source position of the rejected Markdown node, when known.
        location: Option<SourceLocation>,
    },

    /// The fragment level does not match the target anchor level.
    #[error("cannot use {found} content with {expected} anchor `{anchor}`")]
    LevelMismatch {
        /// Anchor being targeted.
        anchor: RoadmapAnchor,
        /// Expected fragment level.
        expected: RoadmapItemLevel,
        /// Level found in the fragment.
        found: RoadmapItemLevel,
    },

    /// An append command received a fragment at the wrong structural level.
    #[error("cannot append {found} content; append expects {expected} content")]
    AppendLevelMismatch {
        /// Expected fragment level.
        expected: RoadmapItemLevel,
        /// Level found in the fragment.
        found: RoadmapItemLevel,
    },

    /// A command expected fragment input but none was provided.
    #[error("command `{command}` requires a fragment file")]
    MissingFragment {
        /// Command name.
        command: &'static str,
    },

    /// A command did not need a fragment file but one was provided.
    #[error("command `{command}` does not accept a fragment file")]
    UnexpectedFragment {
        /// Command name.
        command: &'static str,
    },

    /// The requested anchor is not present in the target document.
    #[error("anchor `{anchor}` was not found in the target roadmap")]
    AnchorNotFound {
        /// Missing anchor.
        anchor: RoadmapAnchor,
    },

    /// The addressed anchor names a roadmap level without a checkbox.
    #[error(
        "{prefix}cannot complete {level} anchor `{anchor}`: only tasks and addendum sub-tasks have checkboxes",
        prefix = location.map_or_else(String::new, |source_location| format!("{source_location}: "))
    )]
    UnsupportedAnchorLevel {
        /// Anchor that was addressed.
        anchor: RoadmapAnchor,
        /// Level of that anchor.
        level: RoadmapItemLevel,
        /// Source position of the rejected heading, when known.
        location: Option<SourceLocation>,
    },

    /// The requested unnumbered checkbox detail is not present on the item.
    #[error(
        "{prefix}anchor `{anchor}` has unnumbered checkbox detail count {available}; detail {requested} cannot be addressed",
        prefix = location.map_or_else(String::new, |source_location| format!("{source_location}: "))
    )]
    DetailOutOfRange {
        /// Task or addendum sub-task that owns the details.
        anchor: RoadmapAnchor,
        /// One-based ordinal the caller requested.
        requested: usize,
        /// Number of unnumbered checkbox details the item directly owns.
        available: usize,
        /// Source position of the owning item, when known.
        location: Option<SourceLocation>,
    },

    /// A completion edit could not be applied without risking source corruption.
    #[error("cannot complete item `{anchor}` safely: {reason}")]
    UnsafeCompletionEdit {
        /// Anchor that was addressed.
        anchor: RoadmapAnchor,
        /// Why the edit was rejected.
        reason: String,
    },

    /// A dependency clause references an anchor that no longer exists.
    #[error("{prefix}dependency anchor `{anchor}` was not found in the target roadmap", prefix = location.map_or_else(String::new, |source_location| format!("{source_location}: ")))]
    DanglingDependency {
        /// Missing dependency anchor.
        anchor: RoadmapAnchor,
        /// Source position of the unresolved reference, when known.
        location: Option<SourceLocation>,
    },

    /// Markdown parsing failed.
    #[error("failed to parse markdown: {message}")]
    Markdown {
        /// Parser diagnostic.
        message: String,
    },
}

impl RoadmapError {
    /// Reject an unsupported internal-reference range even without source positions.
    ///
    /// Both collection and rewriting use this diagnostic, for example when
    /// `RFC-0002 H4-H5` must name `H4` and `H5` separately.
    pub(crate) fn unsupported_range(location: Option<SourceLocation>) -> Self {
        Self::InvalidRoadmap {
            message: concat!(
                "an internal reference range such as `H4-H5` is not supported; name ",
                "each reference separately"
            )
            .to_owned(),
            location,
        }
    }

    /// Return a stable diagnostic class for logs and metrics.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::InvalidAnchor { .. } => "invalid_anchor",
            Self::InvalidRoadmap { .. } => "invalid_roadmap",
            Self::LevelMismatch { .. } => "level_mismatch",
            Self::AppendLevelMismatch { .. } => "append_level_mismatch",
            Self::MissingFragment { .. } => "missing_fragment",
            Self::UnexpectedFragment { .. } => "unexpected_fragment",
            Self::AnchorNotFound { .. } => "anchor_not_found",
            Self::UnsupportedAnchorLevel { .. } => "unsupported_anchor_level",
            Self::DetailOutOfRange { .. } => "detail_out_of_range",
            Self::UnsafeCompletionEdit { .. } => "unsafe_completion_edit",
            Self::DanglingDependency { .. } => "dangling_dependency",
            Self::Markdown { .. } => "markdown",
        }
    }
}
