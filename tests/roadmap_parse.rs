//! `rstest` coverage for roadmap anchor, fragment, and document parsing.

use mapsplice::{
    MapspliceError,
    RoadmapItemLevel,
    fragment_level,
    parse_anchor,
    parse_fragment_text,
    parse_roadmap_text,
};
use rstest::rstest;

const NESTED_TASK_AFTER_BODY_ITEM: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Parent task.\n",
    "  - Ordinary body item.\n",
    "  - [ ] 1.1.2. Nested roadmap task.\n",
);
const NESTED_TASK_AFTER_ADDENDUM: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Parent task.\n",
    "  - [ ] 1.1.1.1. Existing addendum.\n",
    "  - [ ] 1.1.2. Nested roadmap task.\n",
);

const fn invalid_roadmap_message(error: &MapspliceError) -> Option<&str> {
    match error {
        MapspliceError::InvalidRoadmap { message, .. } => Some(message.as_str()),
        _ => None,
    }
}

fn assert_invalid_roadmap_error(error: &MapspliceError, expected: &str) {
    assert_eq!(
        invalid_roadmap_message(error),
        Some(expected),
        "expected InvalidRoadmap error, got {error:?}",
    );
}

/// Assert the message and that the rejection names the offending source line.
fn assert_located_invalid_roadmap_error(
    error: &MapspliceError,
    expected: &str,
) -> mapsplice::SourceLocation {
    assert_invalid_roadmap_error(error, expected);
    match error {
        MapspliceError::InvalidRoadmap {
            location: Some(location),
            ..
        } => *location,
        other => panic!("expected a located InvalidRoadmap error, got {other:?}"),
    }
}

#[rstest]
#[case("8", "8")]
#[case("8.2", "8.2")]
#[case("8.2.3", "8.2.3")]
#[case("8.2.3.4", "8.2.3.4")]
fn parse_anchor_accepts_supported_forms(#[case] raw: &str, #[case] expected: &str) {
    let anchor = parse_anchor(raw).expect("supported anchors should parse");
    assert_eq!(anchor.to_string(), expected);
}

#[rstest]
#[case("8.")]
#[case("8.2.")]
#[case("0")]
#[case("01")]
#[case("8.02")]
#[case("8.2.0")]
#[case("8.2.3.0")]
#[case("a.b")]
#[case("8.2.3.4.5")]
#[case("4294967296")]
#[case("8.4294967296")]
#[case("99999999999999999999")]
fn parse_anchor_rejects_invalid_forms(#[case] raw: &str) {
    let error = parse_anchor(raw).expect_err("invalid anchors must be rejected");
    assert!(matches!(error, MapspliceError::InvalidAnchor { .. }));
}

#[rstest]
#[case(
    "## 9. Phase\n\n### 9.1. Step\n\n- [ ] 9.1.1. Task.\n",
    RoadmapItemLevel::Phase
)]
#[case("### 9.2. Step\n\n- [ ] 9.2.1. Task.\n", RoadmapItemLevel::Step)]
#[case("- [ ] 9.9.9. Task.\n", RoadmapItemLevel::Task)]
#[case("- [ ] 9.9.9.9. Sub-task.\n", RoadmapItemLevel::SubTask)]
fn parse_fragment_detects_supported_level(
    #[case] fragment: &str,
    #[case] expected: RoadmapItemLevel,
) {
    let parsed = parse_fragment_text(fragment).expect("supported fragment should parse");
    assert_eq!(fragment_level(&parsed), expected);
}

#[rstest]
#[case::ordered_task_list(
    "1. [ ] 9.9.1. Ordered task.\n",
    "roadmap task lists must be unordered checklist items"
)]
#[case::non_checklist_task_item(
    "- 9.9.1. Missing checklist marker.\n",
    "fragment must start with a phase heading, step heading, numbered task list, or numbered \
     sub-task list"
)]
#[case::task_paragraph_without_plain_text(
    concat!("- [ ] 9.9.1. First task.\n", "- [ ] **9.9.2. Bold task.**\n"),
    "fragment lists cannot mix numbered checklist items with ordinary bullets"
)]
#[case::sub_task_prefix_in_task_context(
    concat!("- [ ] 9.9.1. First task.\n", "- [ ] 9.9.2.1. Wrong level.\n"),
    "a fragment list must contain items from one structural level"
)]
fn parse_task_checklist_head_diagnostics(#[case] fragment: &str, #[case] expected: &str) {
    let error = parse_fragment_text(fragment).expect_err("malformed task item should fail");

    assert_invalid_roadmap_error(&error, expected);
}

