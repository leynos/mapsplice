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

/// One reported-line scenario: a source and the line its finding must name.
struct LineCase {
    /// Scenario name used in assertion diagnostics.
    name: &'static str,
    /// The source written to `error.rs`.
    source: &'static str,
    /// The one-based line the finding must report.
    line: usize,
}

/// A finding reports its true source line after masking.
#[rstest]
#[case::after_comment_and_string(LineCase {
    name: "after a comment and a URL string",
    source: concat!(
        "//! Prose naming `MapspliceError` on line one.\n",
        "const URL: &str = \"https://example.org\";\n",
        "use crate::{error\n    ::Result as Boundary};\n",
    ),
    line: 3,
})]
#[case::after_multi_line_string(LineCase {
    name: "after a multi-line string",
    source: concat!(
        "// comment\n",
        "const MESSAGE: &str = \"first\n",
        "second\";\n",
        "use crate::error::Result;\n",
    ),
    line: 4,
})]
fn a_finding_reports_its_true_source_line(#[case] case: LineCase) -> TestResult {
    let tree = tree_with("error.rs", case.source)?;
    assert_reports_line(&tree.root, case.line)
        .map_err(|error| format!("{}: {error}", case.name).into())
}

/// Assert the checker rejects a tree and names `line` for `error.rs`.
fn assert_reports_line(root: &camino::Utf8Path, line: usize) -> TestResult {
    let output = run_purity_check(root)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err(format!("the import on line {line} must be rejected").into());
    }
    // Match the complete record, so a formatter that appends a digit
    // (`error.rs:30` for line 3) does not pass.
    // The checker prints the source's full path, so the finding ends with
    // `error.rs:<line>`. Match the whole `:<line>` suffix so a formatter that
    // appends a digit (`error.rs:30` for line 3) does not pass.
    let suffix = format!("error.rs:{line}");
    let reports = stderr.lines().any(|record| {
        let mut rest = record;
        while let Some((_, after)) = rest.split_once(&suffix) {
            if !after.starts_with(|c: char| c.is_ascii_digit()) {
                return true;
            }
            rest = after;
        }
        false
    });
    if !reports {
        return Err(format!("the finding must report {suffix}; stderr was {stderr:?}").into());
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
