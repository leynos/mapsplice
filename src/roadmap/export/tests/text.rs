//! Unit tests for export inline rendering and label recognition.

use markdown::mdast::{Node, Text};
use proptest::prelude::*;
use rstest::rstest;

use super::paragraph;
use crate::roadmap::{
    export::text::{entry_from_rendered, paragraph_entry, render_text},
    render::inline::render_inline_export,
};

#[test]
fn plain_paragraph_without_a_label_is_unlabelled() {
    let (key, value) =
        paragraph_entry(&paragraph("A plain sentence.")).expect("plain text should render");

    assert_eq!(key, None);
    assert_eq!(value, "A plain sentence.");
}

/// A colon in plain text divides the key from the value at the first split.
#[test]
fn plain_label_splits_at_the_first_colon() {
    let (key, value) =
        paragraph_entry(&paragraph("Question: what next?")).expect("labelled text should render");

    assert_eq!(key.as_deref(), Some("Question"));
    assert_eq!(value, "what next?");
}

/// Text that cannot form a label is kept whole in the value.
#[rstest]
#[case::digit_in_label("Step 1: continue.")]
#[case::punctuation_in_label("A/B: value.")]
#[case::empty_label(": value")]
#[case::strong_without_colon("**Note** body text")]
#[case::strong_unsupported_characters("**Note 2:** body")]
#[case::emphasis_first("*Emphasis*: body")]
fn unrecognized_label_keeps_the_original_text(#[case] source: &str) {
    let (key, value) = paragraph_entry(&paragraph(source)).expect("text should render");

    assert_eq!(key, None, "unexpected label for {source:?}");
    assert_eq!(value, source, "the original text should be preserved");
}

/// Labels export identically however their internal whitespace is written.
#[rstest]
#[case::single_space("Proof first: demonstrate the invariant.")]
#[case::repeated_spaces("Proof   first: demonstrate the invariant.")]
#[case::soft_wrap("Proof\nfirst: demonstrate the invariant.")]
#[case::hard_break("Proof  \nfirst: demonstrate the invariant.")]
#[case::tab("Proof\tfirst: demonstrate the invariant.")]
fn label_whitespace_is_normalized_before_recognition(#[case] source: &str) {
    let (key, value) = paragraph_entry(&paragraph(source)).expect("text should render");

    assert_eq!(key.as_deref(), Some("Proof first"));
    assert_eq!(value, "demonstrate the invariant.");
}

#[test]
fn strong_label_splits_and_is_removed_from_the_value() {
    let (key, value) =
        paragraph_entry(&paragraph("**Note:** body text")).expect("strong label should render");

    assert_eq!(key.as_deref(), Some("Note"));
    assert_eq!(value, "body text");
}

/// Recovered prose splits labels, gated on real strong provenance.
#[rstest]
#[case::plain_label("Success: keep this.", false, Some("Success"), "keep this.")]
#[case::strong_label("**Success:** keep this.", true, Some("Success"), "keep this.")]
#[case::strong_lookalike_without_provenance(
    "**Success:** keep this.",
    false,
    None,
    "**Success:** keep this."
)]
#[case::escaped_colon_outside("**Success**: keep this.", true, None, "**Success**: keep this.")]
fn entry_from_rendered_recognizes_labels(
    #[case] rendered: &str,
    #[case] strong_label: bool,
    #[case] expected_key: Option<&str>,
    #[case] expected_value: &str,
) {
    let (key, value) = entry_from_rendered(rendered, strong_label);

    assert_eq!(
        key.as_deref(),
        expected_key,
        "unexpected label for {rendered:?}"
    );
    assert_eq!(value, expected_value, "unexpected value for {rendered:?}");
}

#[test]
fn render_text_collapses_soft_wrapped_lines() {
    let paragraph = paragraph("alpha\nbeta");

    let rendered = render_text(&paragraph.children).expect("text should render");

    assert_eq!(rendered, "alpha beta");
}

/// Export text is data, not Markdown source, so it must not carry the escape
/// backslashes that the rewrite renderer needs to keep Markdown reparsable.
#[rstest]
#[case::parentheses("Cost (estimate) stays literal.")]
#[case::underscore("A snake_case name stays literal.")]
#[case::brackets("A [bracketed] phrase stays literal.")]
#[case::hash("Issue #144 stays literal.")]
fn render_text_emits_literal_metacharacters(#[case] source: &str) {
    let (key, value) = paragraph_entry(&paragraph(source)).expect("text should render");

    assert_eq!(key, None, "unexpected label for {source:?}");
    assert_eq!(value, source, "metacharacters should survive unescaped");
}

