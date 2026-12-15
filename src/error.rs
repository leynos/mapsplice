//! Error types for `mapsplice`.

use camino::Utf8PathBuf;
use thiserror::Error;

use crate::roadmap::{RoadmapAnchor, RoadmapItemLevel};

/// Convenient result alias for `mapsplice`.
pub type Result<T> = std::result::Result<T, MapspliceError>;

/// One-based source coordinates captured from a Markdown parser point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceLocation {
    /// One-based source line.
    pub line: usize,
    /// One-based source column.
    pub column: usize,
}

impl std::fmt::Display for SourceLocation {
    /// Render the coordinates as `line N, column M` for diagnostics.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "line {}, column {}", self.line, self.column)
    }
}

/// Errors raised while parsing or rewriting roadmap documents.
#[derive(Debug, Error)]
pub enum MapspliceError {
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
        "{prefix}cannot complete {level} anchor `{anchor}`: only tasks and addendum sub-tasks \
         have checkboxes",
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
        "{prefix}anchor `{anchor}` has unnumbered checkbox detail count {available}; detail \
         {requested} cannot be addressed",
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

    /// Exporting a roadmap, or checking a committed export, failed.
    #[error(transparent)]
    Export(#[from] ExportError),

    /// Markdown parsing failed.
    #[error("failed to parse markdown: {message}")]
    Markdown {
        /// Parser diagnostic.
        message: String,
    },

    /// CLI parsing failed.
    #[error(transparent)]
    Clap(#[from] clap::Error),

    /// Configuration loading failed.
    #[error("{message}")]
    Configuration {
        /// Human-readable configuration error.
        message: String,
    },

    /// Filesystem operation failed.
    #[error("{action} `{path}`: {source}")]
    Io {
        /// Failed action.
        action: &'static str,
        /// Path involved in the failure.
        path: Utf8PathBuf,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
}

impl MapspliceError {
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
            Self::Export(error) => error.class(),
            Self::Markdown { .. } => "markdown",
            Self::Clap(_) => "cli",
            Self::Configuration { .. } => "configuration",
            Self::Io { .. } => "io",
        }
    }
}

/// Errors raised while exporting a roadmap or checking a committed export.
///
/// These variants describe the export contract rather than roadmap grammar, so
/// they live beside, not inside, the roadmap-domain variants of
/// [`MapspliceError`]. Filesystem failures stay as [`MapspliceError::Io`]
/// because they belong to the infrastructure boundary and are reported by the
/// reader the caller supplies.
#[derive(Debug, Error)]
pub enum ExportError {
    /// The committed JSON export differs from the Markdown source.
    #[error(
        "export `{export}` differs from roadmap `{roadmap}`:\n{differences}\nregenerate with \
         `{regenerate}`"
    )]
    Drift {
        /// Committed JSON export path.
        export: Utf8PathBuf,
        /// Canonical Markdown roadmap path.
        roadmap: Utf8PathBuf,
        /// Human-readable semantic or formatting differences.
        differences: String,
        /// Command that regenerates the committed export.
        regenerate: String,
    },

    /// A committed JSON export could not be read or does not match the schema.
    #[error("invalid export `{path}`: {message}")]
    InvalidCommitted {
        /// Committed JSON export path.
        path: Utf8PathBuf,
        /// Read or schema diagnostic, including JSON line and column when available.
        message: String,
    },

    /// The in-memory roadmap could not be serialized to JSON.
    #[error("failed to serialize roadmap export: {message}")]
    Serialization {
        /// Underlying serialization diagnostic.
        message: String,
    },
}

impl ExportError {
    /// Return a stable diagnostic class for logs and metrics.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::Drift { .. } => "export_drift",
            Self::InvalidCommitted { .. } => "invalid_export",
            Self::Serialization { .. } => "json_serialization",
        }
    }
}
