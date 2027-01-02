//! Unit checks for physical line-ending classification.

use super::first_ending;

/// Return the first physical ending as an independent scan.
fn ending_oracle(source: &str) -> Option<(usize, &'static str)> {
    let bytes = source.as_bytes();
    let index = bytes
        .iter()
        .position(|byte| *byte == b'\r' || *byte == b'\n')?;
    let ending = if bytes.get(index) == Some(&b'\r') {
        if bytes.get(index + 1) == Some(&b'\n') {
            "\r\n"
        } else {
            "\r"
        }
    } else {
        "\n"
    };
    Some((index, ending))
}

#[test]
fn first_ending_classifies_lone_and_paired_terminators() {
    let cases: &[(&str, Option<(usize, &'static str)>)] = &[
        ("no ending", None),
        ("", None),
        ("a\nb", Some((1, "\n"))),
        ("a\rb", Some((1, "\r"))),
        ("a\r\nb", Some((1, "\r\n"))),
        ("\r", Some((0, "\r"))),
        ("\r\n", Some((0, "\r\n"))),
        ("a\r\n\nb", Some((1, "\r\n"))),
    ];
    for (source, expected) in cases {
        assert_eq!(
            first_ending(source),
            *expected,
            "first ending for {source:?} must match the expected spelling"
        );
        assert_eq!(
            first_ending(source),
            ending_oracle(source),
            "first ending for {source:?} must match the independent scan"
        );
    }
}
