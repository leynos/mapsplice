//! Shared fixtures for the Verus harness contract tests.
//!
//! The fake `prover-tools` runner serves the captured diagnostics under
//! `tests/data/verus_output/`, so the Make targets are driven by the output
//! the pinned release actually produces rather than by a handwritten banner.
//! The runner is launched through `bash`, never executed directly: a file that
//! another thread still holds open for writing fails with `ETXTBSY` when it is
//! executed, and the interpreter route removes that race.

use std::{
    error::Error,
    process::{Command, Output},
};

use camino::{Utf8Path, Utf8PathBuf};
use cap_std::{
    ambient_authority,
    fs::{Permissions, PermissionsExt},
    fs_utf8::Dir,
};
use tempfile::TempDir;

/// Test-local result alias, matching the surrounding integration tests.
pub type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// The repository root, derived from the manifest directory.
#[must_use]
pub fn manifest_dir() -> Utf8PathBuf { Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR")) }

/// Reinterpret a temporary-directory path as UTF-8.
///
/// # Errors
///
/// Returns an error when the path is not valid UTF-8.
pub fn utf8(path: &std::path::Path) -> TestResult<&Utf8Path> {
    Utf8Path::from_path(path).ok_or_else(|| "temporary directory path should be UTF-8".into())
}

/// Open a directory as a capability-scoped handle.
///
/// # Errors
///
/// Returns an error when the directory cannot be opened.
pub fn open_dir(dir: &Utf8Path) -> TestResult<Dir> {
    Dir::open_ambient_dir(dir, ambient_authority())
        .map_err(|error| format!("open directory {dir}: {error}").into())
}

/// Read a fixture shipped beside the tests.
///
/// # Errors
///
/// Returns an error when the fixture is absent or unreadable.
pub fn fixture_text(name: &str, extension: &str) -> TestResult<String> {
    let path = format!("tests/data/verification_ledger/{name}.{extension}");
    let root = manifest_dir();
    open_dir(&root)?
        .read_to_string(&path)
        .map_err(|error| format!("read verification-ledger fixture {path}: {error}").into())
}

/// Read a repository file through a capability-scoped handle.
///
/// The workspace denies `std::fs` access that bypasses the capability policy,
/// so contract tests read the files they assert against the same way the rest
/// of the suite does. `path` is relative to the repository root.
///
/// # Errors
///
/// Returns an error when the file is absent or unreadable.
pub fn read_repo_file(path: &str) -> TestResult<String> {
    open_dir(&manifest_dir())?
        .read_to_string(path)
        .map_err(|error| format!("read {path}: {error}").into())
}

/// Path to the verification-ledger checker under test.
#[must_use]
pub fn ledger_script_path() -> Utf8PathBuf {
    manifest_dir().join("scripts/check-verification-ledger.sh")
}

/// Run the ledger checker against a scratch tree and capture its output.
///
/// `RG` is cleared so the script resolves ripgrep from `PATH` rather than
/// inheriting an override from the developer's shell.
///
/// # Errors
///
/// Returns an error when the script cannot be executed.
pub fn run_ledger_check(directory: &Utf8Path) -> TestResult<Output> {
    Command::new(ledger_script_path())
        .arg(directory)
        .env_remove("RG")
        .output()
        .map_err(|error| format!("execute check-verification-ledger.sh: {error}").into())
}

/// A fake `prover-tools` runner plus the log it writes.
pub struct FakeProverTools {
    /// Kept alive so the runner script outlives the test.
    _directory: TempDir,
    /// The runner script path.
    path: Utf8PathBuf,
    /// The NUL-separated invocation log.
    log_path: Utf8PathBuf,
    /// Wrapper that pairs captured fixtures with the captured module totals.
    gate_path: Utf8PathBuf,
    /// Root holding the captured module totals and proof files.
    captured_root: Utf8PathBuf,
    /// The fixture-selection mode.
    mode: &'static str,
}

impl FakeProverTools {
    /// Return the raw invocation log.
    ///
    /// # Errors
    ///
    /// Returns an error when the log cannot be read.
    pub fn log(&self) -> TestResult<String> {
        let root = self
            .path
            .parent()
            .ok_or("fake prover-tools path has no parent")?;
        open_dir(root)?
            .read_to_string("prover-tools.log")
            .map_err(|error| format!("read fake prover-tools log: {error}").into())
    }

    /// Return the invocations as NUL-separated argument vectors.
    ///
    /// # Errors
    ///
    /// Returns an error when the log cannot be read.
    pub fn invocations(&self) -> TestResult<Vec<Vec<String>>> {
        Ok(self
            .log()?
            .split("\0\0")
            .filter(|record| !record.is_empty())
            .map(|record| record.split('\0').map(str::to_owned).collect())
            .collect())
    }

    /// Build a `make` invocation of `target` against this fake runner.
    #[must_use]
    pub fn make(&self, target: &str) -> Command {
        let mut command = Command::new("make");
        command
            .arg("--no-print-directory")
            .arg(target)
            .current_dir(manifest_dir())
            .env("PROVER_TOOLS", format!("bash {}", self.path))
            .env("FAKE_PROVER_TOOLS_LOG", &self.log_path)
            .env("FAKE_PROVER_TOOLS_MODE", self.mode)
            .env(
                "FAKE_PROVER_TOOLS_FIXTURES",
                manifest_dir().join("tests/data/verus_output"),
            )
            .env("VERIFICATION_GATE", format!("bash {}", self.gate_path))
            .env(
                "FAKE_GATE_SCRIPT",
                manifest_dir().join("scripts/verification_gate.py"),
            )
            .env("FAKE_CAPTURED_ROOT", &self.captured_root)
            .env_remove("MAKEFLAGS")
            .env_remove("MFLAGS")
            .env_remove("MAKELEVEL");
        command
    }
}

/// The fake runner's script.
///
/// `FAKE_PROVER_TOOLS_MODE` and the proof file select one captured fixture:
///
/// - `faithful`: verify the library and reject the smoke proof.
/// - `accepted`: serve a clean verification for the smoke invocation.
/// - `compiler_error`: serve the type-error fixture.
/// - `unsupported_feature`: serve the unsupported-feature fixture.
/// - `empty_proof_set`: serve the empty-proof fixture.
/// - `startup_failure`: serve the missing-install fixture.
/// - `unexpected_rejection`: serve the guard-drop rejection to the smoke target.
const FAKE_PROVER_TOOLS: &str = r#"#!/usr/bin/env bash
set -euo pipefail
log="${FAKE_PROVER_TOOLS_LOG:?}"
printf '%s\0' "VERUS_Z3_PATH=${VERUS_Z3_PATH:-}" "$@" >> "$log"
printf '\0' >> "$log"
proof=''
expects_file=false
for argument in "$@"; do
    if [[ "$expects_file" == true ]]; then
        proof=$argument
        expects_file=false
    elif [[ "$argument" == "--proof-file" ]]; then
        expects_file=true
    fi
done
mode="${FAKE_PROVER_TOOLS_MODE:?}"
fixtures="${FAKE_PROVER_TOOLS_FIXTURES:?}"
case "$mode:$proof" in
    faithful:verus/lib.rs) fixture=verified_clean.txt; code=0 ;;
    faithful:verus/smoke.rs) fixture=smoke_rejected.txt; code=1 ;;
    accepted:verus/smoke.rs) fixture=verified_clean.txt; code=0 ;;
    compiler_error:verus/smoke.rs) fixture=type_error.txt; code=1 ;;
    unsupported_feature:verus/smoke.rs) fixture=unsupported_feature.txt; code=1 ;;
    empty_proof_set:verus/smoke.rs|empty_proof_set:verus/lib.rs) fixture=empty_proof.txt; code=0 ;;
    startup_failure:verus/smoke.rs|startup_failure:verus/lib.rs) fixture=missing_install.txt; code=1 ;;
    unexpected_rejection:verus/smoke.rs|unexpected_rejection:verus/lib.rs)
        fixture=guard_drop_rejected.txt; code=1 ;;
    *)
        echo "fake prover-tools: unhandled mode $mode for $proof" >&2
        exit 3
        ;;
