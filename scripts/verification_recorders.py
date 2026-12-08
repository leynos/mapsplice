"""Run one mutation leg against the exported copy and judge its cause.

The proof leg is classified by [`verification_classify`]; the Cargo leg uses
the module-level const self-check as its first compile gate and then requires
every recorded production witness to fail with its own test name. A witness
that passes after the body mutation is `production_bypass`: the proof rejected
the defect but the shipped path no longer exercises the kernel. Logs are
returned in memory and written by the caller with a closed descriptor.
"""

from __future__ import annotations

import hashlib
import os
from dataclasses import dataclass, field
from pathlib import Path

from verification_classify import Expectation, classify_output
from verification_common import (
    CommandResult,
    VerificationError,
    command_prefix,
    read_text,
    run_command,
)


@dataclass
class LegResult:
    """The outcome of one mutation leg, before it is written as evidence."""

    name: str
    passed: bool
    outcome: str
    reasons: list[str] = field(default_factory=list)
    log: str = ""
    details: dict = field(default_factory=dict)


def verus_leg(
    root: Path, verus_run: str, proof_module: str, expectation: Expectation, timeout: float
) -> LegResult:
    """Run the proof leg from inside the exported copy."""
    argv = command_prefix(verus_run) + ["--proof-file", proof_module]
    environment = os.environ.copy()
    environment["VERUS_Z3_PATH"] = str(root / ".verus" / "z3" / "z3")
    result = run_command(argv, root, timeout, environment)
    classification = classify_output(
        root, expectation, result.returncode, result.output, result.timed_out
    )
    accepted = (
        classification.outcome == "verified"
        if expectation.kind == "verified"
        else classification.outcome == "expected_rejection"
    )
    return LegResult(
        name="verus",
        passed=accepted,
        outcome=classification.outcome,
        reasons=classification.reasons,
        log=result.output,
        details={"verified": classification.verified, "errors": classification.errors},
    )


def cargo_baseline(root: Path, cargo: str, witnesses: list[dict], timeout: float) -> LegResult:
    """Require every production witness to pass before the mutation."""
    logs: list[str] = []
    for witness in witnesses:
        result = cargo_witness(root, cargo, witness, timeout)
        logs.append(result.output)
        if result.timed_out:
            return LegResult(
                name="cargo-baseline",
                passed=False,
                outcome="timeout",
                reasons=[f"witness {witness['id']} exceeded the Cargo timeout"],
                log="\n".join(logs),
            )
        if result.returncode != 0 or "test result: ok" not in result.output:
            return LegResult(
                name="cargo-baseline",
                passed=False,
                outcome="baseline_failure",
                reasons=[f"witness {witness['id']} does not pass on the unmutated copy"],
                log="\n".join(logs),
            )
    return LegResult(
        name="cargo-baseline", passed=True, outcome="baseline_passed", log="\n".join(logs)
    )


def cargo_leg(
    root: Path, cargo: str, mutation: dict, witnesses: list[dict], timeout: float
) -> LegResult:
    """Run the compile gate and the branch-specific production witnesses."""
    logs: list[str] = []
    if mutation.get("compile_gate_file"):
        gate = cargo_gate(root, cargo, mutation, timeout)
        logs.append(gate.log)
        if not gate.passed:
            return LegResult(
                name="cargo-gate", passed=False, outcome=gate.outcome,
                reasons=gate.reasons, log="\n".join(logs),
            )
        for edit in mutation.get("auxiliary", []):
            apply_auxiliary(root, edit)
    for witness in witnesses:
        result = cargo_witness(root, cargo, witness, timeout)
        logs.append(result.output)
        outcome = witness_outcome(result, witness)
        if outcome == "production_bypass":
            return LegResult(
                name="cargo-witnesses",
                passed=False,
                outcome="production_bypass",
                reasons=[f"witness {witness['id']} passed after the body mutation"],
                log="\n".join(logs),
            )
        if outcome != "witness_failed":
            return LegResult(
                name="cargo-witnesses",
                passed=False,
                outcome=outcome,
                reasons=[f"witness {witness['id']} failed for the wrong cause"],
                log="\n".join(logs),
            )
    return LegResult(
        name="cargo-witnesses", passed=True, outcome="witnesses_failed", log="\n".join(logs)
    )


