//! Contract tests for the Makefile's Verus targets.
//!
//! `make verus` and `make verus-selftest` run on an installed verifier and
//! must not install one: continuous integration installs through the shared
//! action, and a second install would be a second, unaudited source. Both
//! targets route the run through `scripts/verification_gate.py classify`, and
//! the fake runner serves the captured diagnostics under
//! `tests/data/verus_output/`. Each case therefore asserts the cause the
//! classifier attributes, not merely that `make` failed.
//!
//! The fake runner is launched through `bash` and logs NUL-separated argv, so
//! a file still open for writing cannot fail the run with `ETXTBSY`, and the
//! tests assert exact invocation counts rather than substring presence.
//!
//! Failures are reported as `Err` rather than by panicking, because
//! `clippy::panic_in_result_fn` is denied across the workspace.

use std::process::{Command, Output};

use rstest::rstest;

use crate::prover_harness::{TestResult, fake_prover_tools, manifest_dir, read_repo_file};

/// One observed invocation of the fake runner.
type Invocation = Vec<String>;

/// Return an error when `condition` does not hold.
fn require(condition: bool, reason: String) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(reason.into())
    }
}

/// Run `make <target>` against a fake runner and return its output and log.
fn run_make(target: &str, mode: &'static str) -> TestResult<(Output, Vec<Invocation>)> {
    let runner = fake_prover_tools(mode)?;
    let output = runner
        .make(target)
        .output()
        .map_err(|error| format!("run make {target}: {error}"))?;
    let invocations = runner.invocations()?;
    for invocation in &invocations {
        assert_no_install(invocation, target)?;
        assert_solver(invocation, target)?;
    }
    Ok((output, invocations))
}

/// Assert one invocation asked for no install and names the solver.
fn assert_no_install(invocation: &Invocation, target: &str) -> TestResult {
    require(
        !invocation.iter().any(|argument| argument == "install"),
        format!("{target} must not install a prover; argv was {invocation:?}"),
    )
}

/// Assert one invocation received the configured solver.
fn assert_solver(invocation: &Invocation, target: &str) -> TestResult {
    let solver = invocation.first().map_or_default(String::as_str);
    require(
        solver.starts_with("VERUS_Z3_PATH=") && solver.ends_with("/.verus/z3/z3"),
        format!("{target} must point Verus at the installed Z3; argv was {invocation:?}"),
    )
}

/// Assert the invocation names `proof_file` and carries the pinned runner flags.
fn assert_proof(invocation: &Invocation, proof_file: &str, target: &str) -> TestResult {
    let expected = ["verus", "run", "--repo-root", ".", "--no-install-missing"];
    let start = invocation
        .iter()
        .position(|argument| argument == "verus")
        .ok_or_else(|| format!("{target} did not invoke the runner; argv was {invocation:?}"))?;
    let body = invocation
        .get(start..)
        .ok_or_else(|| format!("{target} did not invoke the runner; argv was {invocation:?}"))?;
    require(
        body.starts_with(&expected.map(str::to_owned)),
        format!("{target} must run through the pinned runner; argv was {invocation:?}"),
    )?;
    let expected_tail = ["--proof-file".to_owned(), proof_file.to_owned()];
    require(
        body.ends_with(&expected_tail),
        format!("{target} must run {proof_file}; argv was {invocation:?}"),
    )
}

