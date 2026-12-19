//! Outcome of a successful `mapsplice` command.

use camino::Utf8PathBuf;

use crate::warning::MapspliceWarning;

/// Result of running the CLI.
#[derive(Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct RunOutcome {
    /// Rewritten roadmap for standard output mode.
    pub stdout: Option<String>,
    /// Target rewritten in place, when requested.
    pub written_path: Option<Utf8PathBuf>,
    /// Non-fatal diagnostics reported alongside the successful command.
    pub warnings: Vec<MapspliceWarning>,
}

impl RunOutcome {
    /// Wrap rendered text for a command that writes to standard output.
    pub(crate) const fn stdout(rendered: String) -> Self {
        Self {
            stdout: Some(rendered),
            written_path: None,
            warnings: Vec::new(),
        }
    }

    /// Record the target path for a successful in-place rewrite.
    pub(crate) const fn in_place(path: Utf8PathBuf) -> Self {
        Self {
            stdout: None,
            written_path: Some(path),
            warnings: Vec::new(),
        }
    }

    /// Return a successful outcome with no stdout or file mutation.
    pub(crate) const fn silent_success() -> Self {
        Self {
            stdout: None,
            written_path: None,
            warnings: Vec::new(),
        }
    }

    /// Attach non-fatal diagnostics to a successful outcome.
    pub(crate) fn with_warnings(mut self, warnings: Vec<MapspliceWarning>) -> Self {
        self.warnings = warnings;
        self
    }
}
