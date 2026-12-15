//! Typed case metadata for golden roadmap fixture tests.
//!
//! This module defines the vocabulary consumed by `runner.rs` to execute
//! `mapsplice` in a `workspace.rs` fixture directory and by `assertions.rs` to
//! validate the resulting output or typed failure.

#[derive(Clone, Copy, Debug)]
pub(crate) struct GoldenCase {
    pub(crate) name: &'static str,
    pub(crate) command: GoldenCommand,
    pub(crate) target: FixturePath,
    pub(crate) fragment: Option<FixturePath>,
    pub(crate) expectation: GoldenExpectation,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct GoldenFailureSpec {
    pub(crate) name: &'static str,
    pub(crate) command: GoldenCommand,
    pub(crate) fragment: Option<FixturePath>,
    pub(crate) error: ExpectedError,
    pub(crate) output: FailureOutput,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum GoldenCommand {
    /// Append the fragment to the target roadmap.
    Append,
    /// Insert the fragment before the addressed roadmap item.
    InsertBefore { anchor: &'static str },
    /// Insert the fragment after the addressed roadmap item.
    InsertAfter { anchor: &'static str },
    /// Delete the addressed roadmap item without using a fragment.
    Delete { anchor: &'static str },
    /// Replace the addressed roadmap item with the fragment.
    Replace { anchor: &'static str },
    /// Mark the addressed item or one of its details as done without a fragment.
    Complete {
        anchor: &'static str,
        suffix: Option<&'static str>,
        detail: Option<usize>,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum GoldenExpectation {
    Success {
        output: SuccessOutput,
    },
    Failure {
        error: ExpectedError,
        output: FailureOutput,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SuccessOutput {
    /// Assert command stdout equals the expected fixture.
    Stdout { expected: FixturePath },
    /// Assert stdout equals the expected fixture without running the formatter gate.
    ///
    /// This is reserved for fixtures that deliberately preserve source the
    /// house formatter cannot represent without changing it.
    StdoutPreservedSource { expected: FixturePath },
    /// Assert command stdout equals the expected fixture and the target is unchanged.
    StdoutTargetUnchanged { expected: FixturePath },
    /// Assert in-place mode writes the expected fixture to the target with no stdout.
    InPlaceSuccess { expected: FixturePath },
    /// Assert an in-place success and that a second identical run changes nothing.
    InPlaceIdempotent { expected: FixturePath },
    /// Assert command stdout reproduces the original target exactly.
    OriginalTargetStdout,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FailureOutput {
    /// Assert the target remains byte-identical after a non-in-place failure.
    TargetUnchanged,
    /// Assert the target remains byte-identical after an in-place failure.
    InPlaceTargetUnchanged,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ExpectedError {
    /// Expect an invalid-roadmap diagnostic.
    InvalidRoadmap,
    /// Expect a dangling dependency diagnostic.
    DanglingDependency,
    /// Expect an append-specific source/fragment level mismatch diagnostic.
    AppendLevelMismatch,
    /// Expect a source/fragment level mismatch diagnostic.
    LevelMismatch,
    /// Expect a missing-anchor diagnostic.
    MissingAnchor,
    /// Expect a completion rejection for an anchor without a checkbox.
    UnsupportedAnchorLevel,
    /// Expect a completion rejection for an absent unnumbered detail.
    DetailOutOfRange,
    /// Expect a fail-closed completion edit diagnostic.
    UnsafeCompletionEdit,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FixturePath {
    /// Fixture under `tests/fixtures/reference_rewrite/<name>.<kind>.md`.
    Reference {
        name: &'static str,
        kind: FixtureKind,
    },
    /// Fixture under `tests/fixtures/golden/<case>/<file>`.
    Golden {
        case: &'static str,
        file: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum FixtureKind {
    /// Expected output fixture.
    Expected,
    /// Input target fixture.
    Input,
}

impl FixtureKind {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Expected => "expected",
            Self::Input => "input",
        }
    }
}

impl GoldenExpectation {
    pub(crate) const fn is_in_place(self) -> bool {
        matches!(
            self,
            Self::Success {
                output: SuccessOutput::InPlaceSuccess { .. }
                    | SuccessOutput::InPlaceIdempotent { .. },
            } | Self::Failure {
                output: FailureOutput::InPlaceTargetUnchanged,
                ..
            }
        )
    }
}

pub(crate) const fn golden_success_case(
    name: &'static str,
    command: GoldenCommand,
    has_fragment: bool,
) -> GoldenCase {
    golden_success_output_case(
        name,
        command,
        has_fragment,
        SuccessOutput::Stdout {
            expected: golden_fixture(name, "expected.md"),
        },
    )
}

pub(crate) const fn golden_success_output_case(
    name: &'static str,
    command: GoldenCommand,
    has_fragment: bool,
    output: SuccessOutput,
) -> GoldenCase {
    GoldenCase {
        name,
        command,
        target: golden_fixture(name, "target.md"),
        fragment: golden_fragment(name, has_fragment),
        expectation: GoldenExpectation::Success { output },
    }
}

pub(crate) const fn golden_failure_case(spec: GoldenFailureSpec) -> GoldenCase {
    GoldenCase {
        name: spec.name,
        command: spec.command,
        target: golden_fixture(spec.name, "target.md"),
        fragment: spec.fragment,
        expectation: GoldenExpectation::Failure {
            error: spec.error,
            output: spec.output,
        },
    }
}

pub(crate) const fn golden_fixture(case: &'static str, file: &'static str) -> FixturePath {
    FixturePath::Golden { case, file }
}

const fn golden_fragment(case: &'static str, has_fragment: bool) -> Option<FixturePath> {
    if has_fragment {
        Some(golden_fixture(case, "fragment.md"))
    } else {
        None
    }
}

/// Build a delete case from the named reference fixture pair.
///
/// The case name and reference fixture name intentionally share the same
/// identifier; callers must keep the matching `*.input.md` and `*.expected.md`
/// files in sync with `name`.
pub(crate) const fn reference_delete_case(name: &'static str, anchor: &'static str) -> GoldenCase {
    GoldenCase {
        name,
        command: GoldenCommand::Delete { anchor },
        target: FixturePath::Reference {
            name,
            kind: FixtureKind::Input,
        },
        fragment: None,
        expectation: GoldenExpectation::Success {
            output: SuccessOutput::Stdout {
                expected: FixturePath::Reference {
                    name,
                    kind: FixtureKind::Expected,
                },
            },
        },
    }
}
