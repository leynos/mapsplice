//! Build one generated dependency-edit case, and run it through the CLI.
//!
//! `tests/roadmap_dependency_properties.rs` declares the properties; building
//! the case and running it lives here, and the assertions it is checked against
//! live in `tests/support/dependency_assertions.rs`, so no file outgrows the
//! 400-line limit.
//!
//! `Mode` is a property dimension rather than a fixed choice. Preview and
//! in-place share a rendering path but not a writing one, so an assertion that
//! a rejected edit left the target alone only proves something in the in-place
//! mode: preview never opens the file for writing, and its byte-identity check
//! would hold even if the rejection path truncated the target on its way to a
//! write.

use mapsplice::{
    CliRequest,
    GlobalOptions,
    MapspliceError,
    MapspliceWarning,
    parse_cli_request,
    run_request,
};
use proptest::test_runner::TestCaseError;

use super::{
    generation::{Generated, Shape, generate},
    oracle::{Edit, Expectation, expectation_for},
    workspace_support::{Workspace, create_workspace},
};

/// One generated case: the edit, the documents, and the expected outcome.
pub struct Case {
    /// The structural edit the case applies.
    pub(crate) edit: Edit,
    /// The generated target, fragment, and dependency graph.
    pub(crate) generated: Generated,
    /// The outcome the oracle predicts.
    pub(crate) expectation: Expectation,
}

/// How one case's edit reaches the filesystem.
///
/// The mode is not a convenience. Preview and in-place share a rendering path
/// but not a writing one, so an assertion that the target is unchanged after a
/// rejection only proves something in the in-place mode: preview never opens
/// the file for writing, and its byte-identity check would hold even if the
/// rejection path truncated the target on its way to a write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Print the rewrite to standard output, leaving the target alone.
    Preview,
    /// Rewrite the target file.
    InPlace,
}

impl From<bool> for Mode {
    /// Map a generated in-place flag onto the mode it selects.
    fn from(in_place: bool) -> Self {
        if in_place {
            Self::InPlace
        } else {
            Self::Preview
        }
    }
}

/// Rendered result and warnings from one generated edit.
pub struct CaseOutcome {
    /// Rewritten roadmap, from standard output or the in-place target.
    pub rendered: String,
    /// Non-fatal warnings the command reported.
    pub warnings: Vec<MapspliceWarning>,
}

/// Selector inputs describing one generated edit case.
#[derive(Clone, Copy)]
pub struct CaseInputs<'a> {
    /// Per-step selectors.
    pub step_selectors: &'a [u8],
    /// Selector choosing the edit operation.
    pub edit_selector: u8,
    /// Raw shape options byte.
    ///
    /// `Shape::CRLF` and `Shape::ZERO_PHASE_ORIGIN` are masked out here and
    /// owned by the `crlf` and `zero_origin` fields.
    pub shape_options: u8,
    /// Whether to force CRLF terminators.
    pub crlf: bool,
    /// Whether to number the first generated phase zero.
    pub zero_origin: bool,
    /// Selector flagging one generated task with an anchorless clause.
    pub anchorless_selector: u8,
}

/// Property cases are slow enough that a modest count exercises them well.
pub const CASES: u32 = 256;

/// Build one generated case from the supplied selectors.
///
/// `crlf` and `zero_origin` are parameters of their own rather than bits inside
/// `shape_options`, so that each case samples them independently. That makes
/// both line endings and both numbering origins reachable on every run without
/// guaranteeing either one appears: a run is not compelled to an exact split.
/// Leaving them to bits of a random byte would hide the choice a second level
/// down, where the generator's own masking decides whether the bit survives at
/// all.
///
/// # Examples
///
/// ```ignore
/// let case = build_case(CaseInputs {
///     step_selectors: &[0],
///     edit_selector: 3,
///     shape_options: 0,
///     crlf: true,
///     zero_origin: false,
///     anchorless_selector: 0,
/// })?;
/// assert!(matches!(case.edit, Edit::DeleteStep { .. }));
/// ```
///
/// `anchorless_selector` flags at most one generated task with an anchorless
/// `Requires` bullet; see [`generate`] for the selector encoding.
pub fn build_case(inputs: CaseInputs<'_>) -> Result<Case, TestCaseError> {
    let mut options = inputs.shape_options & !(Shape::CRLF | Shape::ZERO_PHASE_ORIGIN);
    if inputs.crlf {
        options |= Shape::CRLF;
    }
    if inputs.zero_origin {
        options |= Shape::ZERO_PHASE_ORIGIN;
    }
    let shape = Shape { options };
    let edit = Edit::from_selector(inputs.edit_selector);
    let generated = generate(
        inputs.step_selectors,
        shape,
        edit,
        inputs.anchorless_selector,
    )
    .map_err(|error| TestCaseError::fail(error.to_string()))?;
    let expectation = expectation_for(&generated.model, edit, generated.phase_origin);
    Ok(Case {
        edit,
        generated,
        expectation,
    })
}

