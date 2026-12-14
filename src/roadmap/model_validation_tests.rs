//! Error-path tests for the document boundary validator.

use super::*;
use crate::roadmap::{PhaseNumber, StepNumber, TaskNumber, parse_roadmap};

/// A valid document with one task and one sub-task.
fn document() -> RoadmapDocument {
    parse_roadmap(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task.\n",
        "  - [ ] 1.1.1.1. Sub-task.\n",
    ))
    .expect("the fixture should parse")
}

#[test]
fn an_empty_document_is_rejected() {
    let error = RoadmapDocument::new()
        .validate_well_formed()
        .expect_err("an empty document is not well formed");

    assert!(
        error.to_string().contains("at least one numbered phase"),
        "unexpected error: {error}"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the validation fixture has an exact known shape"
)]
fn a_mismatched_step_parent_is_rejected() {
    let mut roadmap = document();
    roadmap.phases[0].steps[0].number =
        StepNumber::new(PhaseNumber::new(2).expect("positive phase"), 1).expect("positive step");
    let error = roadmap
        .validate_well_formed()
        .expect_err("a step under the wrong phase is not well formed");

    assert!(
        error.to_string().contains("does not belong to phase"),
        "unexpected error: {error}"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the validation fixture has an exact known shape"
)]
fn a_mismatched_task_parent_is_rejected() {
    let mut roadmap = document();
    let step =
        StepNumber::new(PhaseNumber::new(2).expect("positive phase"), 1).expect("positive step");
    roadmap.phases[0].steps[0].tasks_mut()[0].number =
        TaskNumber::new(step, 1).expect("positive task");
    let error = roadmap
        .validate_well_formed()
        .expect_err("a task under the wrong step is not well formed");

    assert!(
        error.to_string().contains("does not belong to step"),
        "unexpected error: {error}"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the validation fixture has an exact known shape"
)]
fn a_duplicate_task_identity_is_rejected() {
    let mut roadmap = document();
    let duplicate = roadmap.phases[0].steps[0].tasks()[0].clone();
    roadmap.phases[0].steps[0].tasks_mut().push(duplicate);
    let error = roadmap
        .validate_well_formed()
        .expect_err("two tasks may not share one identity");

    assert!(
        error.to_string().contains("duplicate task identity"),
        "unexpected error: {error}"
    );
}

#[test]
#[expect(
    clippy::indexing_slicing,
    reason = "the validation fixture has an exact known shape"
)]
fn an_orphaned_structural_child_is_rejected() {
    let mut roadmap = document();
    roadmap.phases[0].steps[0].tasks_mut()[0].remove_sub_task_without_child_update_for_test(0);
    let error = roadmap
        .validate_well_formed()
        .expect_err("the child marker outlives its sub-task");

    assert!(
        error
            .to_string()
            .contains("inconsistent structural sub-task children"),
        "unexpected error: {error}"
    );
}

#[test]
fn canonical_numbering_rejects_a_non_contiguous_document() {
    let roadmap = parse_roadmap(concat!(
        "## 8. Phase\n\n",
        "### 8.2. Step\n\n",
        "- [ ] 8.2.3. Task.\n",
    ))
    .expect("a non-canonical input may parse");

    let error = roadmap
        .validate_canonical_numbering()
        .expect_err("the input numbering is not canonical");

    assert!(
        error
            .to_string()
            .contains("not the expected canonical number"),
        "unexpected error: {error}"
    );
}
