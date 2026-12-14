#!/usr/bin/env python3
"""Command-line entry point for the mapsplice verification gate.

Subcommands:

* `check-manifest` validates `verus/obligations.toml`, its production linkage,
  its witnesses, its trust inventory, and its agreement with
  `docs/verification.md`. Exit 0 means every structural obligation holds.
* `classify` runs a proof command and reduces it to one documented outcome.
* `mutate` runs manifest mutations in isolated `git archive` copies attributed
  to `HEAD` and writes JSON evidence.

The script is standard-library only and requires Python 3.11 or later for
`tomllib`. It inserts its own directory on `sys.path` so the sibling modules
import when the interpreter runs it with `-I`.

Integration constraint: the scripting standard prefers a `uv` script block,
Python 3.13, and Cyclopts. This gate deliberately uses the system interpreter
and `argparse` instead. `make lint` runs it before CI's uv setup step and on a
host that may have no project environment or network access, so it must remain
dependency-free and runnable as `python3 -I scripts/verification_gate.py`. The
same constraint fixes the Python 3.11 floor: the CI lint image supplies 3.12,
and `tomllib` entered the standard library in 3.11.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from verification_classify import Expectation


def _fail(message: str, status: int = 2) -> int:
    """Print an error and return `status`."""
    print(f"verification gate: {message}", file=sys.stderr)
    return status


def _repository(text: str) -> Path:
    """Resolve a repository root argument."""
    return Path(text).resolve()


def _check_manifest(args: argparse.Namespace) -> int:
    """Run the manifest, linkage, witness, and trust checks."""
    from verification_common import VerificationError
    from verification_linkage import check_linkage
    from verification_manifest import ManifestChecker, load_manifest

    repo = _repository(args.repo_root)
    try:
        data = load_manifest(repo)
        checker = ManifestChecker(repo, data)
        problems = checker.check()
        if not checker.fatal:
            problems.extend(check_linkage(repo, data))
    except VerificationError as error:
        return _fail(str(error))
    for problem in problems:
        print(problem, file=sys.stderr)
    if problems:
        return _fail(f"{len(problems)} obligation(s) are missing or inconsistent", 1)
    print("verification manifest: all obligations are registered")
    return 0


def _expectation(args: argparse.Namespace, repo: Path) -> Expectation:
    """Build the classified-run expectation from arguments and the manifest."""
    from verification_classify import Expectation
    from verification_common import VerificationError
    from verification_manifest import load_manifest

    data = load_manifest(repo)
    module = next(
        (entry for entry in data.get("module", []) if entry.get("path") == args.module),
        None,
    )
    if module is None:
        raise VerificationError(f"module {args.module!r} is not registered in the manifest")
    if args.expect == "verified":
        return Expectation(
            kind="verified",
            expected_verified=module["expected_verified"],
            expected_errors=0,
            proof_total=module["proof_total"],
        )
    expected_verified = args.expected_verified
    if expected_verified is None:
        expected_verified = module.get("expected_verified", 0)
    expected_errors = args.expected_errors
    if expected_errors is None:
        expected_errors = module.get("expected_errors", 1)
    obligation_text = args.obligation_text or module.get("expected_obligation_text", "")
    location_file = args.expected_file or module["path"]
    location_symbol = args.obligation or module.get("expected_function", "")
    if not obligation_text:
        raise VerificationError(
            "expected_rejection needs an obligation text; pass --obligation-text"
        )
    if not location_symbol:
        raise VerificationError(
            "expected_rejection needs a function; pass --obligation or record expected_function"
        )
    return Expectation(
        kind="expected_rejection",
        expected_verified=expected_verified,
        expected_errors=expected_errors,
        proof_total=module["proof_total"],
        obligation_text=obligation_text,
        location_file=location_file,
        location_symbol=location_symbol,
    )


def _classify(args: argparse.Namespace) -> int:
    """Run and classify one proof command."""
    from verification_classify import run_and_classify
    from verification_common import VerificationError

    repo = _repository(args.repo_root)
    command = list(args.command)
    if command and command[0] == "--":
        command = command[1:]
    if not command:
        return _fail("classify needs a command after --")
    try:
        expectation = _expectation(args, repo)
        classification = run_and_classify(repo, command, expectation, args.timeout)
    except VerificationError as error:
        return _fail(str(error))
    if args.log:
        try:
            with Path(args.log).open("w", encoding="utf-8") as handle:
                handle.write(classification.output)
        except OSError as error:
            return _fail(f"cannot write log {args.log}: {error}")
    print(classification.output, end="" if classification.output.endswith("\n") else "\n")
    accepted = (
        classification.outcome == "verified"
        if args.expect == "verified"
        else classification.outcome == "expected_rejection"
    )
    summary = (
        f"verification outcome: {classification.outcome} "
        f"(verified {classification.verified}, errors {classification.errors}, "
        f"exit {classification.exit_code})"
    )
    print(summary, file=sys.stderr)
    for reason in classification.reasons:
        print(f"  - {reason}", file=sys.stderr)
    if accepted:
        return 0
    return _fail(f"expected {args.expect}, classified {classification.outcome}", 1)


def _mutate(args: argparse.Namespace) -> int:
    """Run mutation controls selected by ID, by the mandatory flag, or all."""
    from verification_common import VerificationError
    from verification_mutate import run_mutations

    repo = _repository(args.repo_root)
    verus_run = args.verus_run or os.environ.get("VERUS_RUN", "")
    if not verus_run:
        return _fail("mutate needs --verus-run or VERUS_RUN in the environment")
    if args.ids and (args.mandatory or args.all_mutations):
        return _fail("choose either --id or --mandatory/--all, not both")
    if args.mandatory and args.all_mutations:
        return _fail("--mandatory and --all are mutually exclusive")
    if args.ids:
        selection = {"kind": "ids", "ids": list(args.ids)}
    elif args.all_mutations:
        selection = {"kind": "all"}
    else:
        selection = {"kind": "mandatory"}
    output_dir = (
        Path(args.output_dir) if args.output_dir else repo / "target" / "verification-evidence"
    )
    try:
        return run_mutations(
            repo,
            selection,
            verus_run,
            args.cargo or os.environ.get("CARGO", "cargo"),
            output_dir,
            args.timeout_verus,
            args.timeout_cargo,
        )
    except VerificationError as error:
        return _fail(str(error))


def build_parser() -> argparse.ArgumentParser:
    """Build the argument parser."""
    parser = argparse.ArgumentParser(prog="verification_gate.py")
    subparsers = parser.add_subparsers(dest="subcommand", required=True)
    manifest = subparsers.add_parser("check-manifest")
    manifest.add_argument("--repo-root", default=".")
    manifest.set_defaults(handler=_check_manifest)
    classify = subparsers.add_parser("classify")
    classify.add_argument("--repo-root", default=".")
    classify.add_argument("--expect", choices=("verified", "expected_rejection"), required=True)
    classify.add_argument("--module", required=True)
    classify.add_argument("--obligation", default="")
    classify.add_argument("--obligation-text", default="")
    classify.add_argument("--expected-verified", type=int)
    classify.add_argument("--expected-errors", type=int)
    classify.add_argument("--expected-file", default="")
    classify.add_argument("--timeout", type=float, default=900.0)
    classify.add_argument("--log", default="")
    classify.add_argument("command", nargs=argparse.REMAINDER)
    classify.set_defaults(handler=_classify)
    mutate = subparsers.add_parser("mutate")
    mutate.add_argument("--repo-root", default=".")
    mutate.add_argument("--mandatory", action="store_true")
    mutate.add_argument("--all", dest="all_mutations", action="store_true")
    mutate.add_argument("--id", dest="ids", action="append", default=[])
    mutate.add_argument("--verus-run", default="")
    mutate.add_argument("--cargo", default="")
    mutate.add_argument("--output-dir", default="")
    mutate.add_argument("--timeout-verus", type=float, default=900.0)
    mutate.add_argument("--timeout-cargo", type=float, default=1200.0)
    mutate.set_defaults(handler=_mutate)
    return parser


def main(argv: list[str] | None = None) -> int:
    """Run the selected subcommand."""
    if sys.version_info < (3, 11):
        return _fail("Python 3.11 or later is required for tomllib")
    script_dir = Path(__file__).resolve().parent
    if str(script_dir) not in sys.path:
        sys.path.insert(0, str(script_dir))
    parser = build_parser()
    args = parser.parse_args(argv)
    return args.handler(args)


if __name__ == "__main__":
    raise SystemExit(main())