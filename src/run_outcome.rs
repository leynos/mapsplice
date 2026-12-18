//! Outcome of a successful `mapsplice` command.

use camino::Utf8PathBuf;

/// Result of running the CLI.
#[derive(Debug, Eq, PartialEq)]
pub struct RunOutcome {
    /// Rewritten roadmap for standard output mode.
    pub stdout: Option<String>,
    /// Target rewritten in place, when requested.
    pub written_path: Option<Utf8PathBuf>,
}

impl RunOutcome {
    /// Wrap rendered text for a command that writes to standard output.
    pub(crate) const fn stdout(rendered: String) -> Self {
        Self {
            stdout: Some(rendered),
            written_path: None,
        }
    }

    /// Record the target path for a successful in-place rewrite.
    pub(crate) const fn in_place(path: Utf8PathBuf) -> Self {
        Self {
            stdout: None,
            written_path: Some(path),
        }
    }

    /// Return a successful outcome with no stdout or file mutation.
    pub(crate) const fn silent_success() -> Self {
        Self {
            stdout: None,
            written_path: None,
        }
    }
}
