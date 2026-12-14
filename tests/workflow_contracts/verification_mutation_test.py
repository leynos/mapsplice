"""Contract tests for the revision-attributed mutation controls.

Each case builds a synthetic Git repository with one registered mutation and
drives `scripts/verification_gate.py mutate` through `sys.executable`. Wrong
causes, a bypassed witness, a dirty baseline, an absent or duplicated target,
a recorded-result mismatch, and an interruption are each rejected. The
positive control records the revision, the pins, the diff, and complete logs.
"""

from __future__ import annotations

import json
import os
import shutil
import shlex
import signal
import subprocess
import sys
import time
from pathlib import Path

import pytest

FIXTURES = Path(__file__).resolve().parents[1] / "data" / "verus_output"

from verification_mutation_support import (
    GATE,
    SELECTOR,
    TIMEOUT_SECONDS,
    assert_failed_with,
    controlled_environment,
    evidence,
    git,
    recorders,
    run_mutation,
    synthetic_repository,
)


def test_a_faithful_control_passes_and_records_the_revision(tmp_path: Path) -> None:
    """The faithful control passes, attributes HEAD, and writes complete logs."""
    repo = synthetic_repository(tmp_path)
    recorders_paths = recorders(tmp_path)
    result = run_mutation(repo, recorders_paths)
    assert result.returncode == 0, result.stdout + result.stderr
    record = evidence(repo)
    assert record["status"] == "passed", record
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=str(repo),
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    assert record["source_revision"] == head
    assert record["mutations"][0]["verus"]["outcome"] == "expected_rejection"
    assert record["mutations"][0]["cargo"]["outcome"] == "witnesses_failed"
    logs = sorted((repo / "evidence" / "logs").iterdir())
    assert logs, "the control must retain its logs"
    assert all(log.stat().st_size > 0 for log in logs)
    assert (repo / "roots.log").read_text(encoding="utf-8").strip()


@pytest.mark.parametrize(
    ("verus_mode", "cargo_mode", "outcome"),
    [
        ("forged", "faithful", "unexpected_acceptance"),
        ("wrong_obligation", "faithful", "unexpected_rejection"),
        ("compiler_error", "faithful", "compiler_error"),
        ("faithful", "bypass", "production_bypass"),
        ("faithful", "wrong_cause", "compiler_error"),
        ("faithful", "wrong_test", "witness_missing"),
        ("faithful", "two_tests", "baseline_failure"),
        ("faithful", "unrelated_const", "compile_gate_missing"),
    ],
)
def test_wrong_cause_outcomes_fail_the_control(
    tmp_path: Path, verus_mode: str, cargo_mode: str, outcome: str
) -> None:
    """Every wrong cause is named rather than treated as a successful kill."""
    repo = synthetic_repository(tmp_path)
    recorders_paths = recorders(tmp_path)
    result = run_mutation(repo, recorders_paths, verus_mode=verus_mode, cargo_mode=cargo_mode)
    assert_failed_with(repo, result, outcome)


def test_a_dirty_baseline_stops_before_the_mutation(tmp_path: Path) -> None:
    """A baseline that does not verify cannot be a meaningful control."""
    repo = synthetic_repository(tmp_path)
    recorders_paths = recorders(tmp_path)
    original = (repo / "src" / "selector.macro.rs").read_text(encoding="utf-8")
    result = run_mutation(repo, recorders_paths, verus_mode="baseline_failure")
    assert_failed_with(repo, result, "unexpected_rejection")
    assert (repo / "src" / "selector.macro.rs").read_text(encoding="utf-8") == original
    invocations = (repo / "roots.log").read_text(encoding="utf-8").splitlines()
    assert len(invocations) == 1, invocations


def test_an_absent_mutation_target_is_reported(tmp_path: Path) -> None:
    """The find text must occur exactly once or the control refuses to run."""
    repo = synthetic_repository(tmp_path)
    manifest = repo / "verus" / "obligations.toml"
    manifest.write_text(
        manifest.read_text(encoding="utf-8").replace("match $local {", "match $other {", 1),
        encoding="utf-8",
    )
    git(repo, "add", ".")
    git(repo, "commit", "-q", "-m", "absent target")
    result = run_mutation(repo, recorders(tmp_path))
    assert result.returncode == 2, result.stdout + result.stderr
    assert "mutation target absent or duplicated" in result.stderr, result.stderr


