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

/// A rejected Markdown source paired with an expected diagnostic fragment.
struct DiagnosticCase {
    /// Markdown supplied to the parser.
    source: &'static str,
    /// Fragment expected inside the rendered error.
    expected: &'static str,
}

/// An anchor string paired with the zero-component diagnostic it must name.
struct AnchorCase {
    /// Anchor text passed to `parse_anchor`.
    raw: &'static str,
    /// Fragment expected inside the rendered error.
    diagnostic: &'static str,
}

/// A single parsing path and its expected diagnostic.
enum ParseFailureCase {
    /// A roadmap document that must be rejected.
    Document(DiagnosticCase),
    /// A fragment that must be rejected.
    Fragment(DiagnosticCase),
}

#[rstest]
#[case::zero_not_first(ParseFailureCase::Document(DiagnosticCase {
    source: concat!(
        "## 1. Product\n\n### 1.1. Core\n\n- [ ] 1.1.1. Build it.\n\n",
        "## 0. Late\n\n### 0.1. Late step\n\n- [ ] 0.1.1. Late task.\n",
    ),
    expected: "phase 0 must be the first phase",
}))]
#[case::duplicate_zero(ParseFailureCase::Document(DiagnosticCase {
    source: concat!("## 0. First\n\n", "## 0. Second\n"),
    expected: "phase 0 may appear only once",
}))]
#[case::fragment_zero_not_first(ParseFailureCase::Fragment(DiagnosticCase {
    source: "## 1. Positive\n\n## 0. Late\n",
    expected: "phase 0 must be the first phase",
}))]
#[case::fragment_duplicate_zero(ParseFailureCase::Fragment(DiagnosticCase {
    source: concat!("## 0. First\n\n", "## 0. Second\n"),
    expected: "phase 0 may appear only once",
}))]
fn misplaced_phase_zero_is_rejected(#[case] case: ParseFailureCase) {
    let (result, expectation) = match case {
        ParseFailureCase::Document(DiagnosticCase { source, expected }) => {
            (parse_roadmap_text(source).map(|_| ()), expected)
        }
        ParseFailureCase::Fragment(DiagnosticCase { source, expected }) => {
            (parse_fragment_text(source).map(|_| ()), expected)
        }
    };
    let error = result.expect_err("misplaced phase zero must be rejected");
    assert!(
        error.to_string().contains(expectation),
        "expected {expectation:?} in {error}"
    );
}

#[rstest]
#[case::step(AnchorCase { raw: "1.0", diagnostic: "step number 0" })]
#[case::origin_step(AnchorCase { raw: "0.0", diagnostic: "step number 0" })]
#[case::task(AnchorCase { raw: "1.1.0", diagnostic: "task number 0" })]
#[case::sub_task(AnchorCase { raw: "1.1.1.0", diagnostic: "sub-task number 0" })]
fn parse_anchor_zero_descendants_name_the_component(#[case] case: AnchorCase) {
    let error = parse_anchor(case.raw).expect_err("a zero descendant anchor must be rejected");
    assert!(
        error.to_string().contains(case.diagnostic),
        "expected {:?} in {error}",
        case.diagnostic
    );
}

#[rstest]
#[serial_test::serial(observability_metrics)]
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
#[case::step(DiagnosticCase {
    source: "### 1.0. Invalid",
    expected: "step number 0",
})]
#[case::task(DiagnosticCase {
    source: "### 1.1. Step\n\n- [ ] 1.1.0. Invalid",
    expected: "task number 0",
})]
#[case::sub_task(DiagnosticCase {
    source: "### 1.1. Step\n\n- [ ] 1.1.1. Task.\n  - [ ] 1.1.1.0. Invalid",
    expected: "sub-task number 0",
})]
fn reports_zero_below_phase(#[case] case: DiagnosticCase) {
    let source = format!("## 1. Product\n\n{}\n", case.source);
    let error = parse_roadmap_text(&source).expect_err("zero below phase");
    assert!(
        error.to_string().contains(case.expected),
        "expected {:?} in {error}",
        case.expected
    );
}

/// A step fragment paired with the location prefix its diagnostic must carry.
struct LocatedCase {
    /// Step fragment Markdown.
    source: &'static str,
    /// Expected `line N, column M` prefix.
    location: &'static str,
}

