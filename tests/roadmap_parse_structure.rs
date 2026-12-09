//! `rstest` coverage for structural rejection and anchor bounds.

use mapsplice::{
    MapspliceError,
    parse_anchor,
    parse_fragment_text,
    parse_roadmap_text,
    render_roadmap,
};
use rstest::rstest;

fn invalid_roadmap_message(error: &MapspliceError) -> Option<&str> {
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
#[case::no_separator_at_end("- [ ] 1.1.1\n")]
#[case::no_separator_before_tab("- [ ] 1.1.1\tTitle\n")]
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
        "a numbered bullet without a checkbox must not become a structural sub-task"
    );
    let body_length = task
        .body_children()
        .fold(0usize, |total, body| total + body.len());
    assert!(
        body_length > 0,
        "the numbered bullet must be preserved as body content"
    );
    let rendered = render_roadmap(&roadmap).expect("the roadmap should render");
    assert!(
        rendered.contains("1.1.1.1. Missing checklist marker."),
        "the literal bullet's text must survive rendering:\n{rendered}"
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
