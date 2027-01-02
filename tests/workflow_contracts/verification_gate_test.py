"""Contract tests for the Verus outcome classifier.

Every real fixture is launched through `sys.executable` with a controlled
locale and a ten-second timeout. The fixtures under `tests/data/verus_output/`
are the captured output of the pinned release; a classifier that disagrees
with them has changed behaviour and needs review. The cases cover a clean
verification, the smoke rejection, the guard-drop rejection, a forged success,
a wrong obligation, a count mismatch, compiler and parser errors, an
unsupported feature, a missing install, an empty proof set, and a timeout.
"""

from __future__ import annotations

import subprocess
import sys
import time
from pathlib import Path

import pytest

from verification_test_support import (
    FIXTURES,
    GATE,
    TIMEOUT_SECONDS,
    captured_proof_root,
    classify,
    controlled_environment,
    run_gate,
    write_runner,
)

def lib_mutation(text: str = "postcondition not satisfied", verified: str = "45") -> list[str]:
    """Return the guard-drop expectation with one attribute varied."""
    return [
        "--expect",
        "expected_rejection",
        "--module",
        "verus/lib.rs",
        "--obligation",
        "select_resolution",
        "--obligation-text",
        text,
        "--expected-verified",
        verified,
        "--expected-errors",
        "1",
        "--expected-file",
        "verus/lib.rs",
    ]


SMOKE = [
    "--expect",
    "expected_rejection",
    "--module",
    "verus/smoke.rs",
    "--obligation",
    "smoke_must_fail",
]


@pytest.mark.parametrize(
    ("fixture", "arguments", "outcome", "status"),
    [
        ("verified_clean", ["--expect", "verified", "--module", "verus/lib.rs"], "verified", 0),
        ("smoke_rejected", SMOKE, "expected_rejection", 0),
        ("guard_drop_rejected", lib_mutation(), "expected_rejection", 0),
        ("verified_clean", SMOKE, "unexpected_acceptance", 1),
        (
            "guard_drop_rejected",
            lib_mutation(text="invariant not satisfied at end of loop body"),
            "unexpected_rejection",
            1,
        ),
        (
            "guard_drop_rejected",
            lib_mutation(verified="46"),
            "unexpected_rejection",
            1,
        ),
        ("syntax_error", SMOKE, "compiler_error", 1),
        ("type_error", SMOKE, "compiler_error", 1),
        ("unsupported_feature", SMOKE, "unsupported_feature", 1),
        (
            "missing_install",
            ["--expect", "verified", "--module", "verus/lib.rs"],
            "startup_failure",
            1,
        ),
        ("empty_proof", ["--expect", "verified", "--module", "verus/lib.rs"], "empty_proof_set", 1),
    ],
)
def test_classifier_attributes_each_pinned_fixture(
    tmp_path: Path,
    fixture: str,
    arguments: list[str],
    outcome: str,
    status: int,
) -> None:
    """Each captured fixture is classified by its cause, not by its exit code."""
    result = classify(tmp_path, fixture, arguments)
    assert result.returncode == status, result.stdout + result.stderr
    assert f"verification outcome: {outcome}" in result.stderr, result.stdout + result.stderr


def test_classifier_rejects_a_location_outside_the_named_function(tmp_path: Path) -> None:
    """A failure later in the file cannot satisfy an earlier function's range."""
    body = (
        "error: postcondition not satisfied\n"
        " --> verus/lib.rs:220:9\n"
        "verification results:: 23 verified, 1 errors\n"
        "error: aborting due to 1 previous error\n"
        "Verus proofs failed (exit 1).\n"
    )
    script = write_runner(
        tmp_path,
        "import sys\n"
        f"sys.stdout.write({body!r})\n"
        "raise SystemExit(1)\n",
    )
    result = run_gate(
        [
            "classify",
            "--expect",
            "expected_rejection",
            "--module",
            "verus/lib.rs",
            "--obligation",
            "select_resolution",
            "--obligation-text",
            "postcondition not satisfied",
            "--expected-verified",
            "23",
            "--expected-errors",
            "1",
            "--expected-file",
            "verus/lib.rs",
            "--",
            sys.executable,
            str(script),
        ]
    )
    assert result.returncode == 1, result.stdout + result.stderr
    assert "outside select_resolution" in result.stderr, result.stderr


