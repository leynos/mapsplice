//! `rstest` coverage for roadmap anchor, fragment, and document parsing.

use mapsplice::{
    RoadmapError,
    RoadmapItemLevel,
    fragment_level,
    parse_anchor,
    parse_fragment_text,
    parse_roadmap_text,
    render_roadmap,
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

/// One canonical anchor spelling and its expected rendering.
#[derive(Clone, Copy)]
struct AnchorCase {
    /// Raw anchor text passed to [`parse_anchor`].
    raw: &'static str,
    /// Canonical rendering the parsed anchor must produce.
    rendered: &'static str,
}

/// One supported fragment shape and the structural level it names.
#[derive(Clone, Copy)]
struct FragmentLevelCase {
    /// Fragment Markdown passed to [`parse_fragment_text`].
    fragment: &'static str,
    /// Structural level the parsed fragment must report.
    level: RoadmapItemLevel,
}

/// Parser entry point used by a malformed-input case.
#[derive(Clone, Copy)]
enum ParseTarget {
    /// Parse the input as a roadmap document.
    Roadmap,
    /// Parse the input as a roadmap fragment.
    Fragment,
}

/// One malformed parser input and the diagnostic it must produce.
#[derive(Clone, Copy)]
struct DiagnosticCase {
    /// Parser entry point to call.
    target: ParseTarget,
    /// Malformed Markdown input.
    input: &'static str,
    /// Expected invalid-roadmap diagnostic text.
    expected: &'static str,
}

/// One malformed roadmap input whose error also carries source coordinates.
#[derive(Clone, Copy)]
struct LocatedDiagnosticCase {
    /// Malformed roadmap input.
    input: &'static str,
    /// Expected invalid-roadmap diagnostic text.
    expected: &'static str,
    /// Expected one-based line number.
    line: usize,
    /// Expected one-based byte column.
    column: usize,
}

const fn invalid_roadmap_message(error: &RoadmapError) -> Option<&str> {
    match error {
        RoadmapError::InvalidRoadmap { message, .. } => Some(message.as_str()),
        _ => None,
    }
}

fn assert_invalid_roadmap_error(error: &RoadmapError, expected: &str) {
    assert_eq!(
        invalid_roadmap_message(error),
        Some(expected),
        "expected InvalidRoadmap error, got {error:?}",
    );
}

/// Assert the message and that the rejection names the offending source line.
fn assert_located_invalid_roadmap_error(
    error: &RoadmapError,
    expected: &str,
) -> mapsplice::SourceLocation {
    assert_invalid_roadmap_error(error, expected);
    match error {
        RoadmapError::InvalidRoadmap {
            location: Some(location),
            ..
        } => *location,
        other => panic!("expected a located InvalidRoadmap error, got {other:?}"),
    }
}

#[rstest]
#[case(AnchorCase { raw: "8", rendered: "8" })]
#[case(AnchorCase { raw: "8.2", rendered: "8.2" })]
#[case(AnchorCase { raw: "8.2.3", rendered: "8.2.3" })]
#[case(AnchorCase { raw: "8.2.3.4", rendered: "8.2.3.4" })]
#[case(AnchorCase { raw: "0", rendered: "0" })]
#[case(AnchorCase { raw: "0.1", rendered: "0.1" })]
#[case(AnchorCase { raw: "0.1.2.3", rendered: "0.1.2.3" })]
fn parse_anchor_accepts_supported_forms(#[case] case: AnchorCase) {
    let anchor = parse_anchor(case.raw).expect("supported anchors should parse");
    assert_eq!(
        anchor.to_string(),
        case.rendered,
        "anchor {:?} must render canonically",
        case.raw
    );
}

/// A leading zero never starts a canonical anchor component.
///
/// This is the runtime witness for the anchor grammar's "no leading zero"
/// rule. It is a plain test rather than a parameterized case so the mutation
/// control can select it with `--exact`.
#[test]
fn parse_anchor_rejects_a_leading_zero_component() {
    for raw in ["01", "8.02", "8.2.03", "00", "00.1"] {
        let error = parse_anchor(raw).expect_err("a leading zero must be rejected");
        assert!(
            matches!(error, RoadmapError::InvalidAnchor { .. }),
            "{raw:?} must be rejected as a non-canonical anchor, got {error:?}"
        );
    }
}

#[rstest]
#[case("8.")]
#[case("8.2.")]
#[case("1.0")]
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
    assert!(
        matches!(error, RoadmapError::InvalidAnchor { .. }),
        "{raw:?} must be rejected as an invalid anchor, got {error:?}"
    );
}

