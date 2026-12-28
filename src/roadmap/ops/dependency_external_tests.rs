//! Unit coverage for external design-document recognition.

use rstest::rstest;

use super::scan;

/// Recognize a reference at offset zero and return its normalized form.
fn recognized(value: &str) -> (String, Vec<String>) {
    let scanned = scan(value, 0)
        .expect("a well-formed reference should scan")
        .expect("a document type should be recognized");
    (scanned.reference.document, scanned.reference.refs)
}

#[rstest]
#[case::hyphenated("RFC-0002", "RFC-0002", &[])]
#[case::spaced("RFC 0002", "RFC-0002", &[])]
#[case::spaced_hyphenated("RFC -0002", "RFC-0002", &[])]
#[case::spaced_hyphenated_adr("ADR -003", "ADR-003", &[])]
#[case::unpadded("RFC-2", "RFC-2", &[])]
#[case::adr_hyphenated("ADR-003", "ADR-003", &[])]
#[case::adr_spaced_padded("ADR 007", "ADR-007", &[])]
#[case::with_hyphenated_reference("RFC-0002 G1", "RFC-0002", &["G1"])]
#[case::with_plain_reference("RFC 0002 G1", "RFC-0002", &["G1"])]
#[case::with_reference_list("RFC 0002 G1, G-2", "RFC-0002", &["G1", "G-2"])]
#[case::with_compact_comma_reference_list("RFC-0002 G1,G-2", "RFC-0002", &["G1", "G-2"])]
#[case::with_spaced_reference_list("RFC-0002 G1 G-2", "RFC-0002", &["G1", "G-2"])]
// `and` is a permitted connector between internal references, so `G-2` is a
// reference and its `2` must never be read as a roadmap anchor.
#[case::with_and_connector("RFC-0002 G1 and G-2", "RFC-0002", &["G1", "G-2"])]
#[case::with_and_connector_spaced("RFC-0002 G1 and G2", "RFC-0002", &["G1", "G2"])]
#[case::trailing_prose("RFC-0002 G1 and 1.1.1", "RFC-0002", &["G1"])]
#[case::terminated_by_period("RFC-0002.", "RFC-0002", &[])]
// A terminal full stop ends the reference list rather than continuing it as a
// dotted number, so the reference before it is still recognized.
#[case::reference_terminated_by_period("RFC-0002 G1.", "RFC-0002", &["G1"])]
// A non-breaking space is whitespace, so it separates the type from its number
// just as a normal space does; otherwise the digits could be read as an anchor.
#[case::non_breaking_space("RFC\u{00a0}0002", "RFC-0002", &[])]
#[case::non_breaking_space_reference("RFC-0002\u{00a0}G1", "RFC-0002", &["G1"])]
fn external_references_are_recognized(
    #[case] value: &str,
    #[case] expected_document: &str,
    #[case] refs: &[&str],
) {
    let (document, actual_refs) = recognized(value);

    assert_eq!(
        document, expected_document,
        "unexpected document for {value:?}"
    );
    assert_eq!(
        actual_refs,
        refs.iter()
            .map(|item| (*item).to_owned())
            .collect::<Vec<_>>(),
        "unexpected references for {value:?}"
    );
}

#[rstest]
#[case::lowercase("rfc-0002")]
#[case::mixed_case("Rfc-0002")]
#[case::unknown_type("DOC-0001")]
#[case::no_number("RFC-")]
#[case::number_runs_into_letters("RFC-0002A")]
#[case::no_separator("RFC0002")]
#[case::spaced_broken_hyphen("RFC - 0002")]
// A dotted number after the type is a citation, not a document number
// truncated to its first component.
#[case::dotted_document_citation("RFC 1.1.3")]
#[case::dotted_adr_citation("ADR 1.1.4")]
#[case::dotted_hyphenated_citation("RFC-1.1.3")]
fn malformed_or_foreign_shapes_are_not_recognized(#[case] value: &str) {
    let result = scan(value, 0).expect("a foreign shape is not an error");

    assert!(
        result.is_none(),
        "expected no external reference in {value:?}, got {result:?}"
    );
}

/// Scanning at the embedded `RFC` is the real check: at byte zero the type
/// never matches, so a scanner that dropped the preceding-character test would
/// still pass.
#[test]
fn a_document_type_that_continues_a_word_is_not_recognized() {
    let result = scan("XRFC-0002", 1).expect("a foreign shape is not an error");

    assert!(
        result.is_none(),
        "a word-continuing type must not be recognized, got {result:?}"
    );
}

