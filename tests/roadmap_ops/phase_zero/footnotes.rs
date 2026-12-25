//! Phase-zero edits must rescue definitions used by surviving phases.

use rstest::rstest;

use super::{
    TestResult,
    Workspace,
    ZERO_PHASE_FRAGMENT,
    run_edit_in_mode,
    run_from_args,
    workspace,
};

/// Extra spaces distinguish the original definition from canonical rendering.
const CITED_TARGET: &str = concat!(
    "# Roadmap\n\n## 0. First\n\n### 0.1. Removed\n\n",
    "- [ ] 0.1.1. Task.[^a]\n\n[^a]:   Exact.\n\n",
    "## 1. Next\n\n### 1.1. Survivor\n\n- [ ] 1.1.1. Keep.[^a]\n",
);

#[rstest]
#[serial_test::serial(observability_metrics)]
fn phase_zero_edit_rescues_shared_definition(
    workspace: TestResult<Workspace>,
    #[values(false, true)] replace: bool,
) -> TestResult<()> {
    let ws = workspace?;
    ws.write_target(CITED_TARGET)?;
    if replace {
        ws.write_fragment(ZERO_PHASE_FRAGMENT)?;
        run_edit_in_mode(&ws, "replace", Some(("0", false)), true)?;
    } else {
        run_from_args(["mapsplice", "--in-place", "delete", ws.target.as_str(), "0"])?;
    }
    let edited = ws.read_target()?;
    assert_rescued_definition(&edited, replace);
    Ok(())
}

/// Check that the edit took effect and kept exactly one original definition.
fn assert_rescued_definition(edited: &str, replace: bool) {
    assert!(
        !edited.contains("## 0. First"),
        "original phase survived: {edited}"
    );
    assert_eq!(
        edited.contains("## 0. Foundations"),
        replace,
        "unexpected phase zero: {edited}"
    );
    assert!(
        edited.contains("Keep.[^a]"),
        "surviving citation changed: {edited}"
    );
    assert_eq!(
        edited.matches("[^a]:").count(),
        1,
        "expected one definition: {edited}"
    );
    assert!(
        edited.contains("\n[^a]:   Exact.\n"),
        "definition bytes changed: {edited}"
    );
}

#[rstest]
#[serial_test::serial(observability_metrics)]
fn invalid_phase_zero_replacement_leaves_shared_definition_in_place(
    workspace: TestResult<Workspace>,
) -> TestResult<()> {
    let ws = workspace?;
    ws.write_target(CITED_TARGET)?;
    ws.write_fragment(super::PHASE_FRAGMENT)?;
    let error = run_edit_in_mode(&ws, "replace", Some(("0", false)), true)
        .expect_err("a positive fragment cannot replace phase zero");
    assert_rejected_edit(&error.to_string(), &ws.read_target()?);
    Ok(())
}

/// Check the diagnostic and the complete file after validation fails.
fn assert_rejected_edit(error: &str, target: &str) {
    assert!(
        error.contains("replacing phase 0 requires a fragment beginning with phase 0"),
        "expected the phase-zero replacement diagnostic, got {error}"
    );
    assert_eq!(
        target, CITED_TARGET,
        "rejected edit changed the cited roadmap"
    );
}