#[rstest]
#[case(FragmentLevelCase {
    fragment: "## 9. Phase\n\n### 9.1. Step\n\n- [ ] 9.1.1. Task.\n",
    level: RoadmapItemLevel::Phase,
})]
#[case(FragmentLevelCase {
    fragment: "### 9.2. Step\n\n- [ ] 9.2.1. Task.\n",
    level: RoadmapItemLevel::Step,
})]
#[case(FragmentLevelCase {
    fragment: "- [ ] 9.9.9. Task.\n",
    level: RoadmapItemLevel::Task,
})]
#[case(FragmentLevelCase {
    fragment: "- [ ] 9.9.9.9. Sub-task.\n",
    level: RoadmapItemLevel::SubTask,
})]
fn parse_fragment_detects_supported_level(#[case] case: FragmentLevelCase) {
    let parsed = parse_fragment_text(case.fragment).expect("supported fragment should parse");
    assert_eq!(
        fragment_level(&parsed),
        case.level,
        "fragment {:?} reported the wrong structural level",
        case.fragment
    );
}

#[rstest]
#[case::ordered_task_list(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: "1. [ ] 9.9.1. Ordered task.\n",
    expected: "roadmap task lists must be unordered checklist items",
})]
#[case::non_checklist_task_item(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: "- 9.9.1. Missing checklist marker.\n",
    expected: concat!(
        "fragment must start with a phase heading, step heading, numbered task list, or numbered ",
        "sub-task list"
    ),
})]
#[case::task_paragraph_without_plain_text(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("- [ ] 9.9.1. First task.\n", "- [ ] **9.9.2. Bold task.**\n"),
    expected: "fragment lists cannot mix numbered checklist items with ordinary bullets",
})]
#[case::sub_task_prefix_in_task_context(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("- [ ] 9.9.1. First task.\n", "- [ ] 9.9.2.1. Wrong level.\n"),
    expected: "a fragment list must contain items from one structural level",
})]
#[case::sub_task_paragraph_without_plain_text(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!(
        "- [ ] 9.9.1.1. First sub-task.\n",
        "- [ ] **9.9.1.2. Bold sub-task.**\n",
    ),
    expected: "fragment lists cannot mix numbered checklist items with ordinary bullets",
})]
#[case::task_prefix_in_sub_task_context(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("- [ ] 9.9.1.1. First sub-task.\n", "- [ ] 9.9.2. Wrong level.\n"),
    expected: "a fragment list must contain items from one structural level",
})]
#[case::ordered_nested_sub_task_list(DiagnosticCase {
    target: ParseTarget::Roadmap,
    input: concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  1. [ ] 1.1.1.1. Ordered sub-task.\n",
    ),
    expected: "roadmap sub-task lists must be unordered checklist items",
})]
#[case::ordinary_body_before_task_level_item(DiagnosticCase {
    target: ParseTarget::Roadmap,
    input: NESTED_TASK_AFTER_BODY_ITEM,
    expected: "nested roadmap task lists must use sub-task numbers",
})]
#[case::addendum_before_task_level_item(DiagnosticCase {
    target: ParseTarget::Roadmap,
    input: NESTED_TASK_AFTER_ADDENDUM,
    expected: "nested roadmap task lists must use sub-task numbers",
})]
#[case::sub_task_wrong_parent(DiagnosticCase {
    target: ParseTarget::Roadmap,
    input: concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] 1.1.2.1. Wrong parent.\n",
    ),
    expected: "sub-task `1.1.2.1` does not belong to task `1.1.1`",
})]
#[case::sub_task_out_of_order(DiagnosticCase {
    target: ParseTarget::Roadmap,
    input: concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] 1.1.1.1. First sub-task.\n",
        "  - [ ] 1.1.1.3. Third sub-task.\n",
    ),
    expected: "sub-task `1.1.1.3` is not in document order",
})]
#[case::task_fragment_with_trailing_paragraph(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("- [ ] 9.1.1. First.\n\n", "Trailing paragraph.\n"),
    expected: "task fragments must contain only a single task list",
})]
#[case::sub_task_fragment_with_trailing_paragraph(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("- [ ] 9.1.1.1. First.\n\n", "Trailing paragraph.\n"),
    expected: "sub-task fragments must contain only a single sub-task list",
})]
#[case::task_fragment_keeps_sibling_step(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("- [ ] 9.1.1. First.\n", "- [ ] 9.2.1. Second.\n"),
    expected: "task fragments must contain tasks from one step",
})]
#[case::sub_task_fragment_keeps_sibling_task(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("- [ ] 9.1.1.1. First.\n", "- [ ] 9.1.2.1. Second.\n"),
    expected: "sub-task fragments must contain sub-tasks from one task",
})]
#[case::step_fragment_non_step_heading(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("### 9.1. Step\n\n", "#### Non-step heading\n"),
    expected: "step fragments must contain only step sections",
})]
#[case::step_fragment_task_after_trailing_content(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!(
        "### 9.1. Step\n\n",
        "- [ ] 9.1.1. First.\n\n",
        "Trailing paragraph.\n\n",
        "- [ ] 9.1.2. Second.\n",
    ),
    expected: "task list for step `9.1` cannot appear after trailing step content",
})]
#[case::step_fragment_sibling_phase(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("### 9.1. First step\n\n", "### 10.1. Second step\n"),
    expected: "step fragments must contain steps from one phase",
})]
#[case::roadmap_task_from_another_step(DiagnosticCase {
    target: ParseTarget::Roadmap,
    input: concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.2.1. Wrong step.\n",
    ),
    expected: "task `1.2.1` does not belong to step `1.1`",
})]
#[case::step_fragment_task_from_another_step(DiagnosticCase {
    target: ParseTarget::Fragment,
    input: concat!("### 9.1. Step\n\n", "- [ ] 9.2.1. Wrong step.\n"),
    expected: "task `9.2.1` does not belong to step `9.1`",
})]
fn parse_rejects_malformed_inputs(#[case] case: DiagnosticCase) {
    let error = match case.target {
        ParseTarget::Roadmap => {
            parse_roadmap_text(case.input).expect_err("malformed roadmap must be rejected")
        }
        ParseTarget::Fragment => {
            parse_fragment_text(case.input).expect_err("malformed fragment must be rejected")
        }
    };

    assert_invalid_roadmap_error(&error, case.expected);
}