def test_a_duplicated_mutation_target_is_reported(tmp_path: Path) -> None:
    """A find text occurring twice is not attributable to one body edit."""
    repo = synthetic_repository(tmp_path, selector=SELECTOR + SELECTOR)
    result = run_mutation(repo, recorders(tmp_path))
    assert result.returncode == 2, result.stdout + result.stderr
    assert "matched 2 occurrence" in result.stderr, result.stderr


def test_a_recorded_result_mismatch_fails_the_control(tmp_path: Path) -> None:
    """The live outcome must match the manifest's recorded result."""
    repo = synthetic_repository(tmp_path)
    manifest = repo / "verus" / "obligations.toml"
    manifest.write_text(
        manifest.read_text(encoding="utf-8").replace(
            'recorded_result = "expected_rejection"', 'recorded_result = "verified"', 1
        ),
        encoding="utf-8",
    )
    git(repo, "add", ".")
    git(repo, "commit", "-q", "-m", "recorded result mismatch")
    result = run_mutation(repo, recorders(tmp_path))
    assert result.returncode == 1, result.stdout + result.stderr
    assert evidence(repo)["status"] == "failed"


def test_conflicting_mutation_selectors_are_rejected(tmp_path: Path) -> None:
    """The selection flags are exclusive, and repeated --id values remain valid."""
    repo = synthetic_repository(tmp_path)
    recorders_paths = recorders(tmp_path)
    conflict = run_mutation(
        repo, recorders_paths, extra_arguments=["--mandatory", "--all"]
    )
    assert conflict.returncode == 2, conflict.stdout + conflict.stderr
    assert "mutually exclusive" in conflict.stderr
    mixed = run_mutation(
        repo,
        recorders_paths,
        extra_arguments=["--id", "selector-fragment-guard-dropped", "--all"],
    )
    assert mixed.returncode == 2, mixed.stdout + mixed.stderr
    assert "choose either" in mixed.stderr


def test_a_mutation_path_outside_the_archive_is_rejected(tmp_path: Path) -> None:
    """A manifest path may not read or edit outside the exported copy."""
    repo = synthetic_repository(tmp_path)
    manifest = repo / "verus" / "obligations.toml"
    manifest.write_text(
        manifest.read_text(encoding="utf-8").replace(
            'file = "src/selector.macro.rs"', 'file = "../outside.rs"', 1
        ),
        encoding="utf-8",
    )
    git(repo, "add", ".")
    git(repo, "commit", "-q", "-m", "escaping path")
    result = run_mutation(repo, recorders(tmp_path))
    assert result.returncode == 2, result.stdout + result.stderr
    assert "must stay inside the archive" in result.stderr


def test_a_failed_start_replaces_stale_success_evidence(tmp_path: Path) -> None:
    """A previous passed report must not survive a failed attempt."""
    repo = synthetic_repository(tmp_path)
    evidence_dir = repo / "evidence"
    evidence_dir.mkdir()
    stale = evidence_dir / "verification-evidence.json"
    stale.write_text('{"schema": 1, "status": "passed"}', encoding="utf-8")
    shutil.rmtree(repo / ".verus")
    result = run_mutation(repo, recorders(tmp_path))
    assert result.returncode == 2, result.stdout + result.stderr
    record = json.loads(stale.read_text(encoding="utf-8"))
    assert record["status"] == "failed", record
    assert "not provisioned" in record["error"], record


def test_an_export_failure_records_the_original_error(tmp_path: Path) -> None:
    """A failing export must write its own error, not a missing-pin message."""
    repo = synthetic_repository(tmp_path)
    # Corrupt HEAD so `git rev-parse HEAD` fails before an archive is exported.
    (repo / ".git" / "HEAD").write_text("ref: refs/heads/does-not-exist\n", encoding="utf-8")
    recorders_paths = recorders(tmp_path)
    arguments = [
        "mutate",
        "--repo-root",
        str(repo),
        "--verus-run",
        shlex.join([sys.executable, str(recorders_paths[0]), "--no-install-missing"]),
        "--cargo",
        shlex.join([sys.executable, str(recorders_paths[1])]),
        "--output-dir",
        str(repo / "evidence"),
    ]
    environment = controlled_environment({})
    result = subprocess.run(
        [sys.executable, "-I", str(GATE), *arguments],
        cwd=str(repo),
        env=environment,
        capture_output=True,
        text=True,
        timeout=TIMEOUT_SECONDS,
        check=False,
    )
    assert result.returncode == 2, result.stdout + result.stderr
    record = evidence(repo)
    assert record["status"] == "failed", record
    assert "cannot resolve HEAD" in record.get("error", ""), record


