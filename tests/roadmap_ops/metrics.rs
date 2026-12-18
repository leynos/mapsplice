//! Failure-metric coverage for `run_from_args`.
//!
//! Each public failure path must record exactly one failure with its stable
//! class: roadmap parsing, roadmap operations, export validation, filesystem
//! access, and Clap argument validation. Requested help and version output are
//! excluded and are asserted here beside those cases.

use mapsplice::{MapspliceError, metrics_snapshot, run_from_args};
use rstest::rstest;

use super::{
    ops_assertions::assert_equal,
    support::{TARGET_TWO_PHASES, TestResult, Workspace, workspace},
};

/// One failure path driven through the command-line boundary.
#[derive(Clone, Copy, Debug)]
enum FailureScenario {
    /// The target document is not a valid roadmap.
    Parse,
    /// The addressed anchor is absent.
    Operation,
    /// The committed export is not valid JSON.
    ExportValidation,
    /// The target file cannot be read.
    Io,
    /// A Clap value parser rejects the anchor.
    InvalidClapOption,
}

impl FailureScenario {
    /// Return the stable class the scenario must report.
    const fn expected_class(self) -> &'static str {
        match self {
            Self::Parse => "invalid_roadmap",
            Self::Operation => "anchor_not_found",
            Self::ExportValidation => "invalid_export",
            Self::Io => "io",
            Self::InvalidClapOption => "cli",
        }
    }

    /// Prepare the workspace files needed by the scenario.
    fn prepare(self, workspace: &Workspace) -> TestResult {
        match self {
            Self::Parse => workspace.write_target(""),
            Self::Operation | Self::InvalidClapOption => workspace.write_target(TARGET_TWO_PHASES),
            Self::ExportValidation => {
                workspace.write_target(TARGET_TWO_PHASES)?;
                workspace.dir.write("committed.json", "{ not json")?;
                Ok(())
            }
            Self::Io => Ok(()),
        }
    }
}

/// Return the command arguments that exercise one scenario.
///
/// The export path is owned by the returned vector because it is derived from
/// the workspace path and must outlive this function.
fn arguments(scenario: FailureScenario, workspace: &Workspace) -> Vec<String> {
    let target = workspace.target.as_str().to_owned();
    match scenario {
        FailureScenario::Parse | FailureScenario::Io => {
            vec![
                "mapsplice".to_owned(),
                "delete".to_owned(),
                target,
                "1".to_owned(),
            ]
        }
        FailureScenario::Operation => {
            vec![
                "mapsplice".to_owned(),
                "delete".to_owned(),
                target,
                "99".to_owned(),
            ]
        }
        FailureScenario::ExportValidation => vec![
            "mapsplice".to_owned(),
            "export".to_owned(),
            "--check".to_owned(),
            workspace
                .target
                .with_file_name("committed.json")
                .to_string(),
            target,
        ],
        FailureScenario::InvalidClapOption => vec![
            "mapsplice".to_owned(),
            "delete".to_owned(),
            target,
            "not-an-anchor".to_owned(),
        ],
    }
}

/// Run one scenario and return its error.
fn trigger(scenario: FailureScenario, workspace: &Workspace) -> MapspliceError {
    run_from_args(arguments(scenario, workspace))
        .expect_err("every failure scenario must fail the command")
}

/// Every failing command records exactly one failure with its stable class.
#[rstest]
#[case::parse(FailureScenario::Parse)]
#[case::operation(FailureScenario::Operation)]
#[case::export_validation(FailureScenario::ExportValidation)]
#[case::io(FailureScenario::Io)]
#[case::invalid_clap_option(FailureScenario::InvalidClapOption)]
#[serial_test::serial(observability_metrics)]
fn failing_commands_record_one_failure(
    #[case] scenario: FailureScenario,
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    scenario.prepare(&test_workspace)?;

    let before = metrics_snapshot();
    let error = trigger(scenario, &test_workspace);
    let after = metrics_snapshot();

    if after.failures != before.failures + 1 {
        return Err(format!(
            "{scenario:?}: exactly one failure should be recorded, before {} after {}",
            before.failures, after.failures
        )
        .into());
    }
    if error.class() != scenario.expected_class() {
        return Err(format!(
            "{scenario:?}: expected class {}, got {}",
            scenario.expected_class(),
            error.class()
        )
        .into());
    }
    Ok(())
}

/// Requested help and version output exits through Clap without a failure.
#[rstest]
#[serial_test::serial(observability_metrics)]
fn help_and_version_do_not_record_failures() {
    let before = metrics_snapshot();

    let help_error = run_from_args(["mapsplice", "--help"])
        .expect_err("help should be surfaced as clap display");
    let version_error = run_from_args(["mapsplice", "--version"])
        .expect_err("version should be surfaced as clap display");
    let after = metrics_snapshot();

    assert!(
        matches!(help_error, MapspliceError::Clap(_)),
        "help should be surfaced as a Clap display error, got {help_error:?}"
    );
    assert!(
        matches!(version_error, MapspliceError::Clap(_)),
        "version should be surfaced as a Clap display error, got {version_error:?}"
    );
    assert_equal(&after.failures, &before.failures);
}
