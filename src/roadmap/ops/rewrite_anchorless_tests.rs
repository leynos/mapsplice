//! Group-level anchorless clause collection through the staged edit pipeline.
//!
//! These tests drive `apply_command_with_report` with parsed roadmap literals
//! and assert the exact anchorless clauses, covering the ownership of every
//! dependency region (`INV-owner-label`) and source coordinates computed from
//! the original text (`INV-location`). The task body field is drained into its
//! body children by the parser, so it is not separately reachable and is not
//! tested on its own.

use pretty_assertions::assert_eq;
use rstest::rstest;

use super::super::{
    RoadmapOperation,
    apply_command_with_report,
    edit_report::{AnchorlessClause, EditReport},
};
use crate::roadmap::{
    RoadmapAnchor,
    RoadmapDocument,
    SourceLocation,
    model::{ItemIdentity, SourceId},
    parse_anchor,
    parse_fragment,
    parse_roadmap,
    render_roadmap,
};

type Position = (usize, usize);

/// Parse an anchor literal from the fixture tables.
fn anchor(value: &str) -> RoadmapAnchor {
    parse_anchor(value).expect("fixture anchor should parse")
}

/// Roadmap text fixture.
#[derive(Clone, Copy)]
struct RoadmapFixture(&'static str);
/// Fragment text fixture.
#[derive(Clone, Copy)]
struct FragmentFixture(&'static str);
const APPENDED_PHASE: FragmentFixture = FragmentFixture(concat!(
    "## 1. Added phase\n\n",
    "### 1.1. Added step\n\n",
    "- [ ] 1.1.1. Added task.\n",
));
const INSERTED_PHASE: FragmentFixture = FragmentFixture(concat!(
    "## 1. Inserted phase\n\n",
    "### 1.1. Inserted step\n\n",
    "- [ ] 1.1.1. Inserted task.\n",
));
const FRAGMENT_TASK: FragmentFixture =
    FragmentFixture("- [ ] 1.1.9. Inserted fragment task. Requires none.\n");
const INSERTED_TASK: FragmentFixture = FragmentFixture("- [ ] 1.1.1. Inserted.\n");
const INSERTED_SECOND_TASK: FragmentFixture = FragmentFixture("- [ ] 1.1.2. Inserted.\n");
const FRAGMENT_BODY_TASK: FragmentFixture = FragmentFixture(concat!(
    "- [ ] 1.1.1. Fragment task.\n\n",
    "  - Requires none.\n"
));
const REGION_ROADMAP: RoadmapFixture = RoadmapFixture(concat!(
    "Preamble Requires none.\n\n",
    "## 1. Phase title Requires none.\n\n",
    "Phase body Requires none.\n\n",
    "### 1.1. Step title Requires none.\n\n",
    "Step body Requires none.\n\n",
    "- [ ] 1.1.1. Task summary Requires none.\n",
    "  Continuation Requires none.\n\n",
    "  - Body bullet Requires none.\n",
    "  - [ ] 1.1.1.1. Sub-task summary Requires none.\n\n",
    "    Sub-task body Requires none.\n\n",
    "  | Header |\n",
    "  | --- |\n",
    "  | Requires none. |\n\n",
    "Step trailing Requires none.\n\n",
    "### 1.2. Second step\n\n",
    "- [ ] 1.2.1. Second task.\n\n",
    "Phase trailing Requires none.\n",
));
const HARD_BREAK_ROADMAP: RoadmapFixture = RoadmapFixture(concat!(
    "# Test\n\n",
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. First.\n",
    "- [ ] 1.1.2. Consumer. Requires  \n",
    "  1.1.1.\n",
    "- [ ] 1.1.3. Plain consumer. Requires 1.1.1.\n",
));
const GROWN_ANCHOR_ROADMAP: RoadmapFixture = RoadmapFixture(concat!(
    "# Test\n\n",
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. First.\n",
    "- [ ] 1.1.2. Second. Requires 1.1.9; Requires none.\n",
    "- [ ] 1.1.3. Third.\n",
    "- [ ] 1.1.4. Fourth.\n",
    "- [ ] 1.1.5. Fifth.\n",
    "- [ ] 1.1.6. Sixth.\n",
    "- [ ] 1.1.7. Seventh.\n",
    "- [ ] 1.1.8. Eighth.\n",
    "- [ ] 1.1.9. Ninth.\n",
));
const CRLF_ROADMAP: RoadmapFixture = RoadmapFixture(concat!(
    "# Test\r\n\r\n",
    "## 1. Phase\r\n\r\n",
    "### 1.1. Step\r\n\r\n",
    "- [ ] 1.1.1. Task. Requires 1.1.1; Requires none.\r\n",
));
const PRE_REQUIRES_ROADMAP: RoadmapFixture = RoadmapFixture(concat!(
    "# Test\n\n",
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. Task. PreRequires x; Requires none.\n",
));
const FRAGMENT_TARGET_ROADMAP: RoadmapFixture = RoadmapFixture(concat!(
    "# Test\n\n",
    "## 1. Phase\n\n",
    "### 1.1. Step\n\n",
    "- [ ] 1.1.1. First.\n",
    "- [ ] 1.1.2. Second.\n",
));

/// Wrap one task summary in the minimal roadmap structure.
fn single_task_roadmap(task: &str) -> String {
    format!("# Test\n\n## 1. Phase\n\n### 1.1. Step\n\n- [ ] 1.1.1. {task}\n")
}
const fn preamble_clause((line, column): Position) -> AnchorlessClause {
    AnchorlessClause {
        identity: None,
        current: None,
        location: Some(SourceLocation { line, column }),
    }
}

/// Expected clause for an item in the given source document.
fn item_clause(
    source: SourceId,
    original: RoadmapAnchor,
    current: RoadmapAnchor,
    (line, column): Position,
) -> AnchorlessClause {
    AnchorlessClause {
        identity: Some(ItemIdentity {
            source,
            anchor: original,
        }),
        current: Some(current),
        location: Some(SourceLocation { line, column }),
    }
}

/// Expected clause for a target item whose number did not change.
fn target_clause(number: RoadmapAnchor, position: Position) -> AnchorlessClause {
    item_clause(SourceId::Target, number, number, position)
}

/// Compare anchorless clauses field by field and report the first mismatch.
fn assert_clauses_eq(actual: &[AnchorlessClause], expected: &[AnchorlessClause], context: &str) {
    let summarize = |clauses: &[AnchorlessClause]| {
        let fields = |clause: &AnchorlessClause| (clause.identity, clause.current, clause.location);
        clauses.iter().map(fields).collect::<Vec<_>>()
    };
    assert_eq!(
        summarize(actual),
        summarize(expected),
        "anchorless clauses should match for {context}"
    );
}

/// Parse the region fixture and move its final step's trailing block onto the
/// phase, because the parser assigns top-level blocks after a step's tasks to
/// that step's trailing even when no following step exists.
fn parse_region_roadmap(source: &str) -> RoadmapDocument {
    let mut roadmap = parse_roadmap(source).expect("fixture roadmap should parse");
    let phase = roadmap.phases.first_mut().expect("fixture has a phase");
    let last_step = phase.steps.last_mut().expect("fixture has a final step");
    let trailing = std::mem::take(&mut last_step.trailing);
    phase.trailing = trailing;
    roadmap
}

/// Apply an insert operation to a parsed roadmap and return the report and text.
fn apply_insert(
    roadmap: &mut RoadmapDocument,
    anchor: RoadmapAnchor,
    after: bool,
    fragment_source: FragmentFixture,
) -> (EditReport, String) {
    let fragment = parse_fragment(fragment_source.0).expect("fixture fragment should parse");
    let operation = RoadmapOperation::Insert { anchor, after };
    let report = apply_command_with_report(roadmap, operation, Some(fragment))
        .expect("fixture insert should succeed");
    let rendered = render_roadmap(roadmap).expect("edited roadmap should render");
    (report, rendered)
}

/// Parse a roadmap and apply an insert operation to it.
fn insert(
    source: RoadmapFixture,
    anchor: RoadmapAnchor,
    after: bool,
    fragment_source: FragmentFixture,
) -> (EditReport, String) {
    let mut roadmap = parse_roadmap(source.0).expect("fixture roadmap should parse");
    apply_insert(&mut roadmap, anchor, after, fragment_source)
}

/// Apply an append operation and return the edit report and rendered roadmap.
fn append(source: &str) -> (EditReport, String) {
    let mut roadmap = parse_roadmap(source).expect("fixture roadmap should parse");
    let fragment = parse_fragment(APPENDED_PHASE.0).expect("phase fragment should parse");
    let report = apply_command_with_report(&mut roadmap, RoadmapOperation::Append, Some(fragment))
        .expect("fixture append should succeed");
    let rendered = render_roadmap(&roadmap).expect("edited roadmap should render");
    (report, rendered)
}

/// Expected owner list for the region fixture in D7 document order.
fn region_owners() -> Vec<AnchorlessClause> {
    vec![
        preamble_clause((1, 10)),
        target_clause(anchor("1"), (3, 19)),
        target_clause(anchor("1"), (5, 12)),
        target_clause(anchor("1"), (29, 16)),
        target_clause(anchor("1.1"), (7, 21)),
        target_clause(anchor("1.1"), (9, 11)),
        target_clause(anchor("1.1"), (23, 15)),
        target_clause(anchor("1.1.1"), (11, 27)),
        target_clause(anchor("1.1.1"), (12, 16)),
        target_clause(anchor("1.1.1"), (14, 17)),
        target_clause(anchor("1.1.1"), (21, 5)),
        target_clause(anchor("1.1.1.1"), (15, 35)),
        target_clause(anchor("1.1.1.1"), (17, 19)),
        item_clause(
            SourceId::Fragment,
            anchor("1.1.9"),
            anchor("1.1.2"),
            (1, 38),
        ),
    ]
}

#[test]
fn region_owners_report_every_dependency_region_in_document_order() {
    let mut roadmap = parse_region_roadmap(REGION_ROADMAP.0);
    let (report, _) = apply_insert(&mut roadmap, anchor("1.1.1"), true, FRAGMENT_TASK);

    assert_clauses_eq(
        &report.anchorless,
        &region_owners(),
        "each dependency region should report its owner and source coordinates",
    );
}

#[test]
fn twin_document_rewrites_every_region_without_warnings() {
    let twin = REGION_ROADMAP
        .0
        .replace("Requires none.", "Requires 1.1.1.");
    let mut roadmap = parse_region_roadmap(&twin);
    let (report, rendered) = apply_insert(&mut roadmap, anchor("1"), false, INSERTED_PHASE);

    assert!(
        report.anchorless.is_empty(),
        "a valid dependency in every region should leave no anchorless clauses: {:?}",
        report.anchorless
    );
    assert_eq!(
        report.dependency_rewrites, 13,
        "every region should rewrite its dependency reference"
    );
    assert_eq!(
        rendered.matches("Requires 2.1.1.").count(),
        13,
        "every rewritten region should carry the new anchor: {rendered}"
    );
    assert!(
        !rendered.contains("Requires 1.1.1"),
        "no stale anchor should remain after the rewrite: {rendered}"
    );
}

#[test]
fn hard_break_keeps_keyword_and_anchor_in_one_group() {
    let (report, rendered) = insert(HARD_BREAK_ROADMAP, anchor("1.1.1"), false, INSERTED_TASK);

    assert!(
        report.anchorless.is_empty(),
        "hard-broken clauses should be recognized as anchored: {:?}",
        report.anchorless
    );
    assert_eq!(
        report.dependency_rewrites, 2,
        "both consumers should rewrite the renumbered task"
    );
    assert!(
        rendered.contains("Requires\\\n  1.1.2."),
        "the hard-broken clause should rewrite the anchor: {rendered:?}"
    );
    assert!(
        rendered.contains("Requires 1.1.2."),
        "the plain clause should rewrite the anchor: {rendered:?}"
    );
}

#[rstest]
#[case::strong_keyword_with_anchor_outside("Strong **Requires** 1.1.1 and outside.", &[(7, 23)])]
#[case::anchor_in_inline_code("Code Requires `1.1.1`.", &[(7, 19)])]
#[case::anchor_in_link("Link Requires [1.1.1](#x).", &[(7, 19)])]
#[case::two_keywords_split_by_hard_break(
    "First. Requires none.  \n  Requires 1.1.1.",
    &[(7, 21)]
)]
fn inline_groups_report_anchorless_keywords(#[case] task: &str, #[case] expected: &[Position]) {
    let source = single_task_roadmap(task);
    let (report, _) = append(&source);
    let clauses: Vec<_> = expected
        .iter()
        .map(|&position| target_clause(anchor("1.1.1"), position))
        .collect();

    assert_clauses_eq(
        &report.anchorless,
        &clauses,
        &format!("inline groups for {task:?}"),
    );
}

