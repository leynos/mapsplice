//! Source-shape cases for the domain-purity gate.
//!
//! Each test materializes one roadmap source and asserts the checker's verdict,
//! so the gate's patterns are exercised as the gate itself runs them rather
//! than as an isolated regex. The module is separate only to keep
//! `tests/domain_purity.rs` within the repository's file-size limit; the shared
//! tree and assertion helpers stay in the parent module.

use cap_std::{ambient_authority, fs_utf8::Dir};
use tempfile::TempDir;

use super::{
    TestResult,
    assert_accepted,
    assert_rejected,
    manifest_dir,
    run_purity_check,
    tree_with,
    tree_with_production_plus,
    utf8,
};

#[test]
fn a_domain_source_using_the_filesystem_is_rejected() -> TestResult {
    assert_rejected("render.rs", "use std::fs;\n")
}

#[test]
fn a_grouped_or_aliased_infrastructure_import_is_rejected() -> TestResult {
    // A brace group puts the infrastructure a level further in and an alias
    // hides it again at the call site, so neither the line-anchored `use` shape
    // nor the qualified-path shape matches. The import itself is the violation,
    // whatever local name it is bound to, so the gate must catch it before any
    // alias is resolved.
    assert_rejected("render.rs", "use std::{fs as files};\n")?;
    assert_rejected("render.rs", "use std::{fs};\n")?;
    assert_rejected("render.rs", "use std::{path, fs};\n")?;
    assert_rejected("render.rs", "use std::{io as stream, process as proc};\n")?;
    assert_rejected("render.rs", "pub use std::env;\n")?;
    // The near misses: a domain module may group imports freely, and a name
    // that merely starts with an infrastructure name is not infrastructure.
    assert_accepted("render.rs", "use std::{collections::HashMap};\n")?;
    assert_accepted("render.rs", "use crate::roadmap::{fs_helpers};\n")?;
    assert_accepted("render.rs", "use std::fmt::{self, Display};\n")
}

#[test]
fn a_nested_brace_group_does_not_hide_an_infrastructure_import() -> TestResult {
    // The third defeat of the same approach, and the one that shows why it was
    // abandoned rather than patched again. A group matcher that reads to the
    // *first* closing brace stops inside `fmt::{self, Display}` and never sees
    // the `fs` after it, while the declaration shape needs the name adjacent to
    // the root and the qualified shape needs the alias `files::read` to spell a
    // known module. All three miss, and this file is written to the domain with
    // the gate reporting success.
    //
    // The remedy is a production file, not a fragment, because that is what the
    // scan actually reads: a fragment would prove the pattern matches a string
    // rather than that the gate rejects a file.
    assert_rejected(
        "render.rs",
        concat!(
            "use std::{fmt::{self, Display}, fs as files};\n",
            "\n",
            "pub fn render(text: &str) -> Result<String, fmt::Error> {\n",
            "    let _ = files::read(\"AGENTS.md\");\n",
            "    Ok(text.into())\n",
            "}\n",
        ),
    )?;
    // Deeper nesting is the same defect one level down, so it is asserted
    // rather than assumed: a fix that only counted one brace would pass the
    // case above and fail this one.
    assert_rejected("render.rs", "use std::{fmt::{self::{a, b}, D}, net};\n")?;
    // An inner brace whose *root* is the infrastructure, so the name is
    // followed by `::` rather than by its own terminator.
    assert_rejected("render.rs", "use std::{fmt::Debug, fs::{self, File}};\n")
}

#[test]
fn an_infrastructure_import_that_spans_lines_is_rejected() -> TestResult {
    // `src/roadmap/render.rs` really does hold a `use` that spans lines, so a
    // line-at-a-time scan cannot see where the statement ends and misses the
    // multi-line spelling of every shape above. This case is what makes the
    // scan's `--multiline` flag load-bearing rather than incidental: with the
    // flag removed, this test fails and the others still pass.
    assert_rejected(
        "render.rs",
        concat!(
            "use std::{\n",
            "    fmt::{self, Display},\n",
            "    fs as files,\n",
            "};\n",
            "\n",
            "pub fn render(text: &str) -> Result<String, fmt::Error> {\n",
            "    Ok(text.into())\n",
            "}\n",
        ),
    )?;
    // A nested pair that is *not* infrastructure must still be accepted across
    // lines, so the flag widens the pattern's reach without widening its rule.
    assert_accepted(
        "render.rs",
        concat!(
            "use std::{\n",
            "    fmt::{self, Display},\n",
            "    collections::HashMap,\n",
            "};\n",
        ),
    )
}