def cargo_environment() -> dict[str, str]:
    """Return the environment for a mutation Cargo leg.

    The exported copy carries the repository's `.cargo/config.toml`, which is
    the source of the development frontend and linker flags. A caller's
    `RUSTFLAGS` or target selection replaces that configuration, so the control
    removes them and lets the repository config apply. `RUSTC_WRAPPER` and the
    rest of the process environment, including compile admission, are
    inherited.
    """
    environment = os.environ.copy()
    for key in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET"):
        environment.pop(key, None)
    return environment


def cargo_gate(root: Path, cargo: str, mutation: dict, timeout: float) -> LegResult:
    """Require the body-only edit to fail at the const self-check."""
    argv = command_prefix(cargo) + ["check", "--lib", "--target-dir", str(root / "target")]
    result = run_command(argv, root, timeout, cargo_environment())
    if result.timed_out:
        return LegResult(
            name="cargo-gate",
            passed=False,
            outcome="timeout",
            reasons=["the compile-time self-check exceeded the Cargo timeout"],
            log=result.output,
        )
    failed_compilation = result.returncode != 0 and (
        "error[E0080]" in result.output or "evaluation of constant value failed" in result.output
    )
    named = mutation["compile_gate_contains"] in result.output
    if failed_compilation and named:
        return LegResult(
            name="cargo-gate", passed=True, outcome="compile_gate_failed", log=result.output
        )
    reasons = []
    if not failed_compilation:
        reasons.append("the body-only edit did not fail the compile-time self-check")
    if not named:
        reasons.append(f"the failure does not name {mutation['compile_gate_contains']!r}")
    return LegResult(
        name="cargo-gate",
        passed=False,
        outcome="compile_gate_missing",
        reasons=reasons,
        log=result.output,
    )


def cargo_witness(root: Path, cargo: str, witness: dict, timeout: float) -> CommandResult:
    """Run one exact-filter production witness."""
    argv = command_prefix(cargo) + ["test"]
    if witness.get("cargo_target") == "lib":
        argv += ["--lib"]
    else:
        argv += ["--test", witness["cargo_target"]]
    argv += [witness["cargo_filter"], "--target-dir", str(root / "target")]
    return run_command(argv, root, timeout, cargo_environment())


def witness_outcome(result: CommandResult, witness: dict) -> str:
    """Classify one witness run as failed-in-the-right-way, bypassed, or wrong."""
    output = result.output
    if result.timed_out:
        return "timeout"
    if result.returncode == 0:
        return "production_bypass"
    if "error[E" in output or "could not compile" in output:
        return "compiler_error"
    if "test result: FAILED" not in output:
        return "witness_missing"
    if witness["cargo_filter"] not in output:
        return "witness_missing"
    return "witness_failed"


def apply_replace(path: Path, find: str, replace: str) -> None:
    """Replace the single occurrence of `find` in `path`."""
    text = read_text(path)
    count = text.count(find)
    if count != 1:
        raise VerificationError(
            f"mutation target absent or duplicated in {path}: matched {count} occurrence(s)"
        )
    path.write_text(text.replace(find, replace), encoding="utf-8")


def apply_auxiliary(root: Path, edit: dict) -> None:
    """Apply one named auxiliary edit."""
    path = root / edit["file"]
    if edit["kind"] == "replace":
        apply_replace(path, edit["find"], edit["replace"])
        return
    lines = read_text(path).splitlines(keepends=True)
    starts = [index for index, line in enumerate(lines) if edit["start"] in line]
    if len(starts) != 1:
        raise VerificationError(
            f"auxiliary edit {edit['id']} start marker matched {len(starts)} times"
        )
    start = starts[0]
    depth = 0
    for index in range(start, len(lines)):
        for character in lines[index]:
            if character == "{":
                depth += 1
            elif character == "}":
                depth -= 1
                if depth == 0:
                    if lines[index].strip() != edit["end"]:
                        raise VerificationError(
                            f"auxiliary edit {edit['id']} end marker mismatch: "
                            f"{lines[index].strip()!r}"
                        )
                    path.write_text(
                        "".join(lines[:start] + lines[index + 1:]), encoding="utf-8"
                    )
                    return
    raise VerificationError(f"auxiliary edit {edit['id']} found no closing brace")


def leg_evidence(leg: LegResult) -> dict:
    """Return the serializable part of a leg result."""
    return {
        "name": leg.name,
        "outcome": leg.outcome,
        "passed": leg.passed,
        "reasons": leg.reasons,
        "log_sha256": digest(leg.log.encode("utf-8")),
        "details": leg.details,
    }


def digest(payload: bytes) -> str:
    """Return the SHA-256 digest of `payload` as hexadecimal."""
    return hashlib.sha256(payload).hexdigest()