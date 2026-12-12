//! Boundary error types for `mapsplice`.
//!
//! The roadmap domain owns [`RoadmapError`] and returns it from parsing,
//! mutation, and rendering. The export command owns [`ExportError`], and the
//! filesystem adapter constructs [`MapspliceError::Io`]. [`MapspliceError`] is
//! the command-level enum that wraps those concerns at the boundary where the
//! command line reports them.

use camino::Utf8PathBuf;
use thiserror::Error;

use crate::roadmap::RoadmapError;

/// Convenient result alias for `mapsplice`.
pub type Result<T> = std::result::Result<T, MapspliceError>;

/// Errors raised at the command-line boundary.
#[derive(Debug, Error)]
pub enum MapspliceError {
    /// Roadmap parsing, validation, mutation, or rendering failed.
    #[error(transparent)]
    Roadmap(#[from] RoadmapError),

    /// Exporting a roadmap, or checking a committed export, failed.
    #[error(transparent)]
    Export(#[from] ExportError),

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
            Self::Roadmap(error) => error.class(),
            Self::Export(error) => error.class(),
            Self::Clap(_) => "cli",
            Self::Configuration { .. } => "configuration",
            Self::Io { .. } => "io",
        }
    }
}

/// Errors raised while exporting a roadmap or checking a committed export.
///
/// These variants describe the export contract rather than roadmap grammar, so
/// they live beside, not inside, [`RoadmapError`]. Filesystem failures stay as
/// [`MapspliceError::Io`] when they belong to the caller-supplied reader; an
/// unreadable committed export is attributed to the export contract as
/// [`ExportError::InvalidCommitted`].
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
