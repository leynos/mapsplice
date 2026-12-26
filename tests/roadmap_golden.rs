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

/// Exercise structural commands with and without a fragment fixture.
#[rstest]
#[case::append_phase("append_phase", GoldenCommand::Append)]
#[case::insert_phase_before("insert_phase_before", GoldenCommand::InsertBefore { anchor: "2" })]
#[case::insert_task_before("insert_task_before", GoldenCommand::InsertBefore { anchor: "1.1.2" })]
#[case::delete_task("delete_task", GoldenCommand::Delete { anchor: "1.1.2" })]
#[case::delete_continuations("delete_task_preserves_two_space_continuations", GoldenCommand::Delete { anchor: "1.1.2" })]
#[case::replace_step("replace_step", GoldenCommand::Replace { anchor: "1.2" })]
#[case::replace_continuations("replace_task_preserves_two_space_continuations", GoldenCommand::Replace { anchor: "1.1.2" })]
#[case::replace_sub_task("replace_sub_task", GoldenCommand::Replace { anchor: "1.1.1.2" })]
#[case::footnote_citations_preserved("footnote_citations_preserved", GoldenCommand::Delete { anchor: "1.1.2" })]
fn structural_edits_match_expected_source(
    workspace: TestResult<GoldenWorkspace>,
    #[case] fixture_name: &'static str,
    #[case] command: GoldenCommand,
) -> TestResult {
    let has_fragment = !matches!(command, GoldenCommand::Delete { .. });
    assert_golden_case(
        &workspace?,
        golden_success_case(fixture_name, command, has_fragment),
    )
}

/// Verify target source survives each standard structural insertion shape.
#[rstest]
#[case::wrapped_tasks("insert_step_preserves_wrapped_tasks", "1.1")]
#[case::wrapped_siblings("insert_task_preserves_wrapped_siblings", "1.1.2")]
#[case::fenced_ordered_markers("insert_task_preserves_fenced_ordered_markers", "1.1.2")]
#[case::fence_delimiter_content("insert_task_preserves_fence_delimiter_content", "1.1.2")]
#[case::fenced_sub_task_sibling("insert_sub_task_preserves_fenced_sibling", "1.1.1.1")]
#[case::insert_step_after("insert_step_after", "1.1")]
#[case::insert_continuations("insert_task_preserves_two_space_continuations", "1.1.2")]
#[case::insert_sub_task_after("insert_sub_task_after", "1.1.1.1")]
#[case::preamble_preserved("preamble_preserved", "1.1.1")]
#[case::phase_step_task_surface("phase_step_task_surface", "1")]
#[case::multi_line_task_body("multi_line_task_body", "1.1.2")]
#[case::nested_bullets("nested_bullets", "1.1.2")]
#[case::ordered_list_task_body("ordered_list_task_body", "1.1.2")]
#[case::tables_preserved("tables_preserved", "1.1.2")]
#[case::code_blocks_preserved("code_blocks_preserved", "1.1.2")]
#[case::comment_blocks_preserved("comment_blocks_preserved", "1.1.2")]
#[case::literal_backslash_escape("literal_backslash_escape", "1.1.1")]
#[case::addendum_body_surface("addendum_body_surface", "1.1.1")]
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
#[case::section_reference("section_reference")]
#[case::version_quantity("version_quantity")]
#[case::section_reference_outside_requires("section_reference_outside_requires")]
#[case::substring_non_match("substring_non_match")]
#[case::multi_id_requires("multi_id_requires")]
fn phase_deletion_handles_references(
    workspace: TestResult<GoldenWorkspace>,
    #[case] fixture_name: &'static str,
) -> TestResult {
    assert_golden_case(&workspace?, reference_delete_case(fixture_name, "1"))
}