/// An opening parenthesis is a word boundary for the document type.
#[test]
fn a_parenthesized_document_is_recognized_at_its_word_start() {
    let value = "(RFC-0002 G-2.1.1).";
    let scanned = scan(value, 1)
        .expect("a parenthesized document is not an error")
        .expect("the document should be recognized after the parenthesis");

    assert_eq!(
        scanned.reference,
        super::ExternalReference {
            document: "RFC-0002".to_owned(),
            refs: Vec::new(),
        },
        "the document should be recognized after the opening parenthesis"
    );
    assert_eq!(
        scanned.end, 9,
        "the scan should stop after the document number in {value:?}"
    );
    assert_eq!(
        value.get(scanned.end..),
        Some(" G-2.1.1)."),
        "the dotted reference should remain after the document"
    );
}

/// A document type after another document's reference list starts a new
/// document rather than becoming an internal reference.
#[test]
fn a_second_document_ends_the_first_reference_list() {
    let scanned = scan("RFC-0002 G1, ADR-003 H2", 0)
        .expect("both documents should scan")
        .expect("the first document should be recognized");

    assert_eq!(
        scanned.reference,
        super::ExternalReference {
            document: "RFC-0002".to_owned(),
            refs: vec!["G1".to_owned()],
        },
        "the first document should keep only its own reference"
    );
    assert_eq!(
        scanned.end, 11,
        "the scan should stop before the second document"
    );
    let second = scan("RFC-0002 G1, ADR-003 H2", 13)
        .expect("the second document should scan")
        .expect("the second document should be recognized");
    assert_eq!(
        second.reference,
        super::ExternalReference {
            document: "ADR-003".to_owned(),
            refs: vec!["H2".to_owned()],
        },
        "the second document should carry its own reference"
    );
}

#[rstest]
#[case("RFC-0002 H4-H5")]
#[case("RFC-0002 H4–H5")]
#[case("RFC-0002 G1-3")]
#[case("RFC-0002 G1–3")]
fn a_range_of_internal_references_is_rejected(#[case] source: &str) {
    let error = scan(source, 0).expect_err("a range is not supported");

    assert!(
        error.message.contains("H4-H5"),
        "unexpected error message: {}",
        error.message
    );
    assert_eq!(
        error.range,
        9..source.len(),
        "the range should name both endpoints"
    );
}

#[test]
fn the_scanner_reports_the_offset_after_the_reference() {
    let scanned = scan("RFC-0002 G1 and 1.1.1", 0)
        .expect("the reference should scan")
        .expect("the reference should be recognized");

    assert_eq!(
        scanned.end, 11,
        "the scanner should stop before the trailing prose"
    );
    assert_eq!(
        "RFC-0002 G1 and 1.1.1".get(scanned.end..),
        Some(" and 1.1.1"),
        "the trailing text should begin with the separating space"
    );
}

/// A dotted continuation belongs to the prose, not to the internal reference
/// before it: consuming `G1` from `G1.2` would be a prefix match.
#[rstest]
#[case::plain_reference("RFC-0002 G1.2.")]
#[case::hyphenated_reference("RFC-0002 G-1.2.")]
#[case::hyphenated_multilevel("RFC-0002 G-2.1.1.")]
fn a_dotted_internal_reference_is_not_consumed_as_a_prefix(#[case] value: &str) {
    let scanned = scan(value, 0)
        .expect("a dotted continuation is not a range error")
        .expect("the document itself is still recognized");

    assert_eq!(
        scanned.reference,
        super::ExternalReference {
            document: "RFC-0002".to_owned(),
            refs: Vec::new(),
        },
        "a dotted continuation must not be truncated to a reference prefix in {value:?}"
    );
    assert_eq!(
        scanned.end, 8,
        "the scan should stop after the document number in {value:?}"
    );
}

/// A compact comma is a reference separator, but a dotted continuation after
/// it still stops the reference list before the complete prefix.
#[test]
fn a_compact_comma_dotted_reference_stops_after_the_complete_prefix() {
    let value = "RFC-0002 G1,G-2.1.1.";
    let scanned = scan(value, 0)
        .expect("a dotted continuation is not a range error")
        .expect("the document itself is still recognized");

    assert_eq!(
        scanned.reference,
        super::ExternalReference {
            document: "RFC-0002".to_owned(),
            refs: vec!["G1".to_owned()],
        },
        "only the complete reference before the comma should be consumed"
    );
    assert_eq!(
        scanned.end, 11,
        "the scan should stop after G1 in {value:?}"
    );
    assert_eq!(
        value.get(scanned.end..),
        Some(",G-2.1.1."),
        "the dotted reference should remain as trailing prose"
    );
}

/// The document number must not be re-read as an anchor, so a padded number is
/// consumed whole rather than rejected as non-canonical.
#[test]
fn a_padded_document_number_is_kept_whole() {
    let (document, _) = recognized("ADR-0007 and 1.1.1");

    assert_eq!(
        document, "ADR-0007",
        "the source padding should be preserved in the normalized form"
    );
}
