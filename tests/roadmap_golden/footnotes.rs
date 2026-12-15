//! Golden coverage for footnote robustness through rewriting commands.
//!
//! A footnote definition is citation source, not roadmap content. It must not
//! block a later task list, it must outlive the step it was written in, and an
//! untouched definition must keep its exact bytes when a sibling block is
//! rewritten. Each case pins the rendered result, so a regression changes a
//! committed expectation rather than passing silently.

use rstest::rstest;

use super::{
    golden::{GoldenCommand, GoldenWorkspace, TestResult, assert_golden_case, golden_success_case},
    workspace,
};

/// A definition written between two task lists is citation source: the second
/// list must open the same step and the definition must render ahead of the
/// merged task list rather than after it.
#[rstest]
fn footnote_definition_between_task_lists(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "footnote_definition_between_task_lists",
            GoldenCommand::InsertBefore { anchor: "1.1.2" },
            true,
        ),
    )
}

/// Deleting a step must not orphan a citation in a surviving step: the doomed
/// step's definition is carried into the next step.
#[rstest]
fn footnote_delete_step_rescues_definition(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "footnote_delete_step_rescues_definition",
            GoldenCommand::Delete { anchor: "1.1" },
            false,
        ),
    )
}

/// Replacing a step must likewise keep its definition, so a citation in a
/// surviving step still has its source.
#[rstest]
fn footnote_replace_step_rescues_definition(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "footnote_replace_step_rescues_definition",
            GoldenCommand::Replace { anchor: "1.1" },
            true,
        ),
    )
}

/// Deleting a phase must carry its definition into a surviving phase, so the
/// citation that phase holds is not orphaned.
#[rstest]
fn footnote_delete_phase_rescues_definition(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "footnote_delete_phase_rescues_definition",
            GoldenCommand::Delete { anchor: "1" },
            false,
        ),
    )
}

/// A dependency rewrite beside a definition must leave the definition's source
/// untouched, so content the canonical renderer cannot express (an image here)
/// survives instead of failing the rewrite.
#[rstest]
fn footnote_definition_source_preserved(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "footnote_definition_source_preserved",
            GoldenCommand::InsertBefore { anchor: "1.1.1" },
            true,
        ),
    )
}
