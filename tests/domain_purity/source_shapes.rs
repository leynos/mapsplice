//! Source-shape cases for the domain-purity gate.
//!
//! Each test materializes one roadmap source and asserts the checker's verdict,
//! so the gate's patterns are exercised as the gate itself runs them rather
//! than as an isolated regex. The module is separate only to keep
//! `tests/domain_purity.rs` within the repository's file-size limit; the shared
//! tree and assertion helpers stay in the parent module.

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use rstest::rstest;
use tempfile::TempDir;

use super::{
    TestResult,
    assert_accepted,
    assert_rejected,
    manifest_dir,
    run_purity_check,
    tree_with_production_plus,
    utf8,
};

/// One source-shape scenario: a source and whether the gate must accept it.
struct ShapeCase {
    /// The scenario name used in assertion diagnostics.
    name: &'static str,
    /// The source written to the roadmap file.
    source: &'static str,
    /// Whether the gate must accept the source.
    should_accept: bool,
}

/// Import, environment, and build-time shapes have the expected verdict.
#[rstest]
#[case::bare_filesystem(ShapeCase {
    name: "bare filesystem import",
    source: "use std::fs;\n",
    should_accept: false,
})]
#[case::aliased_infrastructure(ShapeCase {
    name: "aliased infrastructure import",
    source: "use std::{fs as files};\n",
    should_accept: false,
})]
#[case::bare_grouped(ShapeCase {
    name: "bare grouped import",
    source: "use std::{fs};\n",
    should_accept: false,
})]
#[case::grouped_with_sibling(ShapeCase {
    name: "grouped import with a sibling",
    source: "use std::{path, fs};\n",
    should_accept: false,
})]
#[case::multiple_aliases(ShapeCase {
    name: "two aliased infrastructure imports",
    source: "use std::{io as stream, process as proc};\n",
    should_accept: false,
})]
#[case::pub_use_environment(ShapeCase {
    name: "re-exported environment module",
    source: "pub use std::env;\n",
    should_accept: false,
})]
#[case::nested_brace(ShapeCase {
    name: "nested brace group hiding fs",
    source: concat!(
        "use std::{fmt::{self, Display}, fs as files};\n",
        "\n",
        "pub fn render(text: &str) -> Result<String, fmt::Error> {\n",
        "    let _ = files::read(\"AGENTS.md\");\n",
        "    Ok(text.into())\n",
        "}\n",
    ),
    should_accept: false,
})]
#[case::deeper_nesting(ShapeCase {
    name: "deeper nested brace group",
    source: "use std::{fmt::{self::{a, b}, D}, net};\n",
    should_accept: false,
})]
#[case::nested_infrastructure_root(ShapeCase {
    name: "nested group rooted at infrastructure",
    source: "use std::{fmt::Debug, fs::{self, File}};\n",
    should_accept: false,
})]
#[case::multi_line_import(ShapeCase {
    name: "import that spans lines",
    source: concat!(
        "use std::{\n",
        "    fmt::{self, Display},\n",
        "    fs as files,\n",
        "};\n",
        "\n",
        "pub fn render(text: &str) -> Result<String, fmt::Error> {\n",
        "    Ok(text.into())\n",
        "}\n",
    ),
    should_accept: false,
})]
#[case::crate_rooted(ShapeCase {
    name: "crate-rooted filesystem path",
    source: "use crate::fs;\n",
    should_accept: false,
})]
#[case::build_environment_macro(ShapeCase {
    name: "build environment macro",
    source: "const KERNEL: &str = env!(\"CARGO_MANIFEST_DIR\");\n",
    should_accept: false,
})]
#[case::environment_call(ShapeCase {
    name: "environment call",
    source: "fn f() { let _ = std::env::args(); }\n",
    should_accept: false,
})]
#[case::current_dir_call(ShapeCase {
    name: "current directory call",
    source: "fn f() { let _ = current_dir(); }\n",
    should_accept: false,
})]
#[case::build_time_file(ShapeCase {
    name: "build-time file read",
    source: "const AGENTS: &str = include_str!(\"AGENTS.md\");\n",
    should_accept: false,
})]
#[case::grouped_collections(ShapeCase {
    name: "grouped non-infrastructure import",
    source: "use std::{collections::HashMap};\n",
    should_accept: true,
})]
#[case::near_miss_module(ShapeCase {
    name: "near-miss module name",
    source: "use crate::roadmap::{fs_helpers};\n",
    should_accept: true,
})]
#[case::import_self(ShapeCase {
    name: "grouped self with Display",
    source: "use std::fmt::{self, Display};\n",
    should_accept: true,
})]
#[case::multi_line_non_infrastructure(ShapeCase {
    name: "multi-line non-infrastructure import",
    source: concat!(
        "use std::{\n",
        "    fmt::{self, Display},\n",
        "    collections::HashMap,\n",
        "};\n",
    ),
    should_accept: true,
})]
fn a_source_shape_has_the_expected_verdict(#[case] case: ShapeCase) -> TestResult {
    let verdict = if case.should_accept {
        assert_accepted("render.rs", case.source)
    } else {
        assert_rejected("render.rs", case.source)
    };
    verdict.map_err(|error| format!("{}: {error}", case.name).into())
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
fn the_checkout_location_does_not_change_a_super_verdict() -> TestResult {
    // A checkout whose own path contains `src/roadmap/` once made the depth
    // search find the ancestor's `src/roadmap/` rather than the scanned one,
    // so `anchor.rs` was treated as five levels deep and a `super::super`
    // import that reaches the crate root was accepted. The depth must come
    // from the source's place under the domain directory alone.
    let outer = TempDir::new().map_err(|error| format!("create scratch: {error}"))?;
    let outer_root = utf8(outer.path())?.to_path_buf();
    let root = outer_root.join("src/roadmap/worktree");
    let handle = Dir::open_ambient_dir(&outer_root, ambient_authority())
        .map_err(|error| format!("open scratch {outer_root}: {error}"))?;
    handle
        .create_dir_all("src/roadmap/worktree/src/roadmap")
        .map_err(|error| format!("create nested domain: {error}"))?;
    handle
        .write(
            "src/roadmap/worktree/src/roadmap/anchor.rs",
            "use super::super::error::Result;\n",
        )
        .map_err(|error| format!("write anchor.rs: {error}"))?;

    let output = run_purity_check(&root)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err(
            "`super::super` reaches the crate root from anchor.rs, so the checkout path must not \
             change that verdict"
                .into(),
        );
    }
    if !stderr.contains("anchor.rs:1") {
        return Err(format!("the finding must name anchor.rs:1; stderr was {stderr:?}").into());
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

/// Set one roadmap source's Unix permission bits through a capability handle.
///
/// The repository mandates `cap_std` over `std::fs`, and the Whitaker suite
/// rejects an ambient `std::fs` call from test code, so the handle is opened
/// over the tree root and the mode applied to the path relative to it.
fn set_source_mode(root: &Utf8Path, relative: &str, mode: u32) -> TestResult {
    use cap_std::fs_utf8::PermissionsExt;
    let handle = Dir::open_ambient_dir(root, ambient_authority())
        .map_err(|error| format!("open scratch {root}: {error}"))?;
    let permissions = cap_std::fs_utf8::Permissions::from_mode(mode);
    handle
        .set_permissions(relative, permissions)
        .map_err(|error| format!("chmod {relative}: {error}").into())
}

/// Open a source for reading through the tree's capability handle.
fn open_source(root: &Utf8Path, relative: &str) -> std::io::Result<cap_std::fs_utf8::File> {
    Dir::open_ambient_dir(root, ambient_authority())?.open(relative)
}

#[test]
fn an_unreadable_source_fails_the_scan_rather_than_passing_it() -> TestResult {
    use cap_std::fs_utf8::PermissionsExt;
    // A source that lists but cannot be read must not reach the masker as an
    // empty file: that would scan clean and report success for a file the gate
    // never inspected.
    let tree = tree_with_production_plus("locked.rs", "use crate::error::Result;\n")?;
    let relative = "src/roadmap/locked.rs";
    // Open before removing access. On some platforms a restore by reopening the
    // path would fail while the file is mode `000`, so the mode is restored
    // through this handle, which was opened while the file was still readable.
    let handle =
        open_source(&tree.root, relative).map_err(|error| format!("open {relative}: {error}"))?;
    set_source_mode(&tree.root, relative, 0o000)?;
    let readable = open_source(&tree.root, relative).is_ok();
    let scanned = run_purity_check(&tree.root);
    // Restore read permission through the already-open handle, whatever the run
    // did, so a failure below still leaves a tree the harness can clean up.
    handle
        .set_permissions(cap_std::fs_utf8::Permissions::from_mode(0o644))
        .map_err(|error| format!("restore {relative}: {error}"))?;
    let output = scanned?;

    // A privileged runner (root, or a user holding CAP_DAC_OVERRIDE) reads the
    // file anyway, so the precondition this case needs does not hold. That is a
    // skip, not evidence that the gate passed.
    if readable {
        return Ok(());
    }
    if output.status.success() {
        return Err("an unreadable source must fail the scan, not pass it".into());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.contains("locked.rs") {
        return Err(format!(
            "the scan failure must name the unreadable source; stderr was {stderr:?}"
        )
        .into());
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
    // The prerequisite list is other issues' to change, so match the target
    // line and its prerequisites rather than a fixed ordering.
    let lint_line = makefile
        .lines()
        .find(|line| line.starts_with("lint:"))
        .ok_or("the Makefile must define a `lint` target")?;
    if !lint_line
        .split_whitespace()
        .any(|word| word == "check-domain-purity")
    {
        return Err(format!(
            "the domain-purity gate must be a prerequisite of `make lint`; lint was {lint_line:?}"
        )
        .into());
    }
    let purity_line = makefile
        .lines()
        .find(|line| line.starts_with("check-domain-purity:"))
        .ok_or("the Makefile must define a `check-domain-purity` target")?;
    if !purity_line
        .split_whitespace()
        .any(|word| word == "check-ripgrep")
    {
        return Err(format!(
            "the domain-purity gate must require ripgrep; target was {purity_line:?}"
        )
        .into());
    }
    Ok(())
}