#[test]
fn the_root_of_an_infrastructure_import_is_not_what_matters() -> TestResult {
    // The offence is reaching the filesystem, not spelling the crate root one
    // way. A rule that only knew `std::` would let the crate-rooted form land.
    assert_rejected("render.rs", "use crate::fs;\n")
}

#[test]
fn a_domain_source_reading_the_build_environment_is_rejected() -> TestResult {
    // The historical defect, in the shape it actually took: locating the proof
    // kernel through the build environment.
    assert_rejected(
        "render.rs",
        "const KERNEL: &str = env!(\"CARGO_MANIFEST_DIR\");\n",
    )?;
    assert_rejected("render.rs", "fn f() { let _ = std::env::args(); }\n")?;
    assert_rejected("render.rs", "fn f() { let _ = current_dir(); }\n")
}

#[test]
fn a_domain_source_reading_a_file_at_build_time_is_rejected() -> TestResult {
    assert_rejected(
        "render.rs",
        "const AGENTS: &str = include_str!(\"AGENTS.md\");\n",
    )
}

#[test]
fn a_domain_source_that_reaches_nothing_is_accepted() -> TestResult {
    assert_accepted(
        "render.rs",
        concat!(
            "use std::fmt;\n\npub fn render(text: &str) -> Result<String, fmt::Error> {\n",
            "    let mut out = String::new();\n    out.push_str(text);\n    Ok(out)\n}\n",
        ),
    )
}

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

#[test]
fn a_test_file_may_name_process_because_it_drives_the_binary() -> TestResult {
    // `src/roadmap/render_tests.rs` runs the built binary, so the exemption is
    // load-bearing rather than a convenience. The clean production file beside
    // it is what lets this case exercise the exemption rather than the
    // empty-tree guard.
    let tree = tree_with_production_plus(
        "render_tests.rs",
        "use std::process::Command;\n\nfn run() { let _ = Command::new(\"mapsplice\"); }\n",
    )?;
    let output = run_purity_check(&tree.root)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(
            format!("a test file may drive the built binary; stderr was {stderr:?}").into(),
        );
    }
    Ok(())
}

#[test]
fn a_production_file_may_not_name_process() -> TestResult {
    // The counterpart to the exemption above: the same text in a production
    // file must fail, so the exemption is doing the work rather than the
    // pattern simply not matching.
    assert_rejected(
        "render.rs",
        "use std::process::Command;\n\nfn run() { let _ = Command::new(\"mapsplice\"); }\n",
    )
}

#[test]
fn an_empty_domain_tree_is_not_silently_accepted() -> TestResult {
    // A scan that finds no sources must not read as success, or the gate would
    // pass for a tree that had lost its domain entirely.
    let directory = TempDir::new().map_err(|error| format!("create scratch: {error}"))?;
    let root = utf8(directory.path())?.to_path_buf();
    Dir::open_ambient_dir(&root, ambient_authority())
        .map_err(|error| format!("open scratch {root}: {error}"))?
        .create_dir_all("src/roadmap")
        .map_err(|error| format!("create src/roadmap: {error}"))?;
    let output = run_purity_check(&root)?;
    if output.status.success() {
        return Err("a domain directory holding no sources must not pass".into());
    }
    Ok(())
}

#[test]
fn the_gate_is_wired_into_the_lint_target() -> TestResult {
    // The script is only a gate if `make lint` runs it. Reading the Makefile is
    // the check the target contract already uses for the Verus targets.
    let makefile = Dir::open_ambient_dir(manifest_dir(), ambient_authority())
        .map_err(|error| format!("open repository root: {error}"))?
        .read_to_string("Makefile")
        .map_err(|error| format!("read Makefile: {error}"))?;
    if !makefile.contains("\nlint: check-verification-ledger check-domain-purity") {
        return Err("the domain-purity gate must be a prerequisite of `make lint`".into());
    }
    if !makefile.contains("\ncheck-domain-purity: check-ripgrep") {
        return Err("the domain-purity gate must require ripgrep like its sibling check".into());
    }
    Ok(())
}
