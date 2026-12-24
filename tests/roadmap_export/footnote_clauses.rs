//! Export behaviour for citation markers inside a `Requires` clause.
//!
//! A dependency clause ends at its last anchor, and markers inside it are
//! content: each must stay visible, a numeric label must not be read as an
//! anchor, a repeated label is two citations, and a literal `[^` in prose must
//! not swallow a real marker that follows it.
//!
//! Every case shares one shape — a step paragraph, optional definitions, then a
//! task — and asserts the same two exported values. They are therefore one
//! table, so a new regression adds a row rather than another near-identical
//! test body.

use super::*;

/// One clause case: the paragraph under test and the values it must export.
struct ClauseCase {
    /// The clause paragraph, including any citation markers.
    paragraph: &'static str,
    /// Definitions the paragraph's markers refer to.
    definitions: &'static str,
    /// The dependencies the step must export.
    requires: &'static [&'static str],
    /// The question text the step must export, or `None` when it has none.
    question: Option<&'static str>,
}

/// Export one case and assert its dependencies and question.
#[rstest]
#[case::citation_after_anchor(
    ClauseCase {
        // The clause consumes the anchor; the marker sits in the following
        // prose, so it must stay visible ahead of that prose.
        paragraph: "Requires 1.1.1.[^note] See source.",
        definitions: "[^note]: Source.",
        requires: &["1.1.1"],
        question: Some("[^note] See source."),
    }
)]
#[case::citation_before_anchor(
    ClauseCase {
        // The marker is inside the clause, before the anchor.
        paragraph: "Requires [^note] 1.1.1. See source.",
        definitions: "[^note]: Source.",
        requires: &["1.1.1"],
        question: Some("[^note] See source."),
    }
)]
#[case::citation_between_keyword_and_anchor(
    ClauseCase {
        // A reference with no surrounding space separates the keyword from
        // the anchor in dependency collection, which flattens a reference to
        // whitespace. The boundary scan blanks the marker to spaces too, so
        // the anchor is consumed rather than left in the exported prose.
        paragraph: "Requires[^note]1.1.1. See source.",
        definitions: "[^note]: Source.",
        requires: &["1.1.1"],
        question: Some("[^note] See source."),
    }
)]
#[case::repeated_marker_inside_and_after(
    ClauseCase {
        // The clause recovers its own marker and the identical marker in the
        // prose is a second citation, so neither may be dropped.
        paragraph: "Requires [^note] 1.1.1. See [^note].",
        definitions: "[^note]: Source.",
        requires: &["1.1.1"],
        question: Some("[^note] See [^note]."),
    }
)]
#[case::label_with_internal_whitespace(
    ClauseCase {
        // GFM rejects a literal space in a footnote label, but a character
        // reference decodes to one, so the decoded label can hold whitespace.
        // Collapsing shortens the label; the marker's offset must still map to
        // the collapsed marker, or the citation disappears from the clause.
        paragraph: "Requires [^a&#32;&#32;b] 1.1.1. See source.",
        definitions: "[^a&#32;&#32;b]: Source.",
        requires: &["1.1.1"],
        question: Some("[^a b] See source."),
    }
)]
#[case::non_breaking_space_in_clause_and_prose(
    ClauseCase {
        paragraph: "Requires [^two&#160;words] 1.1.1. See [^two&#160;words].",
        definitions: "[^two&#160;words]: Source.",
        requires: &["1.1.1"],
        question: Some("[^two words] See [^two words]."),
    }
)]
#[case::numeric_marker_label(
    ClauseCase {
        // `[^1.1.1]` renders as `[^1.1.1]`, whose label looks like an anchor.
        // The boundary is decided on the blanked rendering, so the marker can
        // be neither read as a dependency nor split, leaving stray brackets.
        paragraph: "Requires [^1.1.1] explanation.",
        definitions: "[^1.1.1]: A numeric citation.",
        requires: &[],
        question: Some("[^1.1.1] explanation."),
    }
)]
#[case::literal_opener_before_marker(
    ClauseCase {
        // The escaped opener renders as `[^` but is not a marker, so the real
        // `[^note]` that follows is still selected and the anchor is consumed.
        paragraph: "Requires \\[^ [^note] 1.1.1. See source.",
        definitions: "[^note]: Source.",
        requires: &["1.1.1"],
        question: Some("[^note] See source."),
    }
)]
#[case::whitespace_only_literal(
    ClauseCase {
        // `[^ ]` is literal text, not a reference, so only the trailing real
        // citation appears in the exported prose.
        paragraph: "Requires \\[^ ] 1.1.1. See [^note].",
        definitions: "[^note]: Source.",
        requires: &["1.1.1"],
        question: Some("See [^note]."),
    }
)]
#[case::nine_one_byte_labels(
    ClauseCase {
        // Blanking each marker to spaces must keep byte length equal for runs
        // of one-byte labels.
        paragraph: "Requires [^a] [^b] [^c] [^d] [^e] [^f] [^g] [^h] [^i] 1.1.1. See source.",
        definitions: concat!(
            "[^a]: A.\n[^b]: B.\n[^c]: C.\n[^d]: D.\n[^e]: E.\n",
            "[^f]: F.\n[^g]: G.\n[^h]: H.\n[^i]: I.",
        ),
        requires: &["1.1.1"],
        question: Some("[^a] [^b] [^c] [^d] [^e] [^f] [^g] [^h] [^i] See source."),
    }
)]
#[case::six_two_byte_labels(
    ClauseCase {
        // Two-byte labels exercise offset mapping across a wider span.
        paragraph: "Requires [^é] [^è] [^ê] [^ë] [^ç] [^à] 1.1.1. See source.",
        definitions: "[^é]: A.\n[^è]: B.\n[^ê]: C.\n[^ë]: D.\n[^ç]: E.\n[^à]: F.",
        requires: &["1.1.1"],
        question: Some("[^é] [^è] [^ê] [^ë] [^ç] [^à] See source."),
    }
)]
#[case::three_and_four_byte_labels(
    ClauseCase {
        // Three- and four-byte labels cover the remaining UTF-8 widths.
        paragraph: "Requires [^中] [^😀] [^文] 1.1.1. See source.",
        definitions: "[^中]: A.\n[^😀]: B.\n[^文]: C.",
        requires: &["1.1.1"],
        question: Some("[^中] [^😀] [^文] See source."),
    }
)]
fn a_citation_in_a_requires_clause_exports_its_expected_values(
    workspace: TestResult<Workspace>,
    #[case] case: ClauseCase,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&format!(
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "{}\n\n",
            "{}\n\n",
            "- [ ] 1.1.1. Task.\n",
        ),
        case.paragraph, case.definitions
    ))?;

    let exported = export(&test_workspace)?;
    let document = parse_export(&exported)?;
    let step = members(&document, "phases")
        .first()
        .and_then(|phase| members(phase, "steps").first())
        .ok_or("the export should contain the step")?;

    require_equal(
        &step.get("requires"),
        &Some(&serde_json::json!(case.requires)),
        "the clause's dependencies",
    )?;
    let expected_question = case.question.map(serde_json::Value::from);
    require_equal(
        &step.get("question"),
        &expected_question.as_ref(),
        "the citation markers and prose the clause keeps",
    )?;
    Ok(())
}