def test_the_control_recreates_a_removed_evidence_directory(tmp_path: Path) -> None:
    """An external cleanup of target/ must not lose the evidence record."""
    repo = synthetic_repository(tmp_path)
    result = run_mutation(
        repo,
        recorders(tmp_path),
        extra_env={"FAKE_REMOVE_EVIDENCE": str(repo / "evidence")},
    )
    assert result.returncode == 0, result.stdout + result.stderr
    assert (repo / "evidence" / "verification-evidence.json").is_file()


def test_the_control_times_out_instead_of_accepting_a_hang(tmp_path: Path) -> None:
    """A verifier that never answers is a timeout, not a rejection."""
    repo = synthetic_repository(tmp_path)
    result = run_mutation(
        repo,
        recorders(tmp_path),
        verus_mode="sleep",
        extra_arguments=["--timeout-verus", "0.5"],
    )
    assert_failed_with(repo, result, "timeout")


def test_the_witness_argv_places_libtest_flags_after_the_separator(tmp_path: Path) -> None:
    """Cargo rejects --exact before `--`, so the witness must pass it after."""
    repo = synthetic_repository(tmp_path)
    result = run_mutation(repo, recorders(tmp_path))
    assert result.returncode == 0, result.stdout + result.stderr
    assert evidence(repo)["status"] == "passed"


def test_the_cargo_leg_ignores_a_callers_build_configuration(tmp_path: Path) -> None:
    """The exported copy's Cargo config supplies the linker and frontend flags."""
    repo = synthetic_repository(tmp_path)
    result = run_mutation(
        repo,
        recorders(tmp_path),
        extra_env={
            "RUSTFLAGS": "-D warnings",
            "CARGO_ENCODED_RUSTFLAGS": "-Dwarnings",
            "CARGO_BUILD_TARGET": "x86_64-unknown-linux-gnu",
        },
    )
    assert result.returncode == 0, result.stdout + result.stderr


def test_the_cargo_leg_times_out_instead_of_accepting_a_hang(tmp_path: Path) -> None:
    """A Cargo witness that never answers is a timeout, not a failed witness."""
    repo = synthetic_repository(tmp_path)
    result = run_mutation(
        repo,
        recorders(tmp_path),
        cargo_mode="sleep",
        extra_arguments=["--timeout-cargo", "0.5"],
    )
    assert_failed_with(repo, result, "timeout")


