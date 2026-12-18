//! Unit tests for completing unnumbered checkbox details.

use rstest::rstest;

use super::{
    CompletionSelector,
    complete_item,
    test_support::{complete_detail_ok, completion_source},
};
use crate::roadmap::{
    RoadmapItemLevel,
    error::RoadmapError,
    parse_anchor,
    parse_roadmap,
    source_location::SourceLocation,
};

/// A roadmap whose task carries details on both sides of a numbered addendum.
const DETAILS_ROADMAP: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Parent task.\n",
    "  - [ ] First obligation.\n",
    "  - [ ] 1.1.1.1. Numbered addendum.\n",
    "    - [ ] Addendum obligation one.\n",
    "    - [ ] Addendum obligation two.\n",
    "  - [ ] Second obligation.\n",
    "- [ ] 1.1.2. Other task.\n",
);

#[test]
fn the_first_unnumbered_detail_of_a_task_is_ticked_alone() {
    let completed = complete_detail_ok(DETAILS_ROADMAP, "1.1.1", 1, None)
        .expect("fixture detail completion should succeed");

    assert!(
        completed.contains("  - [x] First obligation.\n"),
        "the first direct detail should be checked: {completed}"
    );
    for untouched in [
        "  - [ ] 1.1.1.1. Numbered addendum.\n",
        "    - [ ] Addendum obligation one.\n",
        "    - [ ] Addendum obligation two.\n",
        "  - [ ] Second obligation.\n",
        "- [ ] 1.1.2. Other task.\n",
    ] {
        assert!(
            completed.contains(untouched),
            "completion must leave {untouched:?} untouched: {completed}"
        );
    }
}

#[test]
fn a_later_detail_uses_the_export_source_order_across_body_runs() {
    let completed = complete_detail_ok(DETAILS_ROADMAP, "1.1.1", 2, None)
        .expect("fixture detail completion should succeed");

    assert!(
        completed.contains("  - [x] Second obligation.\n"),
        "the second direct detail should be checked: {completed}"
    );
    assert!(
        completed.contains("  - [ ] First obligation.\n"),
        "the first direct detail must stay open: {completed}"
    );
}

#[test]
fn an_addendum_sub_task_owns_its_own_unnumbered_details() {
    let completed = complete_detail_ok(DETAILS_ROADMAP, "1.1.1.1", 2, None)
        .expect("fixture detail completion should succeed");

    assert!(
        completed.contains("    - [x] Addendum obligation two.\n"),
        "the addendum's second detail should be checked: {completed}"
    );
    assert!(
        completed.contains("    - [ ] Addendum obligation one.\n"),
        "the addendum's first detail must stay open: {completed}"
    );
    assert!(
        completed.contains("  - [ ] First obligation.\n"),
        "the parent task's details must stay open: {completed}"
    );
}

#[test]
fn a_detail_suffix_precedes_the_terminal_punctuation() {
    let source = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] Finish the scope.\n",
    );
    let expected = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [x] Finish the scope — done.\n",
    );

    assert_eq!(
        complete_detail_ok(source, "1.1.1", 1, Some("— done"))
            .expect("fixture detail completion should succeed"),
        expected,
        "the done marker should precede the detail's full stop"
    );
}

#[test]
fn a_one_word_detail_is_not_mistaken_for_a_numbered_title() {
    let source = completion_source("- [ ] 1.1.1. Parent task.\n  - [ ] Detail.");
    let expected = completion_source("- [ ] 1.1.1. Parent task.\n  - [x] Detail — done.");

    assert_eq!(
        complete_detail_ok(&source, "1.1.1", 1, Some("— done"))
            .expect("fixture detail completion should succeed"),
        expected,
        "a single-word detail must not treat its separator as a numbered prefix"
    );
}

#[test]
fn a_wrapped_detail_suffix_uses_the_detail_content_column() {
    let source = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] A wrapped detail title that continues\n",
        "        keeps the obligation reference visible in the rendered roadmap output.\n",
    );
    let expected = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [x] A wrapped detail title that continues\n",
        "        keeps the obligation reference visible in the rendered roadmap output —\n",
        "        done.\n",
    );

    assert_eq!(
        complete_detail_ok(source, "1.1.1", 1, Some("— done"))
            .expect("fixture detail completion should succeed"),
        expected,
        "the wrapped suffix should align under the detail's content column"
    );
}

#[test]
fn nested_bullets_and_paragraphs_beneath_a_detail_survive() {
    let source = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] Deliver the first obligation.\n",
        "    - A nested ordinary bullet.\n",
        "    - Another nested bullet.\n",
        "\n",
        "    A nested paragraph that belongs to the detail.\n",
        "  - [ ] Leave the second obligation open.\n",
    );
    let expected = source.replacen(
        "  - [ ] Deliver the first obligation.",
        "  - [x] Deliver the first obligation.",
        1,
    );

    assert_eq!(
        complete_detail_ok(source, "1.1.1", 1, None)
            .expect("fixture detail completion should succeed"),
        expected,
        "only the detail's marker should change"
    );
}

