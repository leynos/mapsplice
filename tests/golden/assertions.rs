//! Assertion helpers for golden roadmap fixture outcomes.

use mapsplice::{MapspliceError, RoadmapError, RunOutcome};

use super::{
    ExpectedError,
    FailureOutput,
    GoldenWorkspace,
    SuccessOutput,
    TestResult,
    assert_gate_clean_rendered_output,
    expected_output,
    golden_fixture,
    read_optional_fixture,
};

pub(crate) struct SuccessAssertion<'a> {
    pub(crate) name: &'static str,
    pub(crate) workspace: &'a GoldenWorkspace,
    pub(crate) original_target: &'a str,
    pub(crate) output: SuccessOutput,
    pub(crate) outcome: &'a RunOutcome,
}

pub(crate) fn assert_success(assertion: &SuccessAssertion<'_>) -> TestResult {
    match assertion.output {
        SuccessOutput::Stdout { expected } => assert_stdout_fixture(assertion, expected)?,
        SuccessOutput::StdoutPreservedSource { expected } => {
            assert_stdout_preserved_source_fixture(assertion, expected)?;
        }
        SuccessOutput::StdoutTargetUnchanged { expected } => {
            assert_stdout_target_unchanged(assertion, expected)?;
        }
        SuccessOutput::InPlaceSuccess { expected }
        | SuccessOutput::InPlaceIdempotent { expected } => {
            assert_in_place_success(assertion, expected)?;
        }
        SuccessOutput::OriginalTargetStdout => {
            assert_stdout(assertion.name, assertion.outcome, assertion.original_target)?;
        }
    }
    assert_warnings(assertion.name, assertion.workspace, assertion.outcome)
}

/// Assert a successful command reported exactly the expected warnings.
///
/// A fixture with `expected_warnings.txt` must match it line for line after
/// replacing `<workspace>` with the temporary workspace root; a fixture without
/// one must report no warnings at all, so every existing success fixture also
/// sweeps for unexpected diagnostics.
pub(crate) fn assert_warnings(
    name: &'static str,
    workspace: &GoldenWorkspace,
    outcome: &RunOutcome,
) -> TestResult {
    let actual = outcome
        .warnings
        .iter()
        .map(|warning| {
            warning
                .to_string()
                .replace(workspace.root.as_str(), "<workspace>")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let expected = read_optional_fixture(golden_fixture(name, "expected_warnings.txt"))?
        .map_or_else(String::new, |fixture| {
            fixture.trim_end_matches('\n').to_owned()
        });
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "golden fixture `{name}` warnings differed\nexpected:\n{expected}\nactual:\n{actual}"
        )
        .into())
    }
}

fn assert_stdout_fixture(
    assertion: &SuccessAssertion<'_>,
    expected: super::FixturePath,
) -> TestResult {
    let expected_body = expected_output(expected)?;
    assert_stdout(assertion.name, assertion.outcome, &expected_body)
}

/// Assert an exact preserved-source fixture without normalizing its Markdown.
fn assert_stdout_preserved_source_fixture(
    assertion: &SuccessAssertion<'_>,
    expected: super::FixturePath,
) -> TestResult {
    let expected_body = expected_output(expected)?;
    let actual = assertion
        .outcome
        .stdout
        .as_deref()
        .ok_or_else(|| format!("golden fixture `{}` emitted no stdout", assertion.name))?;
    compare_text(assertion.name, "stdout", actual, &expected_body)
}

fn assert_stdout_target_unchanged(
    assertion: &SuccessAssertion<'_>,
    expected: super::FixturePath,
) -> TestResult {
    assert_stdout_fixture(assertion, expected)?;
    assert_target(
        assertion.name,
        assertion.workspace,
        assertion.original_target,
    )
}

fn assert_in_place_success(
    assertion: &SuccessAssertion<'_>,
    expected: super::FixturePath,
) -> TestResult {
    let expected_body = expected_output(expected)?;
    assert_no_stdout(assertion.name, assertion.outcome)?;
    assert_written_path(assertion.name, assertion.workspace, assertion.outcome)?;
    assert_rendered_target(assertion.name, assertion.workspace, &expected_body)
}

pub(crate) fn assert_stdout(name: &str, outcome: &RunOutcome, expected: &str) -> TestResult {
    let actual = outcome
        .stdout
        .as_deref()
        .ok_or_else(|| format!("golden fixture `{name}` emitted no stdout"))?;

    compare_text(name, "stdout", actual, expected)?;
    assert_gate_clean_rendered_output(name, actual)
}