#[rstest]
#[case::sub_task_paragraph_without_plain_text(
    concat!(
        "- [ ] 9.9.1.1. First sub-task.\n",
        "- [ ] **9.9.1.2. Bold sub-task.**\n",
    ),
    "fragment lists cannot mix numbered checklist items with ordinary bullets"
)]
#[case::task_prefix_in_sub_task_context(
    concat!("- [ ] 9.9.1.1. First sub-task.\n", "- [ ] 9.9.2. Wrong level.\n"),
    "a fragment list must contain items from one structural level"
)]
fn parse_sub_task_fragment_checklist_head_diagnostics(
    #[case] fragment: &str,
    #[case] expected: &str,
) {
    let error = parse_fragment_text(fragment).expect_err("malformed sub-task item should fail");

    assert_invalid_roadmap_error(&error, expected);
}

#[rstest]
#[case::ordered_nested_sub_task_list(
    concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  1. [ ] 1.1.1.1. Ordered sub-task.\n",
    ),
    "roadmap sub-task lists must be unordered checklist items"
)]
fn parse_nested_sub_task_checklist_head_diagnostics(#[case] roadmap: &str, #[case] expected: &str) {
    let error = parse_roadmap_text(roadmap).expect_err("malformed sub-task item should fail");

    assert_invalid_roadmap_error(&error, expected);
}

#[rstest]
#[case::ordinary_body_before_task_level_item(NESTED_TASK_AFTER_BODY_ITEM)]
#[case::addendum_before_task_level_item(NESTED_TASK_AFTER_ADDENDUM)]
fn parse_nested_task_lists_reject_task_level_items_after_other_items(#[case] roadmap: &str) {
    let error =
        parse_roadmap_text(roadmap).expect_err("nested task-level roadmap items must be rejected");

    assert_invalid_roadmap_error(
        &error,
        "nested roadmap task lists must use sub-task numbers",
    );
}

#[rstest]
fn parse_rejects_numbered_details_beneath_other_details() {
    let roadmap = concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] Unnumbered detail.\n",
        "    - [ ] 1.1.1.1. Nested numbered detail.\n",
    );

    let error =
        parse_roadmap_text(roadmap).expect_err("the export adapter cannot represent this nesting");

    let location = assert_located_invalid_roadmap_error(
        &error,
        "numbered checkbox details are not valid beneath a checkbox detail",
    );
    assert_eq!(
        location.line, 7,
        "the rejection should point at the nested item, got {location}"
    );
    assert_eq!(
        location.column, 5,
        "the rejection should point at the item marker, got {location}"
    );
}

#[rstest]
fn parse_rejects_sub_task_body_list_with_a_later_numbered_checkbox() {
    let roadmap = concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] 1.1.1.1. Sub-task.\n",
        "    - Ordinary bullet.\n",
        "      - [ ] 1.1.1.2. Nested numbered detail.\n",
    );

    let error =
        parse_roadmap_text(roadmap).expect_err("a nested numbered checkbox must be refused");

    let location = assert_located_invalid_roadmap_error(
        &error,
        "sub-tasks cannot contain nested roadmap lists",
    );
    assert_eq!(
        location.line, 7,
        "the rejection should point at the list that contains the nested item, got {location}"
    );
    assert_eq!(
        location.column, 5,
        "the rejection should point at the list marker, got {location}"
    );
}

#[rstest]
#[case::wrong_parent(
    concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] 1.1.2.1. Wrong parent.\n",
    ),
    "sub-task `1.1.2.1` does not belong to task `1.1.1`"
)]
#[case::out_of_order(
    concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] 1.1.1.1. First sub-task.\n",
        "  - [ ] 1.1.1.3. Third sub-task.\n",
    ),
    "sub-task `1.1.1.3` is not in document order"
)]
fn parse_sub_task_checklist_validation_diagnostics(#[case] roadmap: &str, #[case] expected: &str) {
    let error = parse_roadmap_text(roadmap).expect_err("malformed sub-task should fail");

    assert_invalid_roadmap_error(&error, expected);
}