/// Supported formatting nodes still retain their Markdown delimiters; only
/// plain text is emitted literally.
#[test]
fn render_text_preserves_supported_formatting_nodes() {
    let (key, value) = paragraph_entry(&paragraph("Keep **bold** and `code` (literal)."))
        .expect("formatted text should render");

    assert_eq!(key, None, "formatting should not create a label");
    assert_eq!(
        value, "Keep **bold** and `code` (literal).",
        "formatting delimiters and parentheses should stay literal"
    );
}

/// Metacharacters inside formatting children must stay literal too. A mode
/// regression that escaped a `Strong`, `Emphasis` or `Delete` child would
/// otherwise pass every test whose formatting contains only plain words.
#[rstest]
#[case::strong("**Emit (pretty) snake_case**")]
#[case::emphasis("*Note (x) and #1*")]
#[case::delete("~~old (text)~~")]
fn formatting_children_keep_literal_metacharacters(#[case] source: &str) {
    let (key, value) = paragraph_entry(&paragraph(source)).expect("formatted text should render");

    assert_eq!(
        key, None,
        "formatting should not create a label for {source:?}"
    );
    assert_eq!(
        value, source,
        "formatting children should stay unescaped for {source:?}"
    );
}

/// A link label is rendered in the same mode as the surrounding text, so its
/// metacharacters stay literal and inner emphasis keeps its delimiters.
#[test]
fn link_labels_keep_literal_metacharacters() {
    let (key, value) = paragraph_entry(&paragraph("[see (this) _now_](https://example.com)"))
        .expect("link text should render");

    assert_eq!(key, None, "a link label should not create a label");
    assert_eq!(
        value, "[see (this) *now*](https://example.com)",
        "link labels should stay unescaped and keep inner emphasis delimiters"
    );
}

/// A footnote reference is visible citation text, so its marker survives into
/// the exported value where a consumer can tell a citation exists.
#[rstest]
#[case::trailing("Task.[^1]", "Task.[^1]")]
#[case::mid_sentence("See [^note] for detail.", "See [^note] for detail.")]
fn footnote_reference_markers_survive_export(#[case] source: &str, #[case] expected: &str) {
    let cited = paragraph(&format!("{source}\n\n[^1]: Note.\n[^note]: Other.\n"));
    let (key, value) = paragraph_entry(&cited).expect("cited text should render");

    assert_eq!(
        key, None,
        "a reference must not create a label in {source:?}"
    );
    assert_eq!(value, expected, "the reference marker must stay visible");
}

#[test]
fn render_text_trims_and_collapses_explicit_whitespace() {
    let nodes = [Node::Text(Text {
        value: "  alpha    beta  ".to_owned(),
        position: None,
    })];

    let rendered = render_text(&nodes).expect("text should render");

    assert_eq!(rendered, "alpha beta");
}

/// Characters the Markdown renderer escapes, plus characters that begin
/// Markdown constructs and ordinary letters and digits to combine them.
const LITERAL_CHARACTERS: &[char] = &[
    '\\', '*', '_', '`', '(', ')', '[', ']', '#', '-', '+', '!', '<', '>', '&', '|', '{', '}',
    '\'', '"', ' ', '\t', 'a', 'Z', '0', '.',
];

/// Generate plain text from characters that invite escaping.
fn literal_text() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(LITERAL_CHARACTERS), 0..24)
        .prop_map(|characters| characters.into_iter().collect())
}

proptest! {
    /// Export rendering is the identity on plain text. It must not add,
    /// remove or transform characters, so literal backslashes and Markdown
    /// metacharacters reach consumers exactly as they appear in the source.
    /// This exercises the renderer on its own: whitespace normalization is a
    /// separate step, deliberately excluded here so its collapsing cannot
    /// mask a rendering change.
    #[test]
    fn export_rendering_keeps_literal_text_unchanged(value in literal_text()) {
        let nodes = [Node::Text(Text {
            value: value.clone(),
            position: None,
        })];

        let rendered = render_inline_export(&nodes).expect("text should render");

        prop_assert_eq!(rendered.as_str(), value.as_str());
    }
}
