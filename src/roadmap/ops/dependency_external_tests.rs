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
#[case::unpadded("RFC-2", "RFC-2", &[])]
#[case::adr_hyphenated("ADR-003", "ADR-003", &[])]
#[case::adr_spaced_padded("ADR 007", "ADR-007", &[])]
#[case::with_hyphenated_reference("RFC-0002 G1", "RFC-0002", &["G1"])]
#[case::with_plain_reference("RFC 0002 G1", "RFC-0002", &["G1"])]
#[case::with_reference_list("RFC 0002 G1, G-2", "RFC-0002", &["G1", "G-2"])]
#[case::with_spaced_reference_list("RFC-0002 G1 G-2", "RFC-0002", &["G1", "G-2"])]
// `and` is a permitted connector between internal references, so `G-2` is a
// reference and its `2` must never be read as a roadmap anchor.
#[case::with_and_connector("RFC-0002 G1 and G-2", "RFC-0002", &["G1", "G-2"])]
#[case::with_and_connector_spaced("RFC-0002 G1 and G2", "RFC-0002", &["G1", "G2"])]
#[case::trailing_prose("RFC-0002 G1 and 1.1.1", "RFC-0002", &["G1"])]
#[case::terminated_by_period("RFC-0002.", "RFC-0002", &[])]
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

#[test]
fn a_range_of_internal_references_is_rejected() {
    let error = scan("RFC-0002 H4-H5", 0).expect_err("a range is not supported");

    assert!(
        error.message.contains("H4-H5"),
        "unexpected error message: {}",
        error.message
    );
    assert_eq!(error.range, 9..14, "the range should name both endpoints");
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
