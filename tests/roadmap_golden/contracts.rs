//! Contract-focused golden fixture coverage.

use rstest::{fixture, rstest};

use super::golden::{
    ExpectedError,
    FailureOutput,
    GoldenCase,
    GoldenCommand,
    GoldenFailureSpec,
    GoldenWorkspace,
    SuccessOutput,
    TestResult,
    assert_golden_case,
    create_workspace,
    golden_failure_case,
    golden_fixture,
    golden_success_case,
    golden_success_output_case,
};
#[fixture]
fn workspace() -> TestResult<GoldenWorkspace> {
    let workspace = create_workspace()?;
    Ok(workspace)
}

#[rstest]
fn f1_minimal_untouched_content(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "f1_minimal_untouched_content",
            GoldenCommand::Replace { anchor: "1.1.1" },
            true,
        ),
    )
}

#[rstest]
fn f2_minimal_renumber_diff(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "f2_minimal_renumber_diff",
            GoldenCommand::InsertBefore { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn f3_c5_identity_replace(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_output_case(
            "f3_c5_identity_replace",
            GoldenCommand::Replace { anchor: "1.1.1" },
            true,
            SuccessOutput::OriginalTargetStdout,
        ),
    )
}

/// Preserve document text in consumers and fragments while renumbering anchors.
#[rstest]
#[case::delete(golden_success_case(
    "external_requires_delete",
    GoldenCommand::Delete { anchor: "1" },
    false,
))]
#[case::insert(golden_success_case(
    "external_requires_insert",
    GoldenCommand::InsertBefore { anchor: "1.1.1" },
    true,
))]
#[case::replace(golden_success_case(
    "external_requires_replace",
    GoldenCommand::Replace { anchor: "1.1.1" },
    true,
))]
fn edits_preserve_design_document_references(
    workspace: TestResult<GoldenWorkspace>,
    #[case] scenario: GoldenCase,
) -> TestResult {
    assert_golden_case(&workspace?, scenario)
}

#[rstest]
fn f4_formatter_stability_smoke(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "f4_formatter_stability_smoke",
            GoldenCommand::InsertAfter { anchor: "1.1.1" },
            true,
        ),
    )
}

#[rstest]
fn c2_contiguous_renumber(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "c2_contiguous_renumber",
            GoldenCommand::InsertBefore { anchor: "2" },
            true,
        ),
    )
}

#[rstest]
fn c4_addendum_renumber(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "c4_addendum_renumber",
            GoldenCommand::InsertBefore { anchor: "1" },
            true,
        ),
    )
}

#[rstest]
fn c4_addendum_body_bullet_renumber(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    let case = golden_success_case(
        "c4_addendum_body_bullet_renumber",
        GoldenCommand::InsertBefore { anchor: "1.1.2" },
        true,
    );
    assert_golden_case(&workspace?, case)
}

#[rstest]
fn c4_addendum_render_fidelity(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "c4_addendum_render_fidelity",
            GoldenCommand::Delete { anchor: "1.1.2" },
            false,
        ),
    )
}

#[rstest]
fn c3_dangling_requires_failure(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_failure_case(GoldenFailureSpec {
            name: "c3_dangling_requires_failure",
            command: GoldenCommand::Delete { anchor: "1" },
            fragment: None,
            error: ExpectedError::DanglingDependency,
            output: FailureOutput::TargetUnchanged,
        }),
    )
}

#[rstest]
fn c6_stdout_target_unchanged(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_output_case(
            "c6_stdout_target_unchanged",
            GoldenCommand::InsertAfter { anchor: "1.1.1" },
            true,
            SuccessOutput::StdoutTargetUnchanged {
                expected: golden_fixture("c6_stdout_target_unchanged", "expected.md"),
            },
        ),
    )
}

#[rstest]
fn c6_in_place_success(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_output_case(
            "c6_in_place_success",
            GoldenCommand::Delete { anchor: "1.1.1" },
            false,
            SuccessOutput::InPlaceSuccess {
                expected: golden_fixture("c6_in_place_success", "expected.md"),
            },
        ),
    )
}

#[rstest]
fn f5_malformed_grammar_failure(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_failure_case(GoldenFailureSpec {
            name: "f5_malformed_grammar_failure",
            command: GoldenCommand::Delete { anchor: "1" },
            fragment: None,
            error: ExpectedError::InvalidRoadmap,
            output: FailureOutput::TargetUnchanged,
        }),
    )
}

#[rstest]
fn f5_level_mismatch_failure(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_failure_case(GoldenFailureSpec {
            name: "f5_level_mismatch_failure",
            command: GoldenCommand::InsertBefore { anchor: "1" },
            fragment: Some(golden_fixture("f5_level_mismatch_failure", "fragment.md")),
            error: ExpectedError::LevelMismatch,
            output: FailureOutput::TargetUnchanged,
        }),
    )
}

#[rstest]
fn f5_append_level_mismatch_failure(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_failure_case(GoldenFailureSpec {
            name: "f5_append_level_mismatch_failure",
            command: GoldenCommand::Append,
            fragment: Some(golden_fixture(
                "f5_append_level_mismatch_failure",
                "fragment.md",
            )),
            error: ExpectedError::AppendLevelMismatch,
            output: FailureOutput::InPlaceTargetUnchanged,
        }),
    )
}

#[rstest]
fn f5_render_failure_in_place(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_failure_case(GoldenFailureSpec {
            name: "f5_render_failure_in_place",
            command: GoldenCommand::Append,
            fragment: Some(golden_fixture("f5_render_failure_in_place", "fragment.md")),
            error: ExpectedError::InvalidRoadmap,
            output: FailureOutput::InPlaceTargetUnchanged,
        }),
    )
}

#[rstest]
fn f5_missing_anchor_in_place_failure(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_failure_case(GoldenFailureSpec {
            name: "f5_missing_anchor_in_place_failure",
            command: GoldenCommand::Delete { anchor: "99" },
            fragment: None,
            error: ExpectedError::MissingAnchor,
            output: FailureOutput::InPlaceTargetUnchanged,
        }),
    )
}
// to verify your resolution
/// Run a successful insert golden case that verifies the in-place result.
fn assert_insert_case(
    workspace: TestResult<GoldenWorkspace>,
    name: &'static str,
    command: GoldenCommand,
) -> TestResult {
    assert_golden_case(&workspace?, golden_success_case(name, command, true))
}

#[rstest]
fn c3_anchorless_requires_warning(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_insert_case(
        workspace,
        "c3_anchorless_requires_warning",
        GoldenCommand::InsertBefore { anchor: "1" },
    )
}

#[rstest]
fn c3_requires_outside_dependency_text_no_warning(
    workspace: TestResult<GoldenWorkspace>,
) -> TestResult {
    assert_insert_case(
        workspace,
        "c3_requires_outside_dependency_text_no_warning",
        GoldenCommand::InsertAfter { anchor: "1.1.1" },
    )
}
