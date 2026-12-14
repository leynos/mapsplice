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
#[case::trailing_prose("RFC-0002 G1 and 1.1.1", "RFC-0002", &["G1"])]
#[case::terminated_by_period("RFC-0002.", "RFC-0002", &[])]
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
        refs.iter().map(|item| (*item).to_owned()).collect::<Vec<_>>(),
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
#[case::continuation_of_a_word("XRFC-0002")]
fn malformed_or_foreign_shapes_are_not_recognized(#[case] value: &str) {
    let result = scan(value, 0).expect("a foreign shape is not an error");

    assert!(
        result.is_none(),
        "expected no external reference in {value:?}, got {result:?}"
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
    assert_eq!(
        error.range,
        9..14,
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
