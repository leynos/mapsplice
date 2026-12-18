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
///
/// `file` may name a nested path such as `ops/mod.rs`; the checker derives a
/// source's module depth from its place under `src/roadmap`, so the parent
/// directory has to exist for the depth cases to mean anything.
fn write_source(handle: &Dir, file: &str, source: &str) -> TestResult {
    if let Some((parent, _)) = file.rsplit_once('/') {
        handle
            .create_dir_all(format!("src/roadmap/{parent}"))
            .map_err(|error| format!("create src/roadmap/{parent}: {error}"))?;
    }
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
/// Whether stderr reports a finding for `file` as `file:<line>`.
///
/// The checker prints each finding as `<path>:<line>`. An open or read failure
/// prints `cannot read <path>: <reason>`, which has no digit after the colon,
/// so a bare file-name match would count a crashed scan as a rejection.
fn names_finding(stderr: &str, file: &str) -> bool {
    // The checker prints the source's full path, so the finding ends with
    // `<file>:<line>`; matching the suffix accepts the absolute path while
    // rejecting a bare `cannot read <path>: <reason>` line.
    let suffix = format!("{file}:");
    stderr.lines().any(|line| {
        let mut rest = line;
        while let Some((_, after)) = rest.split_once(&suffix) {
            if after.starts_with(|c: char| c.is_ascii_digit()) {
                return true;
            }
            rest = after;
        }
        false
    })
}

/// The property module needs the verdict rather than an assertion, because its
/// expected outcome is itself generated.
fn purity_verdict(file: &str, source: &str) -> TestResult<bool> {
    let tree = tree_with(file, source)?;
    let output = run_purity_check(&tree.root)?;
    if output.status.success() {
        return Ok(true);
    }
    // A non-zero exit is only a rejection when the checker names the file it
    // rejected. A crashed `rg`, a missing `perl`, or the anti-vacuity guard also
    // exit non-zero, and counting those as rejections would let a property pass
    // against a checker that never actually inspected the source.
    let stderr = String::from_utf8_lossy(&output.stderr);
    if names_finding(&stderr, file) {
        Ok(false)
    } else {
        Err(format!(
            "the purity checker failed without a finding for {file}; stderr was {stderr:?}"
        )
        .into())
    }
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
    if !names_finding(&stderr, file) {
        return Err(format!(
            "rejection must report a finding for {file} as `{file}:<line>`; stderr was {stderr:?}"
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

#[path = "domain_purity/error_ownership.rs"]
mod error_ownership;
#[path = "domain_purity/masking.rs"]
mod masking;
#[path = "domain_purity/qualified_paths.rs"]
mod qualified_paths;
#[path = "domain_purity/source_shapes.rs"]
mod source_shapes;