def test_classifier_times_out(tmp_path: Path) -> None:
    """A runner that exceeds the configured timeout is not a rejection."""
    body = "import time\ntime.sleep(5)\nprint('verification results:: 46 verified, 0 errors')\n"
    command = [sys.executable, str(write_runner(tmp_path, body))]
    started = time.monotonic()
    result = run_gate(
        ["classify", "--expect", "verified", "--module", "verus/lib.rs",
         "--timeout", "0.5", "--", *command]
    )
    assert time.monotonic() - started < TIMEOUT_SECONDS
    assert result.returncode == 1
    assert "verification outcome: timeout" in result.stderr


def test_stub_runner_survives_an_open_write_descriptor(tmp_path: Path) -> None:
    """A runner held open for writing still runs through its interpreter.

    Direct execution can race the descriptor close and fail with ETXTBSY.
    The Make targets launch every stub through its interpreter, which this
    test pins while the write descriptor is deliberately held open.
    """
    fixture_path = FIXTURES / "verified_clean.txt"
    path = tmp_path / "runner.py"
    body = (
        "import pathlib, sys\n"
        f"sys.stdout.write(pathlib.Path({str(fixture_path)!r}).read_text(encoding='utf-8'))\n"
    )
    with path.open("w", encoding="utf-8") as handle:
        handle.write(body)
        handle.flush()
        result = subprocess.run(
            [
                sys.executable,
                "-I",
                str(GATE),
                "classify",
                "--expect",
                "verified",
                "--module",
                "verus/lib.rs",
                "--",
                sys.executable,
                str(path),
            ],
            cwd=str(captured_proof_root(tmp_path)),
            env=controlled_environment(),
            capture_output=True,
            text=True,
            timeout=TIMEOUT_SECONDS,
            check=False,
        )
    assert result.returncode == 0, result.stderr
    assert "verification outcome: verified" in result.stderr

def test_export_reports_a_missing_git_archive(tmp_path: Path) -> None:
    """A failing git archive names its own failure, not a downstream one."""
    import sys

    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
    from verification_archive import export_revision
    from verification_common import VerificationError

    repo = tmp_path / "repo"
    repo.mkdir()
    subprocess.run(["git", "init", "-q"], cwd=str(repo), check=True)
    root = tmp_path / "root"
    root.mkdir()
    try:
        export_revision(repo, root, "does-not-exist")
    except VerificationError as error:
        assert "git archive failed" in str(error), str(error)
    else:
        raise AssertionError("exporting a missing revision must fail")


def test_the_classifier_reduces_captured_output_purely(tmp_path: Path) -> None:
    """With an injected span lookup, classification touches no file system."""
    import sys

    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))
    from verification_classify import Expectation, classify_output

    fixture = FIXTURES / "guard_drop_rejected.txt"
    output = fixture.read_text(encoding="utf-8")
    lookups: list[tuple[str, str]] = []

    def lookup(file_name: str, symbol: str) -> tuple[int, int]:
        """Record the request and return a range that contains the line."""
        lookups.append((file_name, symbol))
        return (100, 200)

    expectation = Expectation(
        "expected_rejection",
        expected_verified=45,
        expected_errors=1,
        proof_total=46,
        obligation_text="postcondition not satisfied",
        location_file="verus/lib.rs",
        location_symbol="select_resolution",
    )
    classification = classify_output(
        tmp_path, expectation, 1, output, False, lookup
    )
    assert classification.outcome == "expected_rejection", classification.reasons
    assert lookups == [("verus/lib.rs", "select_resolution")], lookups