#[test]
fn make_verus_runs_the_library_proof_without_installing() -> TestResult {
    let (output, invocations) = run_make("verus", "faithful")?;
    require(
        output.status.success(),
        format!(
            "make verus should succeed, exited {}; stderr was {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    require(
        invocations.len() == 1,
        format!("make verus must invoke the runner once; observed {invocations:?}"),
    )?;
    let invocation = invocations
        .first()
        .ok_or("make verus must invoke the runner once")?;
    assert_proof(invocation, "verus/lib.rs", "verus")
}

#[rstest]
#[case::faithful_rejection("faithful", true, "")]
#[case::forged_success("accepted", false, "unexpected_acceptance")]
#[case::compiler_error("compiler_error", false, "compiler_error")]
#[case::unsupported_feature("unsupported_feature", false, "unsupported_feature")]
#[case::empty_proof_set("empty_proof_set", false, "empty_proof_set")]
#[case::startup_failure("startup_failure", false, "startup_failure")]
#[case::wrong_obligation("unexpected_rejection", false, "unexpected_rejection")]
fn make_verus_selftest_accepts_only_an_attributed_rejection(
    #[case] mode: &'static str,
    #[case] should_succeed: bool,
    #[case] expected_outcome: &'static str,
) -> TestResult {
    let (output, invocations) = run_make("verus-selftest", mode)?;
    require(
        output.status.success() == should_succeed,
        format!(
            "mode {mode:?} should {}; exited {}; stderr was {}",
            if should_succeed { "pass" } else { "fail" },
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ),
    )?;
    require(
        invocations.len() == 1,
        format!("make verus-selftest must invoke the runner once; observed {invocations:?}"),
    )?;
    let invocation = invocations
        .first()
        .ok_or("make verus-selftest must invoke the runner once")?;
    assert_proof(invocation, "verus/smoke.rs", "verus-selftest")?;
    if !expected_outcome.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        require(
            stderr.contains(&format!("verification outcome: {expected_outcome}")),
            format!("mode {mode:?} should classify as {expected_outcome}; stderr was {stderr}"),
        )?;
    }
    Ok(())
}

#[test]
fn make_verus_rejects_an_empty_proof_set() -> TestResult {
    let (output, invocations) = run_make("verus", "empty_proof_set")?;
    require(
        !output.status.success(),
        "an empty proof set must not pass as a successful verification".to_owned(),
    )?;
    require(
        invocations.len() == 1,
        format!("make verus must invoke the runner once; observed {invocations:?}"),
    )?;
    require(
        String::from_utf8_lossy(&output.stderr).contains("verification outcome: empty_proof_set"),
        "an empty proof set must be named".to_owned(),
    )
}

#[test]
fn make_verus_rejects_a_startup_failure() -> TestResult {
    let (output, _invocations) = run_make("verus", "startup_failure")?;
    require(
        !output.status.success(),
        "a runner that produced no summary must not pass".to_owned(),
    )?;
    require(
        String::from_utf8_lossy(&output.stderr).contains("verification outcome: startup_failure"),
        "a summary-less run must be classified as a startup failure".to_owned(),
    )
}

#[test]
fn verus_targets_are_declared_and_phony() -> TestResult {
    let makefile = read_repo_file("Makefile")?;
    // `.PHONY` spans continuation lines, so the declaration list is assembled
    // from the whole file rather than from one line.
    let phony: Vec<&str> = makefile
        .lines()
        .skip_while(|line| !line.starts_with(".PHONY:"))
        .take_while(|line| line.starts_with(".PHONY:") || line.starts_with('\t'))
        .flat_map(|line| line.trim_start_matches(".PHONY:").split_whitespace())
        .collect();
    for target in [
        "verus",
        "verus-selftest",
        "verus-mutation",
        "verus-mutation-controls",
        "verus-install",
        "check-prover-tools",
        "check-verification-ledger",
        "check-verification-manifest",
    ] {
        require(
            makefile.contains(&format!("\n{target}:")),
            format!("{target} must define a target"),
        )?;
        require(
            phony.contains(&target),
            format!(
                "{target} must be .PHONY, so a file of that name cannot shadow it; declared: \
                 {phony:?}"
            ),
        )?;
    }
    Ok(())
}

#[test]
fn running_a_target_under_a_missing_runner_fails_before_make_runs_it() -> TestResult {
    // `check-prover-tools` is the guard that turns a missing runner into a
    // clear message rather than a shell "command not found" further down.
    let output = Command::new("make")
        .arg("--no-print-directory")
        .arg("check-prover-tools")
        .current_dir(manifest_dir())
        .env("PROVER_TOOLS", "definitely-not-a-real-runner-binary")
        .env_remove("MAKEFLAGS")
        .env_remove("MFLAGS")
        .env_remove("MAKELEVEL")
        .output()
        .map_err(|error| format!("run make check-prover-tools: {error}"))?;
    require(
        !output.status.success(),
        "a missing runner must not be tolerated".to_owned(),
    )?;
    require(
        String::from_utf8_lossy(&output.stderr).contains("is required for Verus verification"),
        "missing runner must be reported, not silently tolerated".to_owned(),
    )
}
