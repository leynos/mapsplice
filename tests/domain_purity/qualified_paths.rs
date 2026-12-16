//! Cases for qualified boundary paths and unusual checkout locations.
//!
//! The classifier in `scripts/purity_paths.pm` reports a boundary type named in
//! place (`super::error::Result`) as the import form is reported, and the gate
//! passes module paths to Perl as arguments so a checkout directory containing
//! `}` no longer aborts the masker. Each case runs the real gate over a
//! materialized tree, so a verdict comes from the same script `make lint` runs.
//!
//! The module is separate only to keep `tests/domain_purity/source_shapes.rs`
//! within the repository's file-size limit; the shared tree and assertion
//! helpers stay in the parent module.

use cap_std::{ambient_authority, fs_utf8::Dir};
use tempfile::TempDir;

use super::{TestResult, assert_accepted, run_purity_check, tree_with, utf8};

#[test]
fn a_qualified_boundary_path_outside_a_use_is_rejected() -> TestResult {
    // A boundary type named in place, not imported: `super::error::Result` in
    // `src/roadmap/mod.rs` names the crate-root error module through one
    // `super`, so it is the same reach as the import form and must fail.
    let tree = tree_with("mod.rs", "fn f() -> super::error::Result<()> { Ok(()) }\n")?;
    let output = run_purity_check(&tree.root)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err("a qualified `super::error` path must be rejected".into());
    }
    if !stderr.contains("mod.rs:1") {
        return Err(format!("the finding must name mod.rs:1; stderr was {stderr:?}").into());
    }
    Ok(())
}

#[test]
fn rust_whitespace_between_super_and_separator_is_still_a_boundary() -> TestResult {
    // Rust token-separating whitespace, here U+200E, may sit between `super`
    // and `::`. The qualified-path classifier must resolve it as the same
    // path, and must not read `my_super::` as `super::`.
    for source in [
        "fn f() -> super\u{200e}::error::Result<()> { Ok(()) }\n",
        "fn f() -> \u{200e}super::error::Result<()> { Ok(()) }\n",
        "fn f() -> my_super::error::Result { todo!() }\n",
    ] {
        let tree = tree_with("mod.rs", source)?;
        let output = run_purity_check(&tree.root)?;
        let rejected = !output.status.success();
        // The first two are boundary paths; `my_super::` is not the keyword.
        let should_reject = !source.contains("my_super");
        if rejected != should_reject {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "{source:?}: expected rejected={should_reject}, stderr was {stderr:?}"
            )
            .into());
        }
    }
    Ok(())
}

#[test]
fn a_qualified_path_inside_the_domain_is_accepted() -> TestResult {
    // The same spelling in a deeper file names the roadmap module, not the
    // crate root, so it is an ordinary domain path; without this case the one
    // above could pass by rejecting every `super::` path.
    assert_accepted(
        "ops/lookup.rs",
        "fn f() -> super::error::RoadmapError { todo!() }\n",
    )
}

#[test]
fn a_checkout_path_with_a_brace_is_still_scanned() -> TestResult {
    // The module paths reach Perl through @ARGV rather than being interpolated
    // into a `q{...}` string, so a checkout directory containing `}` no longer
    // aborts the masker before any source is read. The gate must reject the
    // same boundary import it always does from such a path.
    let outer = TempDir::new().map_err(|error| format!("create scratch: {error}"))?;
    let outer_root = utf8(outer.path())?.to_path_buf();
    let root = outer_root.join("mapsp}lice");
    let handle = Dir::open_ambient_dir(&outer_root, ambient_authority())
        .map_err(|error| format!("open scratch {outer_root}: {error}"))?;
    handle
        .create_dir_all("mapsp}lice/src/roadmap")
        .map_err(|error| format!("create braced domain: {error}"))?;
    handle
        .write(
            "mapsp}lice/src/roadmap/bad.rs",
            "use crate::error::Result;\n",
        )
        .map_err(|error| format!("write bad.rs: {error}"))?;
    handle
        .write("mapsp}lice/src/roadmap/clean.rs", "pub fn a() {}\n")
        .map_err(|error| format!("write clean.rs: {error}"))?;

    let output = run_purity_check(&root)?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        return Err("a boundary import must be rejected from a brace-containing path".into());
    }
    if !stderr.contains("bad.rs:1") {
        return Err(format!("the finding must name bad.rs:1; stderr was {stderr:?}").into());
    }
    Ok(())
}
