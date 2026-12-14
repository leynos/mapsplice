"""Classify a Verus run by cause instead of by exit status and banner.

The pinned runner prints `Verus proofs failed (exit 1).` for a genuine
verification rejection, for a Rust compile error, and for several other
failures. A control that accepted any non-zero exit would therefore pass on a
syntax error, a missing install, a timeout, or an unrelated obligation. This
module reads the output the pinned release actually produces, captured in
`tests/data/verus_output/`, and reduces each run to exactly one outcome:

* `verified` - a clean run whose positive verified count equals the module's
  recorded baseline.
* `expected_rejection` - a rejection that reached Verus, conserved the module's
  item total, reports the recorded error count, and names the recorded
  obligation at a location inside the recorded function.
* `unexpected_acceptance` - a run expected to be rejected exited cleanly.
* `unexpected_rejection` - a run that reached Verus but did not meet the
  accepted contract for either expectation, including a count or attribution
  mismatch.
* `compiler_error` - a compiler or parser diagnostic; this takes precedence
  over the rejection banner.
* `unsupported_feature` - Verus reports a language or library feature it does
  not support.
* `empty_proof_set` - the summary accounts for no verified item or error.
* `startup_failure` - the runner failed or exited without a Verus summary.
* `timeout` - the subprocess exceeded its configured timeout.

The diagnostic text is an observed interface, not a supported one. Recapture
the fixtures after a Verus pin bump, as `docs/verification.md` records.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from pathlib import Path

from typing import Callable

from verification_common import read_text, run_command
from verification_rust import declaration_range

OUTCOMES = (
    "verified",
    "expected_rejection",
    "unexpected_acceptance",
    "unexpected_rejection",
    "compiler_error",
    "unsupported_feature",
    "empty_proof_set",
    "startup_failure",
    "timeout",
)

BANNER = re.compile(r"Verus proofs failed")
SUMMARY = re.compile(r"verification results:: (\d+) verified, (\d+) errors")
COMPILER = re.compile(
    r"(?m)^error\[E\d+\]|^error: (?:expected|unexpected|this file contains|mismatched closing|"
    r"unclosed delimiter|cannot find|no method named|the trait bound|unknown start of token|"
    r"character literal|Error: The verus_builtin)"
)
# Verus reports unsupported Rust or vstd calls this way. Matching the bare
# phrase anywhere would also catch a compiler note that merely quotes it, so the
# anchor is the diagnostic's own `is not supported` report.
UNSUPPORTED = re.compile(
    r"(?m)^error: `[^`]+` is not supported|^error: unsupported feature",
    re.IGNORECASE,
)
ERROR_LINE = re.compile(r"(?m)^error: (.+)$")
LOCATION = re.compile(r"(?m)^\s*-->\s+(.+?):(\d+):(\d+)$")


@dataclass
class Expectation:
    """What one classified run is expected to prove or reject."""

    kind: str
    expected_verified: int
    expected_errors: int
    proof_total: int
    obligation_text: str = ""
    location_file: str = ""
    location_symbol: str = ""


@dataclass
class Classification:
    """The single outcome of one run, with the evidence behind it."""

    outcome: str
    reasons: list[str] = field(default_factory=list)
    verified: int | None = None
    errors: int | None = None
    exit_code: int | None = None
    output: str = ""

    def accepted(self) -> bool:
        """Return whether the outcome is the one the caller expected."""
        return self.outcome in {"verified", "expected_rejection"}


def _default_span_lookup(repo: Path) -> Callable[[str, str], tuple[int, int] | None]:
    """Return a lookup that reads a function's range from `repo`."""

    def lookup(file_name: str, symbol: str) -> tuple[int, int] | None:
        """Return the declaration range of `symbol` in `file_name`."""
        path = repo / file_name
        if not path.is_file():
            return None
        return declaration_range(read_text(path), symbol)

    return lookup


def classify_output(
    repo: Path,
    expectation: Expectation,
    result_exit: int | None,
    output: str,
    timed_out: bool = False,
    span_lookup: Callable[[str, str], tuple[int, int] | None] | None = None,
) -> Classification:
    """Reduce one captured run to a single [`Classification`].

    The reduction is pure over `output` except for the declared-function range,
    which needs the source text. `span_lookup` is that one seam; a caller may
    pass a pure lookup, and the default reads the repository.
    """
    counts = SUMMARY.findall(output)
    verified = int(counts[-1][0]) if counts else None
    errors = int(counts[-1][1]) if counts else None
    classification = Classification(
        outcome="startup_failure",
        verified=verified,
        errors=errors,
        exit_code=result_exit,
        output=output,
    )
    if timed_out:
        classification.outcome = "timeout"
        classification.reasons.append("the subprocess exceeded its timeout")
        return classification
    if COMPILER.search(output):
        classification.outcome = "compiler_error"
        classification.reasons.append("the output carries a compiler or parser diagnostic")
        return classification
    if UNSUPPORTED.search(output):
        classification.outcome = "unsupported_feature"
        classification.reasons.append("Verus reports an unsupported feature")
        return classification
    if verified is None or errors is None:
        classification.outcome = "startup_failure"
        classification.reasons.append("the runner produced no verification summary")
        return classification
    if verified + errors == 0 and expectation.expected_verified > 0:
        classification.outcome = "empty_proof_set"
        classification.reasons.append("the summary accounts for no verified item or error")
        return classification
    if expectation.expected_errors > 0 and verified + errors == 0:
        classification.outcome = "empty_proof_set"
        classification.reasons.append("the rejecting proof produced no obligation at all")
        return classification
    if expectation.kind == "verified":
        return _classify_verified(classification, expectation, verified, errors)
    lookup = span_lookup or _default_span_lookup(repo)
    return _classify_rejection(repo, classification, expectation, verified, errors, lookup)


