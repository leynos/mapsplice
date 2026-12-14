//! Masking cases: prose and literals are not code.
//!
//! The gate masks comments and string and character literals before matching,
//! so a boundary name in prose does not fail it and a spelling that a masker
//! mishandles cannot hide a real import. The verdict cases are one table of an
//! accepted source (the name survives only in prose) and its rejected
//! counterpart (the same name in code), so a masking bug on either side changes
//! a verdict. The two line-number cases stay separate because they assert the
//! reported line, not only the verdict.

use rstest::rstest;

use super::{TestResult, assert_accepted, assert_rejected, run_purity_check, tree_with};

/// One masking scenario: a source and whether the gate must accept it.
struct VerdictCase {
    /// The scenario name used in assertion diagnostics.
    name: &'static str,
    /// The source written to `error.rs`.
    source: &'static str,
    /// Whether the gate must accept the source.
    should_accept: bool,
}

/// A finding reports the source line even after a comment or string is masked.
///
/// Masking replaces characters but never newlines, so a violation on the third
/// line must still be reported on line three. A normalizer that joined lines to
/// neutralize whitespace would shift it.
#[test]
fn a_finding_reports_the_true_source_line() -> TestResult {
    let tree = tree_with(
        "error.rs",
        concat!(
            "//! Prose naming `MapspliceError` on line one.\n",
            "const URL: &str = \"https://example.org\";\n",
            "use crate::{error\n    ::Result as Boundary};\n",
        ),
    )?;
    assert_reports_line(&tree.root, 3)
}

/// A finding after a multi-line string still reports its true source line.
///
/// Masking a string keeps its newlines, so the import on line four must be
/// reported as line four rather than collapsed upward.
#[test]
fn a_multi_line_string_does_not_shift_the_reported_line() -> TestResult {
    let tree = tree_with(
        "error.rs",
        concat!(
            "// comment\n",
            "const MESSAGE: &str = \"first\n",
            "second\";\n",
            "use crate::error::Result;\n",
        ),
    )?;
    assert_reports_line(&tree.root, 4)
}

/// Assert the checker rejects a tree and names `line` for `error.rs`.
fn assert_reports_line(root: &camino::Utf8Path, line: usize) -> TestResult {
    let output = run_purity_check(root)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err(format!("the import on line {line} must be rejected").into());
    }
    let expected = format!("error.rs:{line}");
    if !stderr.contains(&expected) {
        return Err(format!("the finding must report {expected}; stderr was {stderr:?}").into());
    }
    Ok(())
}

/// Every masking scenario has the expected verdict.
#[rstest]
#[case::comment_prose(VerdictCase {
    name: "doc comment naming a boundary type",
    source: concat!(
        "//! The domain returns `RoadmapError`; `MapspliceError` and\n",
        "//! `crate::error` belong to the boundary.\n",
        "pub fn identity(text: &str) -> &str { text }\n",
    ),
    should_accept: true,
})]
#[case::counterpart_code(VerdictCase {
    name: "the same name in code",
    source: concat!(
        "//! The boundary owns `MapspliceError`.\n",
        "pub fn fail() -> crate::MapspliceError { todo!() }\n",
    ),
    should_accept: false,
})]
#[case::multi_line_string(VerdictCase {
    name: "import after a multi-line string",
    source: concat!(
        "const MESSAGE: &str = \"first\n",
        "second\";\n",
        "use crate::error::Result;\n",
    ),
    should_accept: false,
})]
#[case::lifetimes(VerdictCase {
    name: "import between lifetimes",
    source: concat!(
        "fn before<'a>(x: &'a str) -> &'a str { x }\n",
        "use crate::error::Result;\n",
        "fn after<'b>(x: &'b str) -> &'b str { x }\n",
    ),
    should_accept: false,
})]
#[case::quote_literal(VerdictCase {
    name: "import after a quote character literal",
    source: concat!(
        "const QUOTE: char = '\"';\n",
        "use crate::error::Result;\n",
        "const TEXT: &str = \"marker\";\n",
    ),
    should_accept: false,
})]
#[case::raw_string_inner_quote(VerdictCase {
    name: "raw string with an inner quote",
    source: concat!(
        "const TEXT: &str = r#\"before \" use crate::error::Result; after\"#;\n",
        "use std::fmt;\n",
    ),
    should_accept: true,
})]
#[case::import_after_raw_string(VerdictCase {
    name: "import after a raw string",
    source: concat!(
        "const TEXT: &str = r#\"before \" after\"#;\n",
        "use crate::error::Result;\n",
    ),
    should_accept: false,
})]
#[case::nested_comment(VerdictCase {
    name: "nested block comment",
    source: concat!(
        "/* outer /* nested */ still comment use crate::error::Result; */\n",
        "use std::fmt;\n",
    ),
    should_accept: true,
})]
#[case::import_after_nested_comment(VerdictCase {
    name: "import after a nested block comment",
    source: concat!(
        "/* outer /* nested */ still comment */\n",
        "use crate::error::Result;\n",
    ),
    should_accept: false,
})]
#[case::escaped_quote_literal(VerdictCase {
    name: "import after an escaped quote literal",
    source: concat!(
        "const PAIR: (char, char) = ('\\'','\"');\n",
        "use crate::error::Result;\n",
        "const TEXT: &str = \"marker\";\n",
    ),
    should_accept: false,
})]
#[case::hex_escape_literal(VerdictCase {
    name: "import after a hex escape literal",
    source: concat!(
        "const PAIR: (char, char) = ('\\x27','\"');\n",
        "use crate::error::Result;\n",
        "const TEXT: &str = \"marker\";\n",
    ),
    should_accept: false,
})]
#[case::unicode_underscore_escape(VerdictCase {
    name: "import after a braced Unicode escape",
    source: concat!(
        "const PAIR: (char, char) = ('\\u{1_F600}','\"');\n",
        "use crate::error::Result;\n",
        "const TEXT: &str = \"marker\";\n",
    ),
    should_accept: false,
})]
#[case::lifetime_pair(VerdictCase {
    name: "import between a lifetime pair",
    source: "fn before<'a>() {} use crate::error::Result; fn after<'b>() {}\n",
    should_accept: false,
})]
#[case::multibyte_literal(VerdictCase {
    name: "import after a multibyte character literal",
    source: concat!(
        "const PAIR: (char, char) = ('\u{e9}','\"');\n",
        "use crate::error::Result;\n",
        "const TEXT: &str = \"marker\";\n",
    ),
    should_accept: false,
})]
fn every_masking_scenario_has_the_expected_verdict(#[case] case: VerdictCase) -> TestResult {
    let verdict = if case.should_accept {
        assert_accepted("error.rs", case.source)
    } else {
        assert_rejected("error.rs", case.source)
    };
    verdict.map_err(|error| format!("{}: {error}", case.name).into())
}
