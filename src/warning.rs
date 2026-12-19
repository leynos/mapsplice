//! Non-fatal diagnostics reported alongside successful CLI commands.
//!
//! The domain reports anchorless dependency clauses as data; this module turns
//! them into public warnings and owns the single display format shared by the
//! binary and every fixture.

use std::fmt;

use camino::{Utf8Path, Utf8PathBuf};

use crate::{
    cli::{CliRequest, CommandKind},
    roadmap::{AnchorlessClause, ItemIdentity, RoadmapAnchor, SourceId, SourceLocation},
};

/// Message shown for a `Requires` clause with no recognized anchor.
const ANCHORLESS_MESSAGE: &str = "`Requires` clause has no recognizable dependency anchors";

/// Category of a non-fatal diagnostic.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum WarningKind {
    /// A `Requires` keyword governs no recognized dependency anchor token.
    AnchorlessDependencyClause,
}

impl WarningKind {
    /// Return the namespaced code used in structured logs.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use mapsplice::WarningKind;
    ///
    /// assert_eq!(
    ///     WarningKind::AnchorlessDependencyClause.code(),
    ///     "mapsplice::dependency::anchorless_clause",
    ///     "warning kind code should remain namespaced"
    /// );
    /// ```
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::AnchorlessDependencyClause => "mapsplice::dependency::anchorless_clause",
        }
    }
}

/// A non-fatal diagnostic reported alongside a successful command.
///
/// # Examples
///
/// ```rust
/// use cap_std::{ambient_authority, fs_utf8::Dir};
/// use mapsplice::run_from_args;
///
/// # use camino::Utf8PathBuf;
/// # use tempfile::tempdir;
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let temp = tempdir()?;
/// let root = Utf8PathBuf::from_path_buf(temp.path().to_path_buf()).map_err(|_| {
///     std::io::Error::new(
///         std::io::ErrorKind::InvalidData,
///         "temporary path was not UTF-8",
///     )
/// })?;
/// let dir = Dir::open_ambient_dir(&root, ambient_authority())?;
/// dir.write(
///     "target.md",
///     concat!(
///         "# Roadmap\n\n## 1. One\n\n### 1.1. Step\n\n",
///         "- [ ] 1.1.1. First.\n- [ ] 1.1.2. Second.\n\n  - Requires none.\n",
///     ),
/// )?;
/// let target = root.join("target.md");
/// let outcome = run_from_args([
///     "mapsplice".to_owned(),
///     "delete".to_owned(),
///     target.to_string(),
///     "1.1.1".to_owned(),
/// ])?;
/// let warning = outcome
///     .warnings
///     .first()
///     .ok_or("expected one anchorless-clause warning")?;
/// assert!(
///     warning.to_string().ends_with(concat!(
///         ":10:5: warning: task 1.1.1 (was 1.1.2): ",
///         "`Requires` clause has no recognizable dependency anchors",
///     )),
///     "warning display should use the D6 format and message"
/// );
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MapspliceWarning {
    /// Warning category.
    kind: WarningKind,
    /// Source file the warning refers to.
    path: Utf8PathBuf,
    /// Post-edit item governing the warning, or `None` for the preamble.
    item: Option<RoadmapAnchor>,
    /// Item number as written in the source file when it differs.
    original_item: Option<RoadmapAnchor>,
    /// Keyword position in the source file when known.
    location: Option<SourceLocation>,
}

impl MapspliceWarning {
    /// Create an anchorless dependency clause warning.
    pub(crate) const fn anchorless_clause(
        path: Utf8PathBuf,
        item: Option<RoadmapAnchor>,
        original_item: Option<RoadmapAnchor>,
        location: Option<SourceLocation>,
    ) -> Self {
        Self {
            kind: WarningKind::AnchorlessDependencyClause,
            path,
            item,
            original_item,
            location,
        }
    }

    /// Return the warning category.
    #[must_use]
    pub const fn kind(&self) -> WarningKind { self.kind }

    /// Return the source file the warning refers to.
    #[must_use]
    pub fn path(&self) -> &Utf8Path { self.path.as_path() }

    /// Return the post-edit item governing the warning, or `None` for the preamble.
    #[must_use]
    pub const fn item(&self) -> Option<RoadmapAnchor> { self.item }

    /// Return the item number as written in the source file when it differs.
    #[must_use]
    pub const fn original_item(&self) -> Option<RoadmapAnchor> { self.original_item }

    /// Return the keyword's source location when known.
    #[must_use]
    pub const fn location(&self) -> Option<SourceLocation> { self.location }

    /// Return the message text for this warning's category.
    const fn message(&self) -> &'static str {
        match self.kind {
            WarningKind::AnchorlessDependencyClause => ANCHORLESS_MESSAGE,
        }
    }
}

impl fmt::Display for MapspliceWarning {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.path)?;
        if let Some(location) = self.location {
            write!(formatter, ":{}:{}", location.line, location.column)?;
        }
        write!(formatter, ": warning: ")?;
        match self.item {
            Some(item) => {
                write!(formatter, "{} {item}", item.level())?;
                if let Some(original) = self.original_item
                    && original != item
                {
                    write!(formatter, " (was {original})")?;
                }
            }
            None => formatter.write_str("preamble")?,
        }
        write!(formatter, ": {}", self.message())
    }
}

/// Map domain anchorless clauses to public warnings for `request`.
///
/// A clause from the fragment names the fragment file; one from the target,
/// or from the preamble, names the target. The original item is reported only
/// when the edit renumbered the item.
pub(crate) fn anchorless_warnings(
    request: &CliRequest,
    clauses: Vec<AnchorlessClause>,
) -> Vec<MapspliceWarning> {
    clauses
        .into_iter()
        .map(|clause| {
            let path = warning_path(&request.target, &request.command, clause.identity);
            let original_item = clause
                .identity
                .map(|identity| identity.anchor)
                .filter(|anchor| Some(*anchor) != clause.current);
            MapspliceWarning::anchorless_clause(
                path,
                clause.current,
                original_item,
                clause.location,
            )
        })
        .collect()
}

/// Choose the file a warning from `identity` refers to.
fn warning_path(
    target: &Utf8Path,
    command: &CommandKind,
    identity: Option<ItemIdentity>,
) -> Utf8PathBuf {
    match identity.map(|owner| owner.source) {
        Some(SourceId::Fragment) => command
            .fragment_path()
            .cloned()
            .unwrap_or_else(|| target.to_path_buf()),
        Some(SourceId::Target) | None => target.to_path_buf(),
    }
}

#[cfg(test)]
#[path = "warning_tests.rs"]
mod tests;