def _classify_verified(
    classification: Classification, expectation: Expectation, verified: int, errors: int
) -> Classification:
    """Decide whether a run meets the accepted-verification contract."""
    if classification.exit_code == 0 and errors == 0 and verified == expectation.expected_verified:
        if verified > 0:
            classification.outcome = "verified"
            return classification
        classification.reasons.append("the verified count must be positive")
    else:
        classification.reasons.append(
            f"expected {expectation.expected_verified} verified and 0 errors, "
            f"observed {verified} verified and {errors} errors with exit "
            f"{classification.exit_code}"
        )
    classification.outcome = "unexpected_rejection"
    return classification


def _classify_rejection(
    repo: Path,
    classification: Classification,
    expectation: Expectation,
    verified: int,
    errors: int,
    span_lookup: Callable[[str, str], tuple[int, int] | None],
) -> Classification:
    """Decide whether a rejection matches the recorded obligation."""
    if classification.exit_code == 0 and errors == 0:
        classification.outcome = "unexpected_acceptance"
        classification.reasons.append(
            f"the run was expected to reject but verified {verified} items with no errors"
        )
        return classification
    reasons = _rejection_reasons(
        repo,
        expectation,
        classification.output,
        verified,
        errors,
        classification.exit_code,
        span_lookup,
    )
    if reasons:
        classification.outcome = "unexpected_rejection"
        classification.reasons.extend(reasons)
        return classification
    classification.outcome = "expected_rejection"
    return classification


def _rejection_reasons(
    repo: Path,
    expectation: Expectation,
    output: str,
    verified: int,
    errors: int,
    exit_code: int | None,
    span_lookup: Callable[[str, str], tuple[int, int] | None],
) -> list[str]:
    """Return every reason the rejection does not match the expectation."""
    reasons: list[str] = []
    if exit_code is None or exit_code <= 0:
        reasons.append("the runner did not exit with a normal rejection status")
    if not BANNER.search(output):
        reasons.append("the runner's rejection banner is absent")
    if errors != expectation.expected_errors:
        reasons.append(
            f"expected {expectation.expected_errors} errors, observed {errors}"
        )
    if verified != expectation.expected_verified:
        reasons.append(
            f"expected {expectation.expected_verified} verified, observed {verified}"
        )
    if verified + errors != expectation.proof_total:
        reasons.append(
            f"the item total changed: {verified} + {errors} != {expectation.proof_total}"
        )
    blocks = _error_blocks(output)
    if len(blocks) != expectation.expected_errors:
        reasons.append(
            f"expected {expectation.expected_errors} error block(s), observed {len(blocks)}"
        )
    for text, location in blocks:
        if expectation.obligation_text and expectation.obligation_text not in text:
            reasons.append(
                f"failure does not name {expectation.obligation_text!r}: {text!r}"
            )
        reasons.extend(_location_reasons(repo, expectation, location, span_lookup))
    return reasons


def _error_blocks(output: str) -> list[tuple[str, tuple[str, int, int] | None]]:
    """Pair each `error:` line with the location that follows it."""
    blocks: list[tuple[str, tuple[str, int, int] | None]] = []
    matches = [
        match
        for match in ERROR_LINE.finditer(output)
        if not match.group(1).startswith("aborting due to")
    ]
    for index, match in enumerate(matches):
        limit = matches[index + 1].start() if index + 1 < len(matches) else len(output)
        location = LOCATION.search(output, match.end(), limit)
        parsed = None
        if location is not None:
            parsed = (location.group(1), int(location.group(2)), int(location.group(3)))
        blocks.append((match.group(1), parsed))
    return blocks


def _location_reasons(
    repo: Path,
    expectation: Expectation,
    location: tuple[str, int, int] | None,
    span_lookup: Callable[[str, str], tuple[int, int] | None],
) -> list[str]:
    """Return the reasons a failure location does not match the expectation."""
    if location is None:
        return ["a failure names no source location"]
    file_name, line, _column = location
    if not expectation.location_file:
        return []
    if file_name.startswith(("<scratch>/", "<repo>/")):
        file_name = file_name.split("/", 1)[1]
    reported = (repo / file_name).resolve()
    expected = (repo / expectation.location_file).resolve()
    if reported != expected:
        return [f"failure location {file_name!r} is not in {expectation.location_file!r}"]
    if not expectation.location_symbol:
        return []
    span = span_lookup(expectation.location_file, expectation.location_symbol)
    if span is None:
        return [
            f"expected function {expectation.location_symbol!r} is not declared in "
            f"{expectation.location_file}"
        ]
    start, end = span
    if not start <= line < end:
        return [
            f"failure at line {line} is outside {expectation.location_symbol} "
            f"(lines {start}..{end - 1})"
        ]
    return []


def run_and_classify(
    repo: Path, argv: list[str], expectation: Expectation, timeout: float
) -> Classification:
    """Run `argv` in `repo` and classify the result."""
    result = run_command(argv, repo, timeout)
    return classify_output(
        repo, expectation, result.returncode, result.output, result.timed_out
    )