#[test]
fn completing_the_same_detail_twice_is_a_byte_identical_no_op() {
    let source = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] Finish the scope.\n",
    );

    let first = complete_detail_ok(source, "1.1.1", 1, Some("— done"))
        .expect("fixture detail completion should succeed");
    let second = complete_detail_ok(&first, "1.1.1", 1, Some("— done"))
        .expect("second detail completion should succeed");

    assert_eq!(second, first, "the second run should be byte-identical");
}

#[test]
fn an_already_checked_detail_ignores_a_new_suffix() {
    let source = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [x] Finish the scope.\n",
    );

    assert_eq!(
        complete_detail_ok(source, "1.1.1", 1, Some("— done"))
            .expect("fixture detail completion should succeed"),
        source,
        "a checked detail must not gain a suffix on a later run"
    );
}

#[rstest]
#[case::zero(0, 2)]
#[case::past_the_last(3, 2)]
fn an_unaddressable_detail_reports_the_count_and_location(
    #[case] requested: usize,
    #[case] available: usize,
) {
    let roadmap = parse_roadmap(DETAILS_ROADMAP).expect("fixture roadmap should parse");
    let anchor = parse_anchor("1.1.1").expect("fixture anchor should parse");

    let selector = CompletionSelector {
        anchor,
        detail: Some(requested),
    };
    let error = complete_item(&roadmap, DETAILS_ROADMAP, selector, None)
        .expect_err("an absent detail ordinal should be rejected");

    match &error {
        RoadmapError::DetailOutOfRange {
            anchor: reported_anchor,
            requested: reported_requested,
            available: reported_available,
            location,
        } => {
            assert_eq!(*reported_anchor, anchor, "unexpected rejected anchor");
            assert_eq!(*reported_requested, requested, "unexpected ordinal");
            assert_eq!(*reported_available, available, "unexpected detail count");
            assert_eq!(
                *location,
                Some(SourceLocation {
                    line: 7,
                    column: 14,
                }),
                "the diagnostic should locate the owning task"
            );
        }
        other => panic!("expected a detail out-of-range error, got {other:?}"),
    }
    assert_eq!(
        error.class(),
        "detail_out_of_range",
        "the detail error should have a stable class"
    );
    assert!(
        error
            .to_string()
            .contains("unnumbered checkbox detail count 2"),
        "the diagnostic should state how many details exist: {error}"
    );
}

/// Assert that selecting `detail` in `source` under `1.1.1` reports
/// `expected_available` and no other outcome.
fn assert_unaddressable_detail(
    source: &str,
    detail: usize,
    expected_available: usize,
    reason: &str,
) {
    let roadmap = parse_roadmap(source).expect("fixture roadmap should parse");
    let anchor = parse_anchor("1.1.1").expect("fixture anchor should parse");
    let selector = CompletionSelector {
        anchor,
        detail: Some(detail),
    };
    let error = complete_item(&roadmap, source, selector, None).expect_err(reason);

    match error {
        RoadmapError::DetailOutOfRange { available, .. } => assert_eq!(
            available, expected_available,
            "the reported unnumbered detail count should match the fixture"
        ),
        other => panic!("expected a detail out-of-range error, got {other:?}"),
    }
}

#[test]
fn a_task_with_only_numbered_details_reports_none_are_unnumbered() {
    let source = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] 1.1.1.1. Only addendum.\n",
        "  - [ ] 1.1.1.2. Another addendum.\n",
    );
    assert_unaddressable_detail(
        source,
        1,
        0,
        "numbered addenda must not count as unnumbered details",
    );
}

#[test]
fn a_nested_checkbox_belongs_to_its_detail_not_the_task() {
    let source = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] First obligation.\n",
        "    - [ ] Nested obligation of the first detail.\n",
    );
    assert_unaddressable_detail(source, 2, 1, "only the direct detail should be counted");
}

#[test]
fn an_ordered_checkbox_is_not_an_addressable_detail() {
    // The ordered list is accepted as opaque task body, but the export adapter
    // rejects ordered lists, so selection must skip it: only the unordered
    // detail counts, and an ordinal reaching into the ordered list fails.
    let source = concat!(
        "## 1. Phase one\n\n### 1.1. Step one\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - [ ] First obligation.\n",
        "  1. [ ] Ordered obligation.\n",
    );
    assert_unaddressable_detail(
        source,
        2,
        1,
        "an ordered checkbox must not count as an unnumbered detail",
    );
}

#[rstest]
#[case::phase("1", RoadmapItemLevel::Phase)]
#[case::step("1.1", RoadmapItemLevel::Step)]
fn phase_and_step_anchors_reject_a_detail_selector(
    #[case] anchor: &str,
    #[case] expected_level: RoadmapItemLevel,
) {
    let roadmap = parse_roadmap(DETAILS_ROADMAP).expect("fixture roadmap should parse");
    let parsed_anchor = parse_anchor(anchor).expect("fixture anchor should parse");

    let selector = CompletionSelector {
        anchor: parsed_anchor,
        detail: Some(1),
    };
    let error = complete_item(&roadmap, DETAILS_ROADMAP, selector, None)
        .expect_err("phase and step anchors should be rejected before selection");

    assert!(
        matches!(
            &error,
            RoadmapError::UnsupportedAnchorLevel {
                level,
                location: Some(_),
                ..
            } if *level == expected_level
        ),
        "expected a located unsupported-anchor-level error, got {error:?}"
    );
}