#[test]
fn anchorless_location_uses_original_text_when_earlier_anchor_grows() {
    let (report, rendered) = insert(
        GROWN_ANCHOR_ROADMAP,
        anchor("1.1.1"),
        true,
        INSERTED_SECOND_TASK,
    );

    assert_clauses_eq(
        &report.anchorless,
        &[item_clause(
            SourceId::Target,
            anchor("1.1.2"),
            anchor("1.1.3"),
            (8, 38),
        )],
        "the warning should keep the original column after an earlier anchor grows",
    );
    assert_eq!(
        report.dependency_rewrites, 1,
        "the earlier anchor should be rewritten to its new number"
    );
    assert!(
        rendered.contains("Requires 1.1.10; Requires none."),
        "the anchor should grow while the anchorless clause stays unchanged: {rendered}"
    );
}

#[test]
fn anchorless_location_handles_crlf_line_endings() {
    let (report, _) = append(CRLF_ROADMAP.0);

    assert_clauses_eq(
        &report.anchorless,
        &[target_clause(anchor("1.1.1"), (7, 36))],
        "the warning should report the keyword coordinates in a CRLF document",
    );
}

#[test]
fn anchorless_location_skips_pre_requires_substrings() {
    let (report, _) = append(PRE_REQUIRES_ROADMAP.0);

    assert_clauses_eq(
        &report.anchorless,
        &[target_clause(anchor("1.1.1"), (7, 35))],
        "the warning should point at the boundary-delimited keyword, not PreRequires",
    );
}

#[test]
fn fragment_task_clause_reports_fragment_identity_and_coordinates() {
    let (report, rendered) = insert(
        FRAGMENT_TARGET_ROADMAP,
        anchor("1.1.1"),
        true,
        FRAGMENT_BODY_TASK,
    );
    let expected = item_clause(SourceId::Fragment, anchor("1.1.1"), anchor("1.1.2"), (3, 5));

    assert_clauses_eq(
        &report.anchorless,
        &[expected],
        "a fragment clause should keep its fragment spelling and source coordinates",
    );
    assert!(
        rendered.contains("Fragment task."),
        "the inserted fragment task should be rendered: {rendered}"
    );
}