def test_interruption_removes_the_scratch_root(tmp_path: Path) -> None:
    """SIGINT cleans the exported copy and leaves the repository untouched."""
    repo = synthetic_repository(tmp_path)
    verus, cargo = recorders(tmp_path)
    root_log = repo / "roots.log"
    process = subprocess.Popen(
        [
            sys.executable,
            "-I",
            str(GATE),
            "mutate",
            "--repo-root",
            str(repo),
            "--verus-run",
            f"{sys.executable} {verus} --no-install-missing",
            "--cargo",
            f"{sys.executable} {cargo}",
            "--output-dir",
            str(repo / "evidence"),
        ],
        cwd=str(repo),
        env=controlled_environment(
            {
                "FAKE_VERUS_MODE": "sleep",
                "FAKE_CARGO_MODE": "faithful",
                "FAKE_ROOT_LOG": str(root_log),
            }
        ),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            if root_log.exists() and root_log.read_text(encoding="utf-8").strip():
                break
            time.sleep(0.05)
        lines = root_log.read_text(encoding="utf-8").splitlines() if root_log.exists() else []
        assert lines, "the fake verifier never wrote a complete root record"
        scratch = Path(lines[0])
        process.send_signal(signal.SIGINT)
        _, stderr = process.communicate(timeout=TIMEOUT_SECONDS)
        assert process.returncode == 130, stderr
        assert not scratch.exists(), f"the scratch root {scratch} survived the interruption"
        assert (repo / "src" / "selector.macro.rs").read_text(encoding="utf-8") == SELECTOR
        assert evidence(repo)["status"] == "interrupted"
    finally:
        if process.poll() is None:
            process.kill()
            process.communicate()


def test_the_control_refuses_a_runner_that_may_install(tmp_path: Path) -> None:
    """A control never installs a prover, so the runner must forbid it."""
    repo = synthetic_repository(tmp_path)
    verus, cargo = recorders(tmp_path)
    result = subprocess.run(
        [
            sys.executable,
            "-I",
            str(GATE),
            "mutate",
            "--repo-root",
            str(repo),
            "--verus-run",
            f"{sys.executable} {verus}",
            "--cargo",
            f"{sys.executable} {cargo}",
            "--output-dir",
            str(repo / "evidence"),
        ],
        cwd=str(repo),
        env=controlled_environment({}),
        capture_output=True,
        text=True,
        timeout=TIMEOUT_SECONDS,
        check=False,
    )
    assert result.returncode == 2, result.stdout + result.stderr
    assert "--no-install-missing" in result.stderr

def test_the_compile_gate_attributes_a_coloured_diagnostic() -> None:
    """A coloured E0080 diagnostic still names the registered const check.

    Continuous integration exports CARGO_TERM_COLOR, which puts escape codes
    around the `error[E0080]` header and the location arrow. The attribution
    must strip them before matching, or every CI mutation reports
    `compile_gate_missing`.
    """
    import sys

    recorder_dir = str(Path(__file__).resolve().parents[2] / "scripts")
    if recorder_dir not in sys.path:
        sys.path.insert(0, recorder_dir)
    from verification_recorders import _compile_gate_attributed

    log = (FIXTURES / "compile_gate_coloured.txt").read_text(encoding="utf-8")
    assert _compile_gate_attributed(
        log,
        "src/roadmap/ops/remap_kernel.rs",
        "target references must never use cross-source fallback",
        Path(__file__).resolve().parents[2],
    ), "a coloured diagnostic must still be attributed to the registered const check"


def test_an_archive_failure_keeps_the_resolved_revision(tmp_path: Path) -> None:
    """A `git archive` failure after HEAD resolves records that revision.

    The record must name the resolved HEAD and the archive error, so a failure
    during export cannot be mistaken for a HEAD-resolution failure.
    """
    repo = synthetic_repository(tmp_path)
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=str(repo), capture_output=True, text=True, check=True
    ).stdout.strip()
    # A `git` wrapper that resolves HEAD normally but refuses to archive.
    fake_bin = tmp_path / "fake-bin"
    fake_bin.mkdir()
    git_wrapper = fake_bin / "git"
    git_wrapper.write_text(
        "#!/usr/bin/env bash\n"
        'if [[ "$1" == "archive" ]]; then\n'
        '  echo "fatal: cannot archive" >&2\n'
        "  exit 128\n"
        "fi\n"
        'exec /usr/bin/git "$@"\n',
        encoding="utf-8",
    )
    git_wrapper.chmod(0o755)
    verus, cargo = recorders(tmp_path)
    arguments = [
        "mutate",
        "--repo-root",
        str(repo),
        "--verus-run",
        shlex.join([sys.executable, str(verus), "--no-install-missing"]),
        "--cargo",
        shlex.join([sys.executable, str(cargo)]),
        "--output-dir",
        str(repo / "evidence"),
    ]
    environment = controlled_environment(
        {"PATH": f"{fake_bin}:{os.environ.get('PATH', '')}"}
    )
    result = subprocess.run(
        [sys.executable, "-I", str(GATE), *arguments],
        cwd=str(repo),
        env=environment,
        capture_output=True,
        text=True,
        timeout=TIMEOUT_SECONDS,
        check=False,
    )
    assert result.returncode == 2, result.stdout + result.stderr
    record = evidence(repo)
    assert record["status"] == "failed", record
    assert record["source_revision"] == head, record
    assert "git archive failed" in record.get("error", ""), record
