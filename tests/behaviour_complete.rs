//! Behavioural coverage for in-place completion.

mod steps;

#[path = "support/cli.rs"]
mod support;

use rstest_bdd_macros::scenario;
use steps::{CliFixture, cli_state};

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Complete ticks a task in the preview without touching the file"
)]
fn complete_ticks_task_in_preview(cli_state: CliFixture) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Complete in place adds the done marker before terminal punctuation"
)]
fn complete_in_place_adds_done_marker(
    cli_state: CliFixture,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Completing an already completed task changes nothing"
)]
fn completing_completed_task_changes_nothing(
    cli_state: CliFixture,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Previewing an already completed task prints the unchanged roadmap"
)]
fn previewing_completed_task_prints_the_roadmap(
    cli_state: CliFixture,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Complete rejects a step anchor because a step has no checkbox"
)]
fn complete_rejects_step_anchor(cli_state: CliFixture) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Complete ticks an unnumbered detail in place with the done marker"
)]
fn complete_ticks_unnumbered_detail(
    cli_state: CliFixture,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Complete rejects an out-of-range unnumbered detail"
)]
fn complete_rejects_out_of_range_detail(
    cli_state: CliFixture,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Completing a task does not diagnose anchor-free clauses"
)]
fn completing_task_does_not_diagnose_anchorless(
    cli_state: CliFixture,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Completing a multibyte title wraps the done marker at its character column"
)]
fn completing_multibyte_title_wraps_at_character_column(
    cli_state: CliFixture,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}

#[scenario(
    path = "tests/features/mapsplice.feature",
    name = "Completing a task preserves mixed footnote endings byte for byte"
)]
fn completing_task_preserves_mixed_footnote_endings(
    cli_state: CliFixture,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = cli_state?;
    Ok(())
}
