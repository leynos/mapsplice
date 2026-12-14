//! Masking cases: prose and literals are not code.
//!
//! The gate masks comments and string and character literals before matching,
//! so a boundary name in prose does not fail it and a spelling that a masker
//! mishandles cannot hide a real import. Each pair below is an accepted case
//! (the name survives only in prose) and its rejected counterpart (the same
//! name in code), so a masking bug on either side changes a verdict.

use super::{TestResult, assert_accepted, assert_rejected, run_purity_check, tree_with};

/// A comment that names a rejected type is prose, not a violation.
///
/// The gate masks comments before matching, so a doc comment can describe the
/// contract without failing itself.
#[test]
fn a_comment_naming_a_rejected_type_is_accepted() -> TestResult {
    assert_accepted(
        "error.rs",
        concat!(
            "//! The domain returns `RoadmapError`; `MapspliceError` and\n",
            "//! `crate::error` belong to the boundary.\n",
            "pub fn identity(text: &str) -> &str { text }\n",
        ),
    )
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
    let output = run_purity_check(&tree.root)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err("the import on line three must be rejected".into());
    }
    if !stderr.contains("error.rs:3") {
        return Err(format!("the finding must report line 3; stderr was {stderr:?}").into());
    }
    Ok(())
}

/// A string literal that spans lines must not hide the import below it.
#[test]
fn an_import_after_a_multi_line_string_is_rejected() -> TestResult {
    assert_rejected(
        "error.rs",
        concat!(
            "const MESSAGE: &str = \"first\n",
            "second\";\n",
            "use crate::error::Result;\n",
        ),
    )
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
    let output = run_purity_check(&tree.root)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err("the import on line four must be rejected".into());
    }
    if !stderr.contains("error.rs:4") {
        return Err(format!("the finding must report line 4; stderr was {stderr:?}").into());
    }
    Ok(())
}

/// Lifetime annotations are not character literals.
///
/// Treating `'a` as the start of a quoted character would mask everything
/// between two lifetimes, including the import between them.
#[test]
fn lifetimes_do_not_mask_an_import_between_them() -> TestResult {
    assert_rejected(
        "error.rs",
        concat!(
            "fn before<'a>(x: &'a str) -> &'a str { x }\n",
            "use crate::error::Result;\n",
            "fn after<'b>(x: &'b str) -> &'b str { x }\n",
        ),
    )
}

/// A character literal containing a quote must not open a string match.
///
/// Without a character-literal alternative, `'"'` is read as an opening double
/// quote and the string match consumes the import up to the next `"`.
#[test]
fn a_quote_character_literal_does_not_hide_the_import_below_it() -> TestResult {
    assert_rejected(
        "error.rs",
        concat!(
            "const QUOTE: char = '\"';\n",
            "use crate::error::Result;\n",
            "const TEXT: &str = \"marker\";\n",
        ),
    )
}

/// A raw string ends only at a delimiter with the same hash count.
///
/// The boundary name occurs only inside the literal, so the file is valid: the
/// inner quote must not close the string early and expose the text after it.
#[test]
fn a_raw_string_with_an_inner_quote_is_accepted() -> TestResult {
    assert_accepted(
        "error.rs",
        concat!(
            "const TEXT: &str = r#\"before \" use crate::error::Result; after\"#;\n",
            "use std::fmt;\n",
        ),
    )
}

/// An import after a raw string is still rejected.
#[test]
fn an_import_after_a_raw_string_is_rejected() -> TestResult {
    assert_rejected(
        "error.rs",
        concat!(
            "const TEXT: &str = r#\"before \" after\"#;\n",
            "use crate::error::Result;\n",
        ),
    )
}

/// A nested block comment is masked whole, including its inner terminator.
///
/// Rust block comments nest, so a regex that stops at the first `*/` would
/// expose the rest of the comment — here the boundary import — as code.
#[test]
fn a_nested_block_comment_is_masked_whole() -> TestResult {
    assert_accepted(
        "error.rs",
        concat!(
            "/* outer /* nested */ still comment use crate::error::Result; */\n",
            "use std::fmt;\n",
        ),
    )
}

/// The counterpart: an import after a nested comment is still rejected.
#[test]
fn an_import_after_a_nested_block_comment_is_rejected() -> TestResult {
    assert_rejected(
        "error.rs",
        concat!(
            "/* outer /* nested */ still comment */\n",
            "use crate::error::Result;\n",
        ),
    )
}

/// An escaped single quote closes its literal at the right place.
///
/// `('\'', '"')` has an escaped quote in the first literal; a scan that stops
/// at the first `'` reads the comma and the following quotes as a literal and
/// then treats `"` as the start of a string, hiding the import.
#[test]
fn an_escaped_quote_literal_does_not_hide_the_import_below_it() -> TestResult {
    // No space after the comma: with one, the closing quote of the first
    // literal already separates the pair and the defect stays hidden.
    assert_rejected(
        "error.rs",
        concat!(
            "const PAIR: (char, char) = ('\\'','\"');\n",
            "use crate::error::Result;\n",
            "const TEXT: &str = \"marker\";\n",
        ),
    )?;
    // The hex and braced-Unicode spellings are the same defect with a wider
    // escape; a braced body may contain underscores.
    for pair in ["('\\x27','\"')", "('\\u{1_F600}','\"')"] {
        let source = format!(
            "const PAIR: (char, char) = {pair};\nuse crate::error::Result;\nconst TEXT: &str = \
             \"marker\";\n"
        );
        assert_rejected("error.rs", &source)?;
    }
    Ok(())
}

/// Two lifetimes on one line must not mask the code between them.
#[test]
fn a_lifetime_pair_does_not_mask_the_import_between_them() -> TestResult {
    assert_rejected(
        "error.rs",
        "fn before<'a>() {} use crate::error::Result; fn after<'b>() {}\n",
    )
}

/// A multibyte plain character literal closes after one character.
///
/// Advancing one byte stops inside the UTF-8 sequence, misses the closing
/// quote, and lets the comma and the next literal mask the import.
#[test]
fn a_multibyte_character_literal_does_not_hide_the_import_below_it() -> TestResult {
    assert_rejected(
        "error.rs",
        concat!(
            "const PAIR: (char, char) = ('\u{e9}','\"');\n",
            "use crate::error::Result;\n",
            "const TEXT: &str = \"marker\";\n",
        ),
    )
}

/// The counterpart: the same name outside a comment is still rejected.
#[test]
fn the_same_name_outside_a_comment_is_rejected() -> TestResult {
    assert_rejected(
        "error.rs",
        concat!(
            "//! The boundary owns `MapspliceError`.\n",
            "pub fn fail() -> crate::MapspliceError { todo!() }\n",
        ),
    )
}
