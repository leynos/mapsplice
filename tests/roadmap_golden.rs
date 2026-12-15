//! Golden fixture coverage for roadmap operations and contracts.

#[path = "roadmap_golden/complete_contracts.rs"]
mod complete_contracts;

#[path = "roadmap_golden/contracts.rs"]
mod contracts;

#[path = "roadmap_golden/fail_closed_contracts.rs"]
mod fail_closed_contracts;

#[path = "roadmap_golden/formatter_boundary.rs"]
mod formatter_boundary;

#[path = "roadmap_golden/footnotes.rs"]
mod footnotes;

mod golden;

#[path = "roadmap_golden/nested_requires.rs"]
mod nested_requires;

#[path = "roadmap_golden/replacement_continuity.rs"]
mod replacement_continuity;

use golden::{
    GoldenCommand,
    GoldenWorkspace,
    SuccessOutput,
    TestResult,
    assert_golden_case,
    create_workspace,
    golden_fixture,
    golden_success_case,
    golden_success_output_case,
    reference_delete_case,
};
use rstest::{fixture, rstest};

#[fixture]
pub(crate) fn workspace() -> TestResult<GoldenWorkspace> {
    let workspace = create_workspace()?;
    Ok(workspace)
}

#[rstest]
fn append_phase(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case("append_phase", GoldenCommand::Append, true),
    )
}

#[rstest]
fn insert_phase_before(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "insert_phase_before",
            GoldenCommand::InsertBefore { anchor: "2" },
            true,
        ),
    )
}

#[rstest]
fn insert_step_after(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "insert_step_after",
            GoldenCommand::InsertAfter { anchor: "1.1" },
            true,
        ),
    )
}

/// Verify target source survives each standard structural insertion shape.
#[rstest]
#[case::wrapped_tasks("insert_step_preserves_wrapped_tasks", "1.1")]
#[case::wrapped_siblings("insert_task_preserves_wrapped_siblings", "1.1.2")]
#[case::fenced_ordered_markers("insert_task_preserves_fenced_ordered_markers", "1.1.2")]
#[case::fence_delimiter_content("insert_task_preserves_fence_delimiter_content", "1.1.2")]
#[case::fenced_sub_task_sibling("insert_sub_task_preserves_fenced_sibling", "1.1.1.1")]
fn standard_insertions_preserve_target_source(
    workspace: TestResult<GoldenWorkspace>,
    #[case] fixture_name: &'static str,
    #[case] anchor: &'static str,
) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(fixture_name, GoldenCommand::InsertAfter { anchor }, true),
    )
}

#[rstest]
fn insert_task_preserves_indented_code_markers(
    workspace: TestResult<GoldenWorkspace>,
) -> TestResult {
    let mut case = golden_success_output_case(
        "insert_task_preserves_indented_code_markers",
        GoldenCommand::InsertAfter { anchor: "1.1.2" },
        true,
        SuccessOutput::StdoutPreservedSource {
            expected: golden_fixture(
                "insert_task_preserves_indented_code_markers",
                "expected.txt",
            ),
        },
    );
    case.target = golden_fixture("insert_task_preserves_indented_code_markers", "target.txt");

    assert_golden_case(&workspace?, case)
}

#[rstest]
fn insert_task_before(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "insert_task_before",
            GoldenCommand::InsertBefore { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn insert_task_preserves_two_space_continuations(
    workspace: TestResult<GoldenWorkspace>,
) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "insert_task_preserves_two_space_continuations",
            GoldenCommand::InsertAfter { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn insert_sub_task_after(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "insert_sub_task_after",
            GoldenCommand::InsertAfter { anchor: "1.1.1.1" },
            true,
        ),
    )
}

#[rstest]
fn delete_task(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "delete_task",
            GoldenCommand::Delete { anchor: "1.1.2" },
            false,
        ),
    )
}

#[rstest]
fn delete_task_preserves_two_space_continuations(
    workspace: TestResult<GoldenWorkspace>,
) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "delete_task_preserves_two_space_continuations",
            GoldenCommand::Delete { anchor: "1.1.2" },
            false,
        ),
    )
}

#[rstest]
fn replace_step(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "replace_step",
            GoldenCommand::Replace { anchor: "1.2" },
            true,
        ),
    )
}

#[rstest]
fn replace_task_preserves_two_space_continuations(
    workspace: TestResult<GoldenWorkspace>,
) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "replace_task_preserves_two_space_continuations",
            GoldenCommand::Replace { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn replace_sub_task(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "replace_sub_task",
            GoldenCommand::Replace { anchor: "1.1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn preamble_preserved(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "preamble_preserved",
            GoldenCommand::InsertAfter { anchor: "1.1.1" },
            true,
        ),
    )
}

#[rstest]
fn phase_step_task_surface(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "phase_step_task_surface",
            GoldenCommand::InsertAfter { anchor: "1" },
            true,
        ),
    )
}

#[rstest]
fn multi_line_task_body(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "multi_line_task_body",
            GoldenCommand::InsertAfter { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn nested_bullets(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "nested_bullets",
            GoldenCommand::InsertAfter { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn ordered_list_task_body(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "ordered_list_task_body",
            GoldenCommand::InsertAfter { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn tables_preserved(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "tables_preserved",
            GoldenCommand::InsertAfter { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn code_blocks_preserved(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "code_blocks_preserved",
            GoldenCommand::InsertAfter { anchor: "1.1.2" },
            true,
        ),
    )
}

/// HTML comments the renderer already preserves must stay byte for byte while
/// a structural edit rewrites the surrounding roadmap.
#[rstest]
fn comment_blocks_preserved(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "comment_blocks_preserved",
            GoldenCommand::InsertAfter { anchor: "1.1.2" },
            true,
        ),
    )
}

#[rstest]
fn literal_backslash_escape(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "literal_backslash_escape",
            GoldenCommand::InsertAfter { anchor: "1.1.1" },
            true,
        ),
    )
}

#[rstest]
fn addendum_body_surface(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "addendum_body_surface",
            GoldenCommand::InsertAfter { anchor: "1.1.1" },
            true,
        ),
    )
}

#[rstest]
fn footnote_citations_preserved(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(
            "footnote_citations_preserved",
            GoldenCommand::Delete { anchor: "1.1.2" },
            false,
        ),
    )
}

#[rstest]
fn section_reference(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(&workspace?, reference_delete_case("section_reference", "1"))
}

#[rstest]
fn version_quantity(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(&workspace?, reference_delete_case("version_quantity", "1"))
}

#[rstest]
fn section_reference_outside_requires(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        reference_delete_case("section_reference_outside_requires", "1"),
    )
}

#[rstest]
fn substring_non_match(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(
        &workspace?,
        reference_delete_case("substring_non_match", "1"),
    )
}

#[rstest]
fn multi_id_requires(workspace: TestResult<GoldenWorkspace>) -> TestResult {
    assert_golden_case(&workspace?, reference_delete_case("multi_id_requires", "1"))
}