#[rstest]
#[case::numbered_details_beneath_other_details(LocatedDiagnosticCase {
    input: concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] Unnumbered detail.\n",
        "    - [ ] 1.1.1.1. Nested numbered detail.\n",
    ),
    expected: "numbered checkbox details are not valid beneath a checkbox detail",
    line: 7,
    column: 5,
})]
#[case::sub_task_body_list_with_later_numbered_checkbox(LocatedDiagnosticCase {
    input: concat!(
        "## 1. Phase one\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] 1.1.1.1. Sub-task.\n",
        "    - Ordinary bullet.\n",
        "      - [ ] 1.1.1.2. Nested numbered detail.\n",
    ),
    expected: "sub-tasks cannot contain nested roadmap lists",
    line: 7,
    column: 5,
})]
fn parse_rejects_nested_details_with_location(#[case] case: LocatedDiagnosticCase) {
    let error = parse_roadmap_text(case.input)
        .expect_err("the export adapter cannot represent this nesting");
    let location = assert_located_invalid_roadmap_error(&error, case.expected);
    assert_eq!(
        location.line, case.line,
        "the rejection should point at the expected line, got {location}"
    );
    assert_eq!(
        location.column, case.column,
        "the rejection should point at the expected column, got {location}"
    );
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
    let rendered = render_roadmap(&roadmap).expect("the roadmap should render");
    assert!(
        rendered.contains(item.trim_end()),
        "the literal item's bytes must survive rendering:\n{rendered}"
    );
}