#[rstest]
fn parse_roadmap_keeps_preamble_and_structure() {
    let roadmap = parse_roadmap_text(concat!(
        "# Example\n\n",
        "## Guiding principles\n\n",
        "- Be careful.\n\n",
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n",
    ))
    .expect("supported roadmap should parse");

    assert_eq!(roadmap.preamble.len(), 3);
    assert_eq!(roadmap.phases.len(), 1);
    let first_phase = roadmap
        .phases
        .first()
        .expect("roadmap should contain one phase");
    assert_eq!(first_phase.steps.len(), 1);
    let first_step = first_phase
        .steps
        .first()
        .expect("phase should contain one step");
    assert_eq!(first_step.tasks().len(), 1);
}

#[rstest]
fn parse_roadmap_rejects_task_from_another_step() {
    let error = parse_roadmap_text(concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.2.1. Wrong step.\n",
    ))
    .expect_err("task numbers must belong to their containing step");

    assert_invalid_roadmap_error(&error, "task `1.2.1` does not belong to step `1.1`");
}

#[rstest]
fn parse_step_fragment_rejects_task_from_another_step() {
    let error = parse_fragment_text(concat!("### 9.1. Step\n\n", "- [ ] 9.2.1. Wrong step.\n",))
        .expect_err("step fragments must reject tasks from another step");

    assert_invalid_roadmap_error(&error, "task `9.2.1` does not belong to step `9.1`");
}

#[rstest]
#[case::task_fragment_with_trailing_paragraph(
    concat!("- [ ] 9.1.1. First.\n\n", "Trailing paragraph.\n"),
    "task fragments must contain only a single task list"
)]
#[case::sub_task_fragment_with_trailing_paragraph(
    concat!("- [ ] 9.1.1.1. First.\n\n", "Trailing paragraph.\n"),
    "sub-task fragments must contain only a single sub-task list"
)]
fn parse_single_list_fragments_reject_extra_root_nodes(
    #[case] fragment: &str,
    #[case] expected: &str,
) {
    let error = parse_fragment_text(fragment).expect_err("extra root nodes should fail");

    assert_invalid_roadmap_error(&error, expected);
}

#[rstest]
fn parse_task_fragment_keeps_sibling_step_diagnostic() {
    let error = parse_fragment_text(concat!("- [ ] 9.1.1. First.\n", "- [ ] 9.2.1. Second.\n",))
        .expect_err("task fragments must contain tasks from one step");

    assert_invalid_roadmap_error(&error, "task fragments must contain tasks from one step");
}

#[rstest]
fn parse_sub_task_fragment_keeps_sibling_task_diagnostic() {
    let error = parse_fragment_text(concat!(
        "- [ ] 9.1.1.1. First.\n",
        "- [ ] 9.1.2.1. Second.\n",
    ))
    .expect_err("sub-task fragments must contain sub-tasks from one task");

    assert_invalid_roadmap_error(
        &error,
        "sub-task fragments must contain sub-tasks from one task",
    );
}

#[rstest]
#[case::non_step_heading(
    concat!("### 9.1. Step\n\n", "#### Non-step heading\n"),
    "step fragments must contain only step sections"
)]
#[case::task_after_trailing_content(
    concat!(
        "### 9.1. Step\n\n",
        "- [ ] 9.1.1. First.\n\n",
        "Trailing paragraph.\n\n",
        "- [ ] 9.1.2. Second.\n",
    ),
    "task list for step `9.1` cannot appear after trailing step content"
)]
#[case::sibling_step_from_another_phase(
    concat!("### 9.1. First step\n\n", "### 10.1. Second step\n"),
    "step fragments must contain steps from one phase"
)]
fn parse_step_fragment_keeps_lifecycle_diagnostics(#[case] fragment: &str, #[case] expected: &str) {
    let error = parse_fragment_text(fragment).expect_err("malformed step fragment should fail");

    assert_invalid_roadmap_error(&error, expected);
}

#[rstest]
#[case::escaped_prefix("- [ ] 1\\.1\\.1\\. Not a task\n")]
#[case::entity_prefix("- [ ] 1&#46;1&#46;1&#46; Not a task\n")]
fn encoded_checklist_prefixes_remain_ordinary_body(#[case] item: &str) {
    let roadmap = parse_roadmap_text(&format!("## 1. Phase one\n\n### 1.1. Step one\n\n{item}"))
        .expect("a literal prefix must remain ordinary body content");
    let step = roadmap
        .phases
        .first()
        .and_then(|phase| phase.steps.first())
        .expect("the roadmap should keep its step");

    assert!(
        step.tasks().is_empty(),
        "an escaped or entity-encoded prefix must not create a task"
    );
    assert!(
        !step.body.is_empty(),
        "the literal item must be preserved as step body content"
    );
}