#[rstest]
#[case::fragment_start(LocatedCase {
    source: "### 1.0. Invalid\n",
    location: "line 1, column 1",
})]
#[case::fragment_later(LocatedCase {
    source: "### 9.1. Step\n\n### 1.0. Invalid\n",
    location: "line 3, column 1",
})]
fn step_fragments_report_located_zero_step(#[case] case: LocatedCase) {
    let error = parse_fragment_text(case.source).expect_err("zero step heading must be rejected");
    let diagnostic = error.to_string();
    assert!(
        diagnostic.starts_with(case.location),
        "expected {:?} at the start of {diagnostic:?}",
        case.location
    );
    assert!(
        diagnostic.contains("step number 0"),
        "expected the zero step component in {diagnostic:?}"
    );
}

#[rstest]
#[case::deeper_heading(DiagnosticCase {
    source: "## 1. Product\n\n#### 1.0. Version\n",
    expected: "unsupported non-roadmap heading `1.0. Version` inside the roadmap body",
})]
#[case::entity_encoded(DiagnosticCase {
    source: "## 1. Product\n\n### 1&#46;0&#46; Encoded\n",
    expected: "unsupported non-roadmap heading `1.0. Encoded` inside the roadmap body",
})]
#[case::escaped(DiagnosticCase {
    source: "## 1. Product\n\n### 1\\.0\\. Escaped\n",
    expected: "unsupported non-roadmap heading `1.0. Escaped` inside the roadmap body",
})]
fn non_step_zero_like_headings_keep_generic_diagnostic(#[case] case: DiagnosticCase) {
    let error = parse_roadmap_text(case.source)
        .expect_err("unsupported heading inside the roadmap body must be rejected");
    assert!(
        error.to_string().contains(case.expected),
        "expected {:?} in {error}",
        case.expected
    );
}

#[rstest]
fn zero_component_anchor_diagnostics_snapshot() {
    let rendered = ["1.0", "0.0", "1.1.0", "1.1.1.0"]
        .iter()
        .map(|raw| {
            parse_anchor(raw)
                .expect_err("a zero descendant anchor must be rejected")
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");

    insta::assert_snapshot!(rendered, @r"
invalid roadmap anchor `1.0: step number 0 is invalid`
invalid roadmap anchor `0.0: step number 0 is invalid`
invalid roadmap anchor `1.1.0: task number 0 is invalid`
invalid roadmap anchor `1.1.1.0: sub-task number 0 is invalid`
");
}

#[rstest]
fn phase_zero_placement_diagnostics_snapshot() {
    let misplaced = "## 1. Product\n\n## 0. Late\n";
    let duplicate = "## 0. First\n\n## 0. Second\n";
    let rendered = [
        parse_roadmap_text(misplaced)
            .expect_err("misplaced document phase zero must be rejected")
            .to_string(),
        parse_roadmap_text(duplicate)
            .expect_err("duplicate document phase zero must be rejected")
            .to_string(),
        parse_fragment_text(misplaced)
            .expect_err("misplaced fragment phase zero must be rejected")
            .to_string(),
        parse_fragment_text(duplicate)
            .expect_err("duplicate fragment phase zero must be rejected")
            .to_string(),
    ]
    .join("\n");

    insta::assert_snapshot!(rendered, @r"
phase 0 must be the first phase
phase 0 may appear only once
phase 0 must be the first phase
phase 0 may appear only once
");
}

#[rstest]
fn located_zero_step_fragment_diagnostics_snapshot() {
    let rendered = ["### 1.0. Invalid\n", "### 9.1. Step\n\n### 1.0. Invalid\n"]
        .iter()
        .map(|source| {
            parse_fragment_text(source)
                .expect_err("a zero step heading must be rejected")
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");

    insta::assert_snapshot!(rendered, @r"
line 1, column 1: step number 0 is invalid in `1.0. Invalid`
line 3, column 1: step number 0 is invalid in `1.0. Invalid`
");
}

#[rstest]
fn malformed_zero_component_prefix_diagnostics_snapshot() {
    let sources = [
        concat!(
            "## 1. Product\n\n### 1.1. Step\n\n",
            "- [ ] 1.1.0. Invalid\n",
        ),
        concat!(
            "## 1. Product\n\n### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task.\n  - [ ] 1.1.1.0. Invalid\n",
        ),
    ];
    let rendered = sources
        .iter()
        .map(|source| {
            parse_roadmap_text(source)
                .expect_err("a zero task or sub-task prefix must be rejected")
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");

    insta::assert_snapshot!(rendered, @r"
line 5, column 7: malformed anchor prefix in `1.1.0. Invalid`: task number 0 is invalid
line 6, column 9: malformed anchor prefix in `1.1.1.0. Invalid`: sub-task number 0 is invalid
");
}
