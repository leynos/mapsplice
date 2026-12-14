//! Contract tests for `scripts/check-domain-purity.sh`.
//!
//! The gate keeps the roadmap domain free of infrastructure, so the check that
//! keeps that true needs its own evidence. Each case materializes a small tree
//! with one roadmap source and asserts the checker's exit status, because a
//! gate that never fails is not a gate: the whole reason this script exists is
//! that `env!("CARGO_MANIFEST_DIR")` once reached the domain and nothing
//! deterministic noticed.
//!
//! Failures are reported as `Err` rather than by panicking, because
//! `clippy::panic_in_result_fn` is denied across the workspace.
//!
//! The exemption for test files is asserted too, from both sides: a test file
//! naming `std::process` must be tolerated, and a production file naming it
//! must not be. Without the second case the first would pass for the wrong
//! reason.

#![cfg(unix)]

#[path = "domain_purity/properties.rs"]
mod properties;

use std::{error::Error, process::Command};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use tempfile::TempDir;

/// Test-local result alias, matching the surrounding integration tests.
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The repository root, derived from the manifest directory.
fn manifest_dir() -> Utf8PathBuf { Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR")) }

/// Reinterpret a temporary-directory path as UTF-8.
fn utf8(path: &std::path::Path) -> TestResult<&Utf8Path> {
    Utf8Path::from_path(path).ok_or_else(|| "temporary directory path should be UTF-8".into())
}

/// A scratch domain tree, kept alive for the length of one test.
struct Tree {
    _directory: TempDir,
    root: Utf8PathBuf,
}

/// Create a tree holding one roadmap source named `file`.
fn tree_with(file: &str, source: &str) -> TestResult<Tree> {
    let directory = TempDir::new().map_err(|error| format!("create scratch: {error}"))?;
    let root = utf8(directory.path())?.to_path_buf();
    let handle = Dir::open_ambient_dir(&root, ambient_authority())
        .map_err(|error| format!("open scratch {root}: {error}"))?;
    handle
        .create_dir_all("src/roadmap")
        .map_err(|error| format!("create src/roadmap: {error}"))?;
    write_source(&handle, file, source)?;
    Ok(Tree {
        _directory: directory,
        root,
    })
}

/// Write one roadmap source into an open tree.
fn write_source(handle: &Dir, file: &str, source: &str) -> TestResult {
    handle
        .write(format!("src/roadmap/{file}"), source)
        .map_err(|error| format!("write {file}: {error}").into())
}

/// The smallest production source: present, and reaching nothing.
const CLEAN_PRODUCTION: &str = "pub fn identity(text: &str) -> &str { text }\n";

/// Create a tree holding `CLEAN_PRODUCTION` plus one named file.
///
/// The extra file is not decoration. The checker refuses a domain tree whose
/// production-file count is zero, so a tree holding only a test file would be
/// rejected by the anti-vacuity guard rather than by the rule under test, and
/// an exemption case written that way would pass for the wrong reason.
fn tree_with_production_plus(file: &str, source: &str) -> TestResult<Tree> {
    let tree = tree_with("clean.rs", CLEAN_PRODUCTION)?;
    let handle = Dir::open_ambient_dir(&tree.root, ambient_authority())
        .map_err(|error| format!("open scratch {}: {error}", tree.root))?;
    write_source(&handle, file, source)?;
    Ok(tree)
}

/// Run the domain-purity checker against a scratch tree.
///
/// `RG` is cleared so the script resolves ripgrep from `PATH` rather than
/// inheriting an override from the developer's shell.
fn run_purity_check(root: &Utf8Path) -> TestResult<std::process::Output> {
    Command::new(manifest_dir().join("scripts/check-domain-purity.sh"))
        .arg(root)
        .env_remove("RG")
        .output()
        .map_err(|error| format!("execute check-domain-purity.sh: {error}").into())
}

/// Whether the checker accepts a scratch tree holding one named file.
///
/// The property module needs the verdict rather than an assertion, because its
/// expected outcome is itself generated.
fn purity_verdict(file: &str, source: &str) -> TestResult<bool> {
    let tree = tree_with(file, source)?;
    let output = run_purity_check(&tree.root)?;
    Ok(output.status.success())
}

/// Assert the checker rejects a domain source, naming the file it rejected.
fn assert_rejected(file: &str, source: &str) -> TestResult {
    let tree = tree_with(file, source)?;
    let output = run_purity_check(&tree.root)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err(format!(
            "a domain source naming infrastructure must be rejected, but the checker passed; \
             source was {source:?}"
        )
        .into());
    }
    if !stderr.contains(file) {
        return Err(format!(
            "rejection must name the offending file {file}; stderr was {stderr:?}"
        )
        .into());
    }
    Ok(())
}

/// Assert the checker accepts a domain source.
fn assert_accepted(file: &str, source: &str) -> TestResult {
    let tree = tree_with(file, source)?;
    let output = run_purity_check(&tree.root)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "a domain source reaching no infrastructure must be accepted; source was {source:?}, \
             stderr was {stderr:?}"
        )
        .into());
    }
    Ok(())
}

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
