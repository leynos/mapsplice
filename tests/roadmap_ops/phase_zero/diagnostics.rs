//! Phase-zero parsing and diagnostic coverage.

use mapsplice::{
    PhaseNumber,
    parse_anchor,
    parse_fragment_text,
    parse_roadmap_text,
    run_from_args,
};
use rstest::rstest;

use super::super::{TestResult, Workspace, workspace};

#[rstest]
#[case::zero_not_first(
    concat!(
        "## 1. Product\n\n### 1.1. Core\n\n- [ ] 1.1.1. Build it.\n\n",
        "## 0. Late\n\n### 0.1. Late step\n\n- [ ] 0.1.1. Late task.\n",
    ),
    "phase 0 must be the first phase"
)]
#[case::duplicate_zero(
    concat!("## 0. First\n\n", "## 0. Second\n"),
    "phase 0 may appear only once"
)]
fn document_rejects_misplaced_phase_zero(#[case] source: &str, #[case] expected: &str) {
    let error = parse_roadmap_text(source).expect_err("misplaced phase zero must be rejected");
    assert!(
        error.to_string().contains(expected),
        "expected {expected:?} in {error}"
    );
}

#[rstest]
#[case::zero_not_first("## 1. Positive\n\n## 0. Late\n", "phase 0 must be the first phase")]
#[case::duplicate_zero(
    concat!("## 0. First\n\n", "## 0. Second\n"),
    "phase 0 may appear only once"
)]
fn phase_fragment_rejects_misplaced_phase_zero(#[case] source: &str, #[case] expected: &str) {
    let error = parse_fragment_text(source).expect_err("misplaced phase zero must be rejected");
    assert!(
        error.to_string().contains(expected),
        "expected {expected:?} in {error}"
    );
}

#[rstest]
#[case("1.0", "step number 0")]
#[case("0.0", "step number 0")]
#[case("1.1.0", "task number 0")]
#[case("1.1.1.0", "sub-task number 0")]
fn parse_anchor_zero_descendants_name_the_component(#[case] raw: &str, #[case] diagnostic: &str) {
    let error = parse_anchor(raw).expect_err("a zero descendant anchor must be rejected");
    assert!(
        error.to_string().contains(diagnostic),
        "expected {diagnostic:?} in {error}"
    );
}

#[rstest]
fn strict_export_names_a_zero_descendant_dependency(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(concat!(
        "## 1. Product\n\n### 1.1. Core\n\n",
        "- [ ] 1.1.1. Build it. Requires 1.0.1.\n",
    ))
    .expect("valid fixture");
    let error = run_from_args(["mapsplice", "export", ws.target.as_str()])
        .expect_err("a zero step dependency token must fail strict export");
    assert!(
        error.to_string().contains("step number 0"),
        "strict export should name the zero step component: {error}"
    );
}

#[rstest]
fn phase_number_zero_roundtrips_through_public_forms() {
    let phase = PhaseNumber::new(0).expect("phase zero must be constructible");
    assert_eq!(phase.to_string(), "0", "phase zero displays as one digit");
    let encoded = serde_json::to_string(&phase).expect("phase zero must serialize");
    assert_eq!(encoded, "0", "phase zero keeps its wire shape");
    let decoded: PhaseNumber = serde_json::from_str("0").expect("phase zero must deserialize");
    assert_eq!(decoded, phase, "phase zero must round-trip through JSON");
}

#[rstest]
#[case("### 1.0. Invalid", "step number 0")]
#[case("### 1.1. Step\n\n- [ ] 1.1.0. Invalid", "task number 0")]
#[case(
    "### 1.1. Step\n\n- [ ] 1.1.1. Task.\n  - [ ] 1.1.1.0. Invalid",
    "sub-task number 0"
)]
fn reports_zero_below_phase(#[case] suffix: &str, #[case] diagnostic: &str) {
    let source = format!("## 1. Product\n\n{suffix}\n");
    let error = parse_roadmap_text(&source).expect_err("zero below phase");
    assert!(error.to_string().contains(diagnostic), "{error}");
}
