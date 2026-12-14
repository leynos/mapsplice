//! Completion golden fixtures for in-place checkbox edits.

use rstest::{fixture, rstest};

use super::golden::{
    GoldenCommand,
    GoldenWorkspace,
    SuccessOutput,
    TestResult,
    assert_golden_case,
    create_workspace,
    golden_fixture,
    golden_success_output_case,
};

#[fixture]
fn workspace() -> TestResult<GoldenWorkspace> {
    let workspace = create_workspace()?;
    Ok(workspace)
}

/// How a completion scenario should present its result.
#[derive(Clone, Copy)]
enum CompleteOutput {
    /// Print the completed document and leave the target unchanged.
    Preview,
    /// Rewrite the target in place.
    InPlace,
    /// Rewrite in place on the first run and confirm the second is a no-op.
    Idempotent,
}

/// One completion golden scenario.
struct CompleteCase {
    /// Fixture directory holding `target.md` and `expected.md`.
    fixture: &'static str,
    /// Anchor to complete.
    anchor: &'static str,
    /// Configured suffix.
    suffix: Option<&'static str>,
    /// Unnumbered checkbox detail ordinal, when the scenario addresses one.
    detail: Option<usize>,
    /// Output mode under test.
    output: CompleteOutput,
}

impl CompleteCase {
    /// Build a preview case that prints the completed document.
    const fn preview(
        fixture: &'static str,
        anchor: &'static str,
        suffix: Option<&'static str>,
    ) -> Self {
        Self {
            fixture,
            anchor,
            suffix,
            detail: None,
            output: CompleteOutput::Preview,
        }
    }
}

#[rstest]
#[case::task_preview(CompleteCase::preview("complete_task_preview", "1.1.1", None))]
#[case::task_in_place(CompleteCase {
    fixture: "complete_task_preview",
    anchor: "1.1.1",
    suffix: None,
    detail: None,
    output: CompleteOutput::InPlace,
})]
#[case::dependency_preview(CompleteCase::preview("complete_dependency_preview", "1.1.1", None))]
#[case::dependency_in_place(CompleteCase {
    fixture: "complete_dependency_preview",
    anchor: "1.1.1",
    suffix: None,
    detail: None,
    output: CompleteOutput::InPlace,
})]
#[case::sub_task_preview(CompleteCase::preview("complete_sub_task_preview", "1.1.1.1", None))]
#[case::sub_task_in_place(CompleteCase {
    fixture: "complete_sub_task_preview",
    anchor: "1.1.1.1",
    suffix: None,
    detail: None,
    output: CompleteOutput::InPlace,
})]
#[case::wrapped_title_preview(CompleteCase::preview(
    "complete_wrapped_title_suffix",
    "1.1.1",
    Some("— done")
))]
#[case::wrapped_title_in_place(CompleteCase {
    fixture: "complete_wrapped_title_suffix",
    anchor: "1.1.1",
    suffix: Some("— done"),
    detail: None,
    output: CompleteOutput::InPlace,
})]
#[case::preview_completed(CompleteCase::preview(
    "complete_preview_completed",
    "1.1.1",
    Some("— done")
))]
#[case::in_place(CompleteCase {
    fixture: "complete_in_place",
    anchor: "1.1.2",
    suffix: None,
    detail: None,
    output: CompleteOutput::InPlace,
})]
#[case::untouched_idempotent(CompleteCase {
    fixture: "complete_idempotent",
    anchor: "1.1.1",
    suffix: Some("— done"),
    detail: None,
    output: CompleteOutput::Idempotent,
})]
#[case::detail_preview(CompleteCase {
    fixture: "complete_unnumbered_detail",
    anchor: "1.1.1",
    suffix: None,
    detail: Some(1),
    output: CompleteOutput::Preview,
})]
#[case::detail_in_place(CompleteCase {
    fixture: "complete_unnumbered_detail",
    anchor: "1.1.1",
    suffix: None,
    detail: Some(1),
    output: CompleteOutput::InPlace,
})]
#[case::detail_suffix_idempotent(CompleteCase {
    fixture: "complete_unnumbered_detail_suffix",
    anchor: "1.1.1",
    suffix: Some("— done"),
    detail: Some(1),
    output: CompleteOutput::Idempotent,
})]
fn complete_golden_cases(
    workspace: TestResult<GoldenWorkspace>,
    #[case] case: CompleteCase,
) -> TestResult {
    let expected = golden_fixture(case.fixture, "expected.md");
    let output = match case.output {
        CompleteOutput::Preview => SuccessOutput::StdoutTargetUnchanged { expected },
        CompleteOutput::InPlace => SuccessOutput::InPlaceSuccess { expected },
        CompleteOutput::Idempotent => SuccessOutput::InPlaceIdempotent { expected },
    };
    assert_golden_case(
        &workspace?,
        golden_success_output_case(
            case.fixture,
            GoldenCommand::Complete {
                anchor: case.anchor,
                suffix: case.suffix,
                detail: case.detail,
            },
            false,
            output,
        ),
    )
}
