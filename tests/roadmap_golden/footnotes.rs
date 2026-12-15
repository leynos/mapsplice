//! Golden coverage for footnote robustness through rewriting commands.
//!
//! A footnote definition is citation source, not roadmap content. It must
//! outlive the step or phase it was written in, and an untouched definition
//! must keep its exact bytes when a sibling block is rewritten. Each case pins
//! the rendered result, so a regression changes a committed expectation rather
//! than passing silently.
//!
//! A definition written between two task lists is deliberately absent here.
//! Every `target.md` in this tree must render byte-for-byte unchanged (see
//! `render_tests`), but that shape is normalised by design: the two lists
//! merge and the definition moves ahead of them. `tests/roadmap_footnotes.rs`
//! pins that normalisation instead.

use rstest::rstest;

use super::{
    golden::{GoldenCommand, GoldenWorkspace, TestResult, assert_golden_case, golden_success_case},
    workspace,
};

/// One fixture and the command that rewrites it.
///
/// The fixture directory holds `target.md`, the optional `fragment.md`, and the
/// exact `expected.md`, so the case is fully described by its name and command.
struct FootnoteCase {
    /// Fixture directory under `tests/fixtures/golden`.
    name: &'static str,
    /// Command and anchor the fixture is rewritten with.
    command: GoldenCommand,
    /// Whether the command reads a fragment fixture.
    has_fragment: bool,
}

#[rstest]
#[case::delete_step_rescues_definition(FootnoteCase {
    name: "footnote_delete_step_rescues_definition",
    command: GoldenCommand::Delete { anchor: "1.1" },
    has_fragment: false,
})]
#[case::replace_step_rescues_definition(FootnoteCase {
    name: "footnote_replace_step_rescues_definition",
    command: GoldenCommand::Replace { anchor: "1.1" },
    has_fragment: true,
})]
#[case::delete_phase_rescues_definition(FootnoteCase {
    name: "footnote_delete_phase_rescues_definition",
    command: GoldenCommand::Delete { anchor: "1" },
    has_fragment: false,
})]
#[case::definition_source_preserved(FootnoteCase {
    name: "footnote_definition_source_preserved",
    command: GoldenCommand::InsertBefore { anchor: "1.1.1" },
    has_fragment: true,
})]
fn footnote_robustness_cases(
    workspace: TestResult<GoldenWorkspace>,
    #[case] case: FootnoteCase,
) -> TestResult {
    assert_golden_case(
        &workspace?,
        golden_success_case(case.name, case.command, case.has_fragment),
    )
}