#[rstest]
#[case::ordinary_then_structural(
    "- Ordinary bullet.\n- [ ] 1.1.1. Task.\n",
    "roadmap task lists cannot mix numbered checklist items with ordinary bullets"
)]
#[case::structural_then_ordinary(
    "- [ ] 1.1.1. Task.\n- Ordinary bullet.\n",
    "roadmap task lists cannot mix numbered checklist items with ordinary bullets"
)]
fn parse_rejects_mixed_step_level_lists(#[case] items: &str, #[case] expected: &str) {
    let roadmap = format!("## 1. Phase one\n\n### 1.1. Step one\n\n{items}");
    let error = parse_roadmap_text(&roadmap).expect_err("mixed step lists must fail closed");

    assert_invalid_roadmap_error(&error, expected);
}

#[rstest]
#[case::leading_zero("- [ ] 01.1.1. Leading zero\n")]
#[case::empty_component("- [ ] 1..1. Empty component\n")]
#[case::too_many_components("- [ ] 1.1.1.1.1. Too many\n")]
#[case::overflow("- [ ] 99999999999.1.1. Overflow\n")]
#[case::trailing_dot_at_end("- [ ] 1.1.1.\n")]
#[case::trailing_dot_before_tab("- [ ] 1.1.1.\tTitle\n")]
#[case::trailing_dot_before_newline("- [ ] 1.1.1.\n  Title\n")]
fn parse_rejects_malformed_numbered_checkbox_prefixes(#[case] item: &str) {
    let roadmap = format!("## 1. Phase one\n\n### 1.1. Step one\n\n{item}");
    let error = parse_roadmap_text(&roadmap).expect_err("a malformed prefix must fail closed");

    assert!(
        matches!(error, MapspliceError::InvalidRoadmap { .. }),
        "a malformed numbered checkbox must be an InvalidRoadmap error, got {error:?}"
    );
}

#[rstest]
fn parse_rejects_duplicate_task_identities() {
    let error = parse_roadmap_text(concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First.\n",
        "- [ ] 1.1.1. Duplicate.\n",
    ))
    .expect_err("two tasks may not claim one identity");

    assert_invalid_roadmap_error(&error, "duplicate task identity `1.1.1` in one source");
}

#[rstest]
fn parse_rejects_duplicate_fragment_anchors() {
    let error = parse_fragment_text(concat!(
        "- [ ] 9.9.9.1. First.\n",
        "- [ ] 9.9.9.1. Duplicate.\n",
    ))
    .expect_err("two fragment items may not claim one anchor");

    assert_invalid_roadmap_error(
        &error,
        "duplicate sub-task anchor `9.9.9.1` in one fragment",
    );
}

#[rstest]
fn a_non_checkbox_numbered_nested_bullet_is_ordinary_body() {
    let roadmap = parse_roadmap_text(concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - 1.1.1.1. Missing checklist marker.\n",
    ))
    .expect("a non-checkbox numbered bullet is ordinary body content");
    let task = roadmap
        .phases
        .first()
        .and_then(|phase| phase.steps.first())
        .and_then(|step| step.tasks().first())
        .expect("the parent task should parse");

    assert!(
        task.sub_tasks().is_empty(),
        "an unnumbered bullet must not become a structural sub-task"
    );
}

#[rstest]
#[case("4294967295")]
#[case("4294967295.4294967295.4294967295.4294967295")]
fn parse_anchor_accepts_the_u32_component_bound(#[case] raw: &str) {
    let anchor = parse_anchor(raw).expect("a component at the u32 bound must parse");
    assert_eq!(
        anchor.to_string(),
        raw,
        "the canonical rendering must recover every in-range component"
    );
}

#[rstest]
#[case("8")]
#[case("8.2")]
#[case("8.2.3")]
#[case("8.2.3.4")]
fn anchor_rendering_round_trips_through_the_parser(#[case] raw: &str) {
    let anchor = parse_anchor(raw).expect("the fixture anchor must parse");
    let rendered = anchor.to_string();

    assert_eq!(
        parse_anchor(&rendered).expect("the canonical rendering must parse"),
        anchor,
        "parsing the production rendering must recover the same anchor and level"
    );
}