esac
cat "$fixtures/$fixture"
exit "$code"
"#;

/// Wrapper that pairs captured fixtures with their captured module totals.
///
/// The fixtures under `tests/data/verus_output/` were captured when
/// `verus/lib.rs` accounted for an older number of verified items. The wrapper
/// injects the staged root as `--repo-root` so the classifier reads
/// `captured_modules.toml` rather than the live manifest.
const FAKE_VERIFICATION_GATE: &str = r#"#!/usr/bin/env bash
set -euo pipefail
gate="${FAKE_GATE_SCRIPT:?}"
root="${FAKE_CAPTURED_ROOT:?}"
subcommand="${1:?}"
shift
exec python3 -I "$gate" "$subcommand" --repo-root "$root" "$@"
"#;

/// Stage the captured module totals beside the proof files for the harness.
///
/// # Errors
///
/// Returns an error when the scratch tree cannot be populated.
fn stage_captured_root(directory: &Utf8Path) -> TestResult<Utf8PathBuf> {
    let handle = open_dir(directory)?;
    handle.create_dir_all("captured/verus")?;
    for (destination, source) in [
        ("captured/verus/lib.rs", "verus/lib.rs"),
        ("captured/verus/smoke.rs", "verus/smoke.rs"),
        (
            "captured/verus/obligations.toml",
            "tests/data/verus_output/captured_modules.toml",
        ),
    ] {
        handle
            .write(destination, read_repo_file(source)?)
            .map_err(|error| format!("write captured {destination}: {error}"))?;
    }
    Ok(directory.join("captured"))
}

/// Create a fake `prover-tools` runner that serves the captured fixtures.
///
/// # Errors
///
/// Returns an error when the scratch directory cannot be populated.
pub fn fake_prover_tools(mode: &'static str) -> TestResult<FakeProverTools> {
    let directory = TempDir::new().map_err(|error| format!("create scratch: {error}"))?;
    let root = utf8(directory.path())?;
    let handle = open_dir(root)?;
    let path = root.join("prover-tools");
    let log_path = root.join("prover-tools.log");
    let gate_path = root.join("verification-gate");
    handle
        .write("prover-tools", FAKE_PROVER_TOOLS)
        .map_err(|error| format!("write fake prover-tools runner: {error}"))?;
    handle
        .set_permissions("prover-tools", Permissions::from_mode(0o755))
        .map_err(|error| format!("make fake prover-tools runner executable: {error}"))?;
    handle
        .write("verification-gate", FAKE_VERIFICATION_GATE)
        .map_err(|error| format!("write fake verification gate: {error}"))?;
    handle
        .set_permissions("verification-gate", Permissions::from_mode(0o755))
        .map_err(|error| format!("make fake verification gate executable: {error}"))?;
    let captured_root = stage_captured_root(root)?;
    Ok(FakeProverTools {
        _directory: directory,
        path,
        log_path,
        gate_path,
        captured_root,
        mode,
    })
}