fn assert_no_stdout(name: &str, outcome: &RunOutcome) -> TestResult {
    outcome.stdout.as_deref().map_or_else(
        || Ok(()),
        |actual| {
            Err(
                format!("golden fixture `{name}` emitted stdout in in-place mode:\n{actual}")
                    .into(),
            )
        },
    )
}

fn assert_written_path(
    name: &str,
    workspace: &GoldenWorkspace,
    outcome: &RunOutcome,
) -> TestResult {
    match outcome.written_path.as_ref() {
        Some(path) if path == &workspace.target => Ok(()),
        Some(path) => Err(format!(
            "golden fixture `{name}` wrote unexpected path `{path}` instead of `{}`",
            workspace.target
        )
        .into()),
        None => Err(format!("golden fixture `{name}` returned no written path").into()),
    }
}

fn assert_target(name: &str, workspace: &GoldenWorkspace, expected: &str) -> TestResult {
    let actual = workspace.target_contents()?;
    compare_text(name, "target", &actual, expected)
}

fn assert_rendered_target(name: &str, workspace: &GoldenWorkspace, expected: &str) -> TestResult {
    let actual = workspace.target_contents()?;
    compare_text(name, "target", &actual, expected)?;
    assert_gate_clean_rendered_output(name, &actual)
}

fn compare_text(name: &str, label: &str, actual: &str, expected: &str) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "golden fixture `{name}` {label} differed\nexpected:\n{expected}\nactual:\n{actual}"
        )
        .into())
    }
}

pub(crate) fn assert_expected_error(
    name: &str,
    actual: MapspliceError,
    expected: ExpectedError,
) -> TestResult {
    match (actual, expected) {
        (
            MapspliceError::Roadmap(RoadmapError::InvalidRoadmap { .. }),
            ExpectedError::InvalidRoadmap,
        )
        | (
            MapspliceError::Roadmap(RoadmapError::DanglingDependency { .. }),
            ExpectedError::DanglingDependency,
        )
        | (
            MapspliceError::Roadmap(RoadmapError::AppendLevelMismatch { .. }),
            ExpectedError::AppendLevelMismatch,
        )
        | (
            MapspliceError::Roadmap(RoadmapError::LevelMismatch { .. }),
            ExpectedError::LevelMismatch,
        )
        | (
            MapspliceError::Roadmap(RoadmapError::AnchorNotFound { .. }),
            ExpectedError::MissingAnchor,
        )
        | (
            MapspliceError::Roadmap(RoadmapError::UnsupportedAnchorLevel { .. }),
            ExpectedError::UnsupportedAnchorLevel,
        )
        | (
            MapspliceError::Roadmap(RoadmapError::DetailOutOfRange { .. }),
            ExpectedError::DetailOutOfRange,
        )
        | (
            MapspliceError::Roadmap(RoadmapError::UnsafeCompletionEdit { .. }),
            ExpectedError::UnsafeCompletionEdit,
        ) => Ok(()),
        (unexpected, expected_error) => Err(format!(
            "golden fixture `{name}` expected error {expected_error:?} but got `{unexpected}`"
        )
        .into()),
    }
}

pub(crate) fn assert_failure_output(
    name: &str,
    workspace: &GoldenWorkspace,
    original_target: &str,
    output: FailureOutput,
) -> TestResult {
    match output {
        FailureOutput::TargetUnchanged | FailureOutput::InPlaceTargetUnchanged => {
            assert_target(name, workspace, original_target)
        }
    }
}

#[cfg(test)]
mod tests {
    //! Verify completion diagnostics map to their expected golden classes.

    use mapsplice::{MapspliceError, RoadmapError, RoadmapItemLevel, parse_anchor};

    use super::{ExpectedError, assert_expected_error};
    use crate::golden::TestResult;

    #[test]
    fn completion_errors_map_to_their_expected_classes() -> TestResult {
        let anchor = parse_anchor("1.1.1")?;
        assert_expected_error(
            "unsupported_anchor_level",
            MapspliceError::Roadmap(RoadmapError::UnsupportedAnchorLevel {
                anchor,
                level: RoadmapItemLevel::Phase,
                location: None,
            }),
            ExpectedError::UnsupportedAnchorLevel,
        )?;
        assert_expected_error(
            "detail_out_of_range",
            MapspliceError::Roadmap(RoadmapError::DetailOutOfRange {
                anchor,
                requested: 1,
                available: 0,
                location: None,
            }),
            ExpectedError::DetailOutOfRange,
        )?;
        assert_expected_error(
            "unsafe_completion_edit",
            MapspliceError::Roadmap(RoadmapError::UnsafeCompletionEdit {
                anchor,
                reason: "test fixture".to_owned(),
            }),
            ExpectedError::UnsafeCompletionEdit,
        )
    }
}
