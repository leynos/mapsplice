//! CLI parsing and `ortho-config` integration for `mapsplice`.

#[path = "cli_export.rs"]
mod cli_export;
#[path = "cli_complete.rs"]
mod complete_args;
#[path = "cli_config.rs"]
mod config;
#[path = "cli_insert.rs"]
mod insert_args;

use std::ffi::OsString;

use camino::Utf8PathBuf;
use clap::{ArgAction, ArgMatches, Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use ortho_config::{OrthoConfig, RequiredConfigSchema, load_and_merge_subcommand_for};
use serde::{Deserialize, Serialize};

pub use self::cli_export::ExportFormat;
use self::{
    cli_export::ExportArgs,
    complete_args::CompleteArgs,
    config::load_global_config,
    insert_args::InsertArgs,
};
use crate::{
    error::{MapspliceError, Result},
    roadmap::RoadmapAnchor,
};

/// Global options that can be loaded through `ortho-config`.
#[derive(Clone, Debug, Default, Parser, Serialize, Deserialize, OrthoConfig)]
#[command(next_help_heading = "Global options")]
#[ortho_config(prefix = "MAPSPLICE_")]
pub struct GlobalCli {
    /// Rewrite the target file instead of printing to stdout.
    #[arg(short = 'i', long = "in-place", global = true, action = ArgAction::SetTrue)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_place: Option<bool>,
}

/// Resolved global options.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GlobalOptions {
    /// Rewrite the target file instead of printing to stdout.
    pub in_place: bool,
}

/// Parsed CLI request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CliRequest {
    /// Resolved global options.
    pub global: GlobalOptions,
    /// Target roadmap file.
    pub target: Utf8PathBuf,
    /// Requested operation.
    pub command: CommandKind,
}

/// Supported splice commands.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CommandKind {
    /// Append one or more phases to the end of the roadmap.
    Append {
        /// Fragment file.
        fragment: Utf8PathBuf,
    },
    /// Insert sibling items before or after the anchor.
    Insert {
        /// Anchor to insert around.
        anchor: RoadmapAnchor,
        /// Insert after the anchor when true.
        after: bool,
        /// Fragment file.
        fragment: Utf8PathBuf,
    },
    /// Delete the addressed item.
    Delete {
        /// Anchor to delete.
        anchor: RoadmapAnchor,
    },
    /// Replace the addressed item with fragment content.
    Replace {
        /// Anchor to replace.
        anchor: RoadmapAnchor,
        /// Fragment file.
        fragment: Utf8PathBuf,
    },
    /// Mark one task, addendum sub-task, or checkbox detail as done in place.
    Complete {
        /// Task or addendum sub-task to complete, or to own the detail.
        anchor: RoadmapAnchor,
        /// Optional text appended to the completed title.
        suffix: Option<String>,
        /// One-based ordinal of an unnumbered checkbox detail to complete.
        detail: Option<usize>,
    },
    /// Export the roadmap as a stable machine-readable document.
    Export {
        /// Output format.
        format: ExportFormat,
        /// Compare the fresh export to a committed JSON file.
        check: Option<Utf8PathBuf>,
    },
}

impl CommandKind {
    /// Return the fragment path used by the command, if any.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use camino::Utf8PathBuf;
    /// use mapsplice::{CommandKind, parse_anchor};
    ///
    /// # fn main() -> mapsplice::Result<()> {
    /// let fragment = Utf8PathBuf::from("fragment.md");
    /// let anchor = parse_anchor("1")?;
    /// let task_anchor = parse_anchor("1.1.1")?;
    ///
    /// assert_eq!(
    ///     CommandKind::Append {
    ///         fragment: fragment.clone()
    ///     }
    ///     .fragment_path(),
    ///     Some(&fragment)
    /// );
    /// assert_eq!(
    ///     CommandKind::Insert {
    ///         anchor,
    ///         after: true,
    ///         fragment: fragment.clone()
    ///     }
    ///     .fragment_path(),
    ///     Some(&fragment)
    /// );
    /// assert_eq!(
    ///     CommandKind::Replace {
    ///         anchor: task_anchor,
    ///         fragment: fragment.clone()
    ///     }
    ///     .fragment_path(),
    ///     Some(&fragment)
    /// );
    /// assert_eq!(CommandKind::Delete { anchor }.fragment_path(), None);
    /// assert_eq!(
    ///     CommandKind::Complete {
    ///         anchor: task_anchor,
    ///         suffix: None,
    ///         detail: None
    ///     }
    ///     .fragment_path(),
    ///     None,
    ///     "completion must not require a fragment file"
    /// );
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub const fn fragment_path(&self) -> Option<&Utf8PathBuf> {
        match self {
            Self::Append { fragment }
            | Self::Insert { fragment, .. }
            | Self::Replace { fragment, .. } => Some(fragment),
            Self::Delete { .. } | Self::Complete { .. } | Self::Export { .. } => None,
        }
    }
}

/// Parse a CLI request from command-line arguments.
///
/// # Examples
///
/// ```rust
/// use mapsplice::{CommandKind, parse_cli_request};
///
/// # fn main() -> mapsplice::Result<()> {
/// let request = parse_cli_request(["mapsplice", "--in-place", "delete", "roadmap.md", "2"])?;
///
/// assert!(request.global.in_place);
/// assert_eq!(request.target.as_str(), "roadmap.md");
/// assert!(matches!(request.command, CommandKind::Delete { .. }));
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns an error when command-line parsing fails or when configured
/// defaults cannot be merged.
pub fn parse_cli_request<I, T>(args: I) -> Result<CliRequest>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let command = Cli::command();
    let matches = command.try_get_matches_from(args)?;
    let cli = Cli::from_arg_matches(&matches)?;
    let global = load_global_config(&cli.global)?.resolve();
    cli.command.into_request(global, &matches)
}

/// Top-level clap parser before configuration defaults are resolved.
#[derive(Debug, Parser)]
#[command(author, version, about = None, long_about = None)]
struct Cli {
    /// Global flags that may be merged with other configuration sources.
    #[command(flatten)]
    global: GlobalCli,
    /// Selected operation and its command-specific arguments.
    #[command(subcommand)]
    command: Commands,
}

/// Clap's parsed subcommand variants before conversion to domain commands.
#[derive(Debug, Subcommand)]
#[command(about = None)]
enum Commands {
    /// Collect the target and fragment for an append operation.
    #[command(about = None)]
    Append(AppendArgs),
    /// Collect the insertion anchor, fragment, and optional defaults.
    #[command(about = None)]
    Insert(InsertArgs),
    /// Collect the target and anchor for a delete operation.
    #[command(about = None)]
    Delete(DeleteArgs),
    /// Collect the target, anchor, and fragment for a replacement.
    #[command(about = None)]
    Replace(ReplaceArgs),
    /// Mark one roadmap item as done without a fragment.
    #[command(about = None)]
    Complete(CompleteArgs),
    /// Read and export a roadmap without entering the mutation pipeline.
    #[command(about = None)]
    Export(ExportArgs),
}

impl Commands {
    /// Convert the selected subcommand into an executable CLI request.
    fn into_request(self, global: GlobalOptions, matches: &ArgMatches) -> Result<CliRequest> {
        match self {
            Self::Append(args) => Ok(args.into_request(global)),
            Self::Insert(args) => args.into_request(global, subcommand_matches(matches)?),
            Self::Delete(args) => Ok(args.into_request(global)),
            Self::Replace(args) => Ok(args.into_request(global)),
            Self::Complete(args) => args.into_request(global),
            Self::Export(args) => Ok(args.into_request()),
        }
    }
}

/// Positional paths for appending a fragment to a roadmap.
#[derive(Debug, Args)]
#[command(about = None)]
struct AppendArgs {
    /// Roadmap file to extend.
    #[arg(help = None)]
    target: Utf8PathBuf,
    /// Markdown fragment to append.
    #[arg(help = None)]
    fragment: Utf8PathBuf,
}

/// Positional inputs for deleting one roadmap item.
#[derive(Debug, Args)]
#[command(about = None)]
struct DeleteArgs {
    /// Roadmap file to modify.
    #[arg(help = None)]
    target: Utf8PathBuf,
    /// Item to delete.
    #[arg(help = None)]
    anchor: RoadmapAnchor,
}

/// Positional inputs for replacing one roadmap item.
#[derive(Debug, Args)]
#[command(about = None)]
struct ReplaceArgs {
    /// Roadmap file to modify.
    #[arg(help = None)]
    target: Utf8PathBuf,
    /// Item whose content is replaced.
    #[arg(help = None)]
    anchor: RoadmapAnchor,
    /// Markdown fragment containing the replacement.
    #[arg(help = None)]
    fragment: Utf8PathBuf,
}

impl GlobalCli {
    /// Resolve merged global CLI values into plain runtime options.
    fn resolve(self) -> GlobalOptions {
        GlobalOptions {
            in_place: self.in_place.unwrap_or(false),
        }
    }
}

impl AppendArgs {
    /// Build an append request from parsed positional arguments.
    fn into_request(self, global: GlobalOptions) -> CliRequest {
        CliRequest {
            global,
            target: self.target,
            command: CommandKind::Append {
                fragment: self.fragment,
            },
        }
    }
}

impl DeleteArgs {
    /// Build a delete request from parsed positional arguments.
    fn into_request(self, global: GlobalOptions) -> CliRequest {
        CliRequest {
            global,
            target: self.target,
            command: CommandKind::Delete {
                anchor: self.anchor,
            },
        }
    }
}

impl ReplaceArgs {
    /// Build a replace request from parsed positional arguments.
    fn into_request(self, global: GlobalOptions) -> CliRequest {
        CliRequest {
            global,
            target: self.target,
            command: CommandKind::Replace {
                anchor: self.anchor,
                fragment: self.fragment,
            },
        }
    }
}

/// Merge CLI, environment, and configuration-file values for one config type.
fn load_merged_config<C>(config: &C) -> Result<C>
where
    C: CommandFactory + Default + OrthoConfig + RequiredConfigSchema + Serialize,
{
    load_and_merge_subcommand_for(config).map_err(|error| configuration_error(&error))
}

/// Return the selected subcommand's matches for match-aware config merging.
fn subcommand_matches(matches: &ArgMatches) -> Result<&ArgMatches> {
    matches
        .subcommand()
        .map(|(_, subcommand)| subcommand)
        .ok_or_else(|| MapspliceError::Configuration {
            message: "selected command was not present in parsed arguments".to_owned(),
        })
}

/// Convert an `ortho-config` error into the library error type.
fn configuration_error(error: &impl ToString) -> MapspliceError {
    MapspliceError::Configuration {
        message: error.to_string(),
    }
}