/// Write the generated target and fragment into a fresh workspace.
///
/// Helpers propagate with `?` rather than `expect`, because Clippy's
/// `expect_used` is denied and `allow-expect-in-tests` covers only the
/// `#[test]` bodies themselves, not the helpers they call.
pub fn prepare_workspace(case: &Case) -> Result<Workspace, TestCaseError> {
    let workspace = create_workspace().map_err(|error| TestCaseError::fail(error.to_string()))?;
    workspace
        .write_target(&case.generated.target)
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    workspace
        .write_fragment(&case.generated.fragment)
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    Ok(workspace)
}

/// Run the generated edit through the CLI, returning its output and warnings.
///
/// The request is built and run in process: a rejected edit must never reach
/// the filesystem, and the in-process path lets the test inspect the target
/// afterwards without a shell.
///
/// The mode is assigned to the parsed request's `global` field rather than
/// passed as `--in-place`, because the flag is only one of three inputs to that
/// field: an environment variable and a discovered `.mapsplice.toml` also feed
/// it, and a property test sharing a process with the configuration suite would
/// otherwise be at their mercy. Which *arguments* set the field is covered by
/// the CLI regressions and `tests/cli_ui.rs`.
pub fn run_case(
    workspace: &Workspace,
    case: &Case,
    mode: Mode,
) -> Result<CaseOutcome, MapspliceError> {
    let mut args = vec!["mapsplice".to_owned()];
    match case.edit {
        Edit::InsertTasksBefore { .. } => {
            args.push("insert".to_owned());
            args.push(workspace.target.to_string());
            args.push(case.edit.anchor(case.generated.phase_origin));
            args.push(workspace.fragment.to_string());
        }
        Edit::ReplaceTask { .. } | Edit::ReplaceTaskInPlace { .. } => {
            args.push("replace".to_owned());
            args.push(workspace.target.to_string());
            args.push(case.edit.anchor(case.generated.phase_origin));
            args.push(workspace.fragment.to_string());
        }
        Edit::DeleteTask { .. } | Edit::DeleteStep { .. } | Edit::DeletePhase { .. } => {
            args.push("delete".to_owned());
            args.push(workspace.target.to_string());
            args.push(case.edit.anchor(case.generated.phase_origin));
        }
    }
    let parsed = parse_cli_request(args)?;
    let request = CliRequest {
        global: GlobalOptions {
            in_place: mode == Mode::InPlace,
        },
        ..parsed
    };
    let outcome = run_request(request)?;
    let rendered = match mode {
        Mode::Preview => outcome.stdout.unwrap_or_default(),
        Mode::InPlace => read_target(workspace)?,
    };
    Ok(CaseOutcome {
        rendered,
        warnings: outcome.warnings,
    })
}

/// Read the target file back through the workspace capability.
fn read_target(workspace: &Workspace) -> Result<String, MapspliceError> {
    workspace
        .dir
        .read_to_string("target.md")
        .map_err(|error| MapspliceError::Io {
            action: "reading",
            path: workspace.target.clone(),
            source: error,
        })
}

#[cfg(test)]
mod tests {
    //! Tests that the shape options byte cannot override the independent
    //! line-ending and phase-origin dimensions.

    use super::{CaseInputs, build_case};
    use crate::{generation::Shape, oracle::STEP_COUNT};

    /// Setting the CRLF and zero-origin bits in `shape_options` does not
    /// override the explicit `crlf` and `zero_origin` fields.
    #[test]
    fn shape_options_masks_line_ending_and_origin_bits() {
        let selectors = [0u8; STEP_COUNT];
        let case = build_case(CaseInputs {
            step_selectors: &selectors,
            edit_selector: 0,
            shape_options: Shape::CRLF | Shape::ZERO_PHASE_ORIGIN,
            crlf: false,
            zero_origin: false,
            anchorless_selector: 0,
        })
        .expect("build_case should mask the CRLF and zero-origin bits");

        assert_eq!(
            case.generated.phase_origin, 1,
            "zero_origin false must keep phase origin one even when shape_options sets the bit"
        );
        assert!(
            !case.generated.target.contains('\r'),
            "crlf false must keep LF terminators even when shape_options sets the CRLF bit:\n{}",
            case.generated.target
        );
    }
}
