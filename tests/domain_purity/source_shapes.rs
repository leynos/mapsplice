//! Source-shape cases for the domain-purity gate.
//!
//! Each test materializes one roadmap source and asserts the checker's verdict,
//! so the gate's patterns are exercised as the gate itself runs them rather
//! than as an isolated regex. The module is separate only to keep
//! `tests/domain_purity.rs` within the repository's file-size limit; the shared
//! tree and assertion helpers stay in the parent module.

use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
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

// The domain returns its own error type. Naming the crate-wide command error,
// the export-contract error, or the module that defines them would make the
// domain depend on the boundaries that convert it, which is the dependency
// direction the gate exists to prevent.
#[rstest]
#[case::crate_error_type("use crate::MapspliceError;\n", false)]
#[case::export_error_type("use crate::ExportError;\n", false)]
#[case::grouped_boundary_type("use crate::error::{MapspliceError, Result};\n", false)]
#[case::qualified_error_type("pub fn fail() -> crate::MapspliceError { todo!() }\n", false)]
#[case::grouped_error_module("use crate::{error::Result, roadmap::RoadmapDocument};\n", false)]
#[case::bare_error_module("use crate::{error};\n", false)]
#[case::renamed_error_module("use crate::{error as boundary};\n", false)]
#[case::later_bare_error_module("use crate::{roadmap::RoadmapDocument, error};\n", false)]
#[case::error_after_nested_group(
    "use crate::{roadmap::{RoadmapResult}, error as boundary};\n",
    false
)]
#[case::aliased_crate_root("use crate as boundary;\nuse boundary::error::Result;\n", false)]
#[case::grouped_crate_root_alias(
    "use crate::{self as boundary};\nuse boundary::error::Result;\n",
    false
)]
#[case::later_grouped_crate_root_alias(
    "use crate::{roadmap::RoadmapDocument, self as boundary};\nuse boundary::error::Result;\n",
    false
)]
#[case::spaced_crate_error_alias("use crate :: error as boundary;\nuse boundary::Result;\n", false)]
#[case::spaced_grouped_error("use crate :: { error };\n", false)]
#[case::spaced_grouped_crate_root_alias(
    "use crate :: { self as root };\nuse root::error::Result;\n",
    false
)]
#[case::spaced_grouped_error_separator("use crate::{error :: Result as Boundary};\n", false)]
#[case::spaced_later_grouped_error_separator(
    "use crate::{roadmap::RoadmapDocument, error :: Result as Boundary};\n",
    false
)]
#[case::broken_grouped_error_separator("use crate::{error\n    :: Result as Boundary};\n", false)]
#[case::broken_later_grouped_error_separator(
    "use crate::{roadmap::RoadmapDocument, error\n    :: Result as Boundary};\n",
    false
)]
// A `//` inside a string literal must not start a comment. If comments are
// masked before strings, the string's tail is treated as a comment and the
// following import is hidden inside the unterminated string.
#[case::url_string_before_broken_separator(
    concat!(
        "const URL: &str = \"https://example.org\";\n",
        "use crate::{error\n    ::Result as Boundary};\n",
        "const MARKER: &str = \"marker\";\n",
    ),
    false
)]
#[case::domain_error_path("use crate::roadmap::error::{RoadmapError, RoadmapResult};\n", true)]
#[case::nested_domain_error_path(
    "use crate::{roadmap::error::RoadmapError, roadmap::RoadmapDocument};\n",
    true
)]
#[case::nested_error_group("use crate::{roadmap::{error::RoadmapError}};\n", true)]
#[case::nested_renamed_error(
    "use crate::{roadmap::RoadmapDocument, roadmap::{error as nested}};\n",
    true
)]
#[case::longer_boundary_name("pub struct MapspliceErrorKind;\n", true)]
#[case::longer_export_name("pub struct ExportErrors;\n", true)]
#[case::unrelated_error_module("mod errors { pub struct Marker; }\n", true)]
fn a_domain_source_naming_a_boundary_error_has_the_expected_verdict(
    #[case] source: &str,
    #[case] should_accept: bool,
) -> TestResult {
    if should_accept {
        assert_accepted("error.rs", source)
    } else {
        assert_rejected("error.rs", source)
    }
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
