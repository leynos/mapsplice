"""Run revision-attributed mutation controls in isolated archive copies.

Each control mutates only a production-used shared body, leaves the
specification unchanged, and requires the verifier to reject the defect for
the recorded obligation at the recorded function. For selector mutations the
Cargo leg first requires the module-level const self-check to fail, then
removes only that self-check with a named auxiliary edit and requires every
recorded production witness to fail. A witness that passes is reported as
`production_bypass`.

The source tree is exported with `git archive HEAD`, so every outcome is
attributed to one revision. The pre-provisioned `.verus/` tree is linked into
the copy and `--no-install-missing` is required, so a control never installs a
prover. Temporary roots are removed in `finally`; logs and a JSON evidence
record are retained in the output directory.
"""

from __future__ import annotations

import json
import os
import shutil
import tempfile
from dataclasses import dataclass
from pathlib import Path

from verification_classify import Expectation
from verification_common import VerificationError, git_head, read_text, run_command
from verification_recorders import (
    LegResult,
    apply_replace,
    cargo_baseline,
    cargo_leg,
    digest,
    leg_evidence,
    verus_leg,
)


@dataclass
class MutationSelection:
    """The manifest mutation and its resolved evidence and witnesses."""

    mutation: dict
    evidence: dict
    witnesses: list[dict]


def run_mutations(
    repo: Path,
    data: dict,
    selected: list[dict],
    verus_run: str,
    cargo: str,
    output_dir: Path,
    timeout_verus: float = 900.0,
    timeout_cargo: float = 1200.0,
) -> int:
    """Run the selected mutations and return a process exit status."""
    if "--no-install-missing" not in verus_run:
        raise VerificationError(
            "--verus-run must include --no-install-missing; a control never installs a prover"
        )
    head = git_head(repo)
    evidence_index = {entry.get("id"): entry for entry in data.get("evidence", [])}
    witness_index = {entry.get("id"): entry for entry in data.get("witness", [])}
    selections = [
        MutationSelection(
            mutation=mutation,
            evidence=evidence_index[mutation["recorded_evidence"]],
            witnesses=[
                witness_index[reference] for reference in mutation.get("cargo_witnesses", [])
            ],
        )
        for mutation in selected
    ]
    output_dir.mkdir(parents=True, exist_ok=True)
    logs_dir = output_dir / "logs"
    logs_dir.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="mapsplice-verification-"))
    try:
        return _run_in_root(
            repo,
            data,
            selections,
            head,
            verus_run,
            cargo,
            root,
            logs_dir,
            output_dir,
            timeout_verus,
            timeout_cargo,
        )
    except KeyboardInterrupt:
        _write_json(
            output_dir / "verification-evidence.json",
            {
                "schema": 1,
                "status": "interrupted",
                "source_revision": head,
                "pins": _pins(repo, root),
            },
        )
        return 130
    finally:
        shutil.rmtree(root, ignore_errors=True)


def _run_in_root(
    repo: Path,
    data: dict,
    selections: list[MutationSelection],
    head: str,
    verus_run: str,
    cargo: str,
    root: Path,
    logs_dir: Path,
    output_dir: Path,
    timeout_verus: float,
    timeout_cargo: float,
) -> int:
    """Export HEAD, run every selection, and write the evidence record."""
    _export_head(repo, root)
    _link_verus(repo, root)
    records: list[dict] = []
    failed = False
    for selection in selections:
        record = _run_one(
            root,
            data,
            selection,
            verus_run,
            cargo,
            logs_dir,
            timeout_verus,
            timeout_cargo,
        )
        records.append(record)
        if not record["passed"]:
            failed = True
    evidence = {
        "schema": 1,
        "status": "failed" if failed else "passed",
        "source_revision": head,
        "pins": _pins(repo, root),
        "mutations": records,
    }
    _write_json(output_dir / "verification-evidence.json", evidence)
    return 1 if failed else 0


def _export_head(repo: Path, root: Path) -> None:
    """Export the tracked tree at HEAD into `root`."""
    archive = root / ".mapsplice-head.tar"
    result = run_command(
        ["git", "archive", "--format=tar", "--output", str(archive), "HEAD"], repo, 120
    )
    if result.returncode != 0:
        raise VerificationError(f"git archive failed: {result.output.strip()}")
    extract = run_command(["tar", "-xf", str(archive), "-C", str(root)], root, 120)
    if extract.returncode != 0:
        raise VerificationError(f"tar extraction failed: {extract.output.strip()}")
    archive.unlink()


def _link_verus(repo: Path, root: Path) -> None:
    """Link the pre-provisioned prover tree into the copy."""
    source = repo / ".verus"
    if not source.is_dir():
        raise VerificationError(
            f"{source} is not provisioned; run `make verus-install` before the mutation controls"
        )
    target = root / ".verus"
    if target.exists():
        return
    os.symlink(source, target, target_is_directory=True)


def _pins(repo: Path, root: Path) -> dict:
    """Return the pinned inputs and the solver identity for the evidence."""
    pins = {
        "verus": read_text(repo / "tools" / "verus" / "VERSION").strip(),
        "runner": read_text(repo / "tools" / "rust-prover-tools" / "REF").strip(),
    }
    z3 = root / ".verus" / "z3" / "z3"
    if z3.is_file():
        pins["z3_sha256"] = digest(z3.read_bytes())
    return pins


def _run_one(
    root: Path,
    data: dict,
    selection: MutationSelection,
    verus_run: str,
    cargo: str,
    logs_dir: Path,
    timeout_verus: float,
    timeout_cargo: float,
) -> dict:
    """Run one mutation control and return its evidence record."""
    mutation = selection.mutation
    mutation_id = mutation["id"]
    proof_module = mutation["proof_module"]
    module = _module(data, proof_module)
    files = _mutated_files(mutation)
    pristine = {name: read_text(root / name) for name in files}
    try:
        baseline = verus_leg(
            root,
            verus_run,
            proof_module,
            Expectation("verified", module["expected_verified"], 0, module["proof_total"]),
            timeout_verus,
        )
        _retain(logs_dir, f"{mutation_id}-baseline.log", baseline.log)
        if baseline.outcome != "verified":
            return _failed_record(mutation, selection.evidence, baseline)
        cargo_start = cargo_baseline(root, cargo, selection.witnesses, timeout_cargo)
        _retain(logs_dir, f"{mutation_id}-cargo-baseline.log", cargo_start.log)
        if not cargo_start.passed:
            return _failed_record(mutation, selection.evidence, cargo_start)
        apply_replace(root / mutation["file"], mutation["find"], mutation["replace"])
        proof = verus_leg(
            root,
            verus_run,
            proof_module,
            Expectation(
                "expected_rejection",
                mutation["expected_verified"],
                mutation["expected_errors"],
                module["proof_total"],
                obligation_text=mutation["expected_obligation_text"],
                location_file=mutation["expected_location_file"],
                location_symbol=mutation.get("expected_location_symbol", ""),
            ),
            timeout_verus,
        )
        _retain(logs_dir, f"{mutation_id}-verus.log", proof.log)
        if proof.outcome != selection.evidence.get("recorded_result"):
            return _failed_record(mutation, selection.evidence, proof)
        production = cargo_leg(root, cargo, mutation, selection.witnesses, timeout_cargo)
        _retain(logs_dir, f"{mutation_id}-cargo.log", production.log)
        if not production.passed:
            return _failed_record(mutation, selection.evidence, production)
        return {
            "id": mutation_id,
            "claim": mutation["claim"],
            "passed": True,
            "diff": {
                "file": mutation["file"],
                "find": mutation["find"],
                "replace": mutation["replace"],
            },
            "verus": leg_evidence(proof),
            "cargo": leg_evidence(production),
            "auxiliary": [edit["id"] for edit in mutation.get("auxiliary", [])],
        }
    finally:
        for name, text in pristine.items():
            (root / name).write_text(text, encoding="utf-8")


def _mutated_files(mutation: dict) -> list[str]:
    """Return every file a mutation or its auxiliary edits touch."""
    names = {mutation["file"]}
    if mutation.get("compile_gate_file"):
        names.add(mutation["compile_gate_file"])
    for edit in mutation.get("auxiliary", []):
        names.add(edit["file"])
    return sorted(names)


def _module(data: dict, path: str) -> dict:
    """Return the module entry for `path`."""
    for module in data.get("module", []):
        if module.get("path") == path:
            return module
    raise VerificationError(f"mutation names unregistered proof module {path}")


def _failed_record(mutation: dict, evidence: dict, leg: LegResult) -> dict:
    """Build a failed evidence record."""
    return {
        "id": mutation["id"],
        "claim": mutation["claim"],
        "passed": False,
        "diff": {
            "file": mutation["file"],
            "find": mutation["find"],
            "replace": mutation["replace"],
        },
        "failure": leg_evidence(leg),
        "recorded_result": evidence.get("recorded_result"),
    }


def _retain(directory: Path, name: str, log: str) -> None:
    """Write one captured log with a closed descriptor.

    The output directory is recreated first: a host cleanup may remove
    `target/` while a control is running, and losing evidence because of that
    would hide the very outcome the control exists to report.
    """
    directory.mkdir(parents=True, exist_ok=True)
    with (directory / name).open("w", encoding="utf-8") as handle:
        handle.write(log)


def _write_json(path: Path, payload: dict) -> None:
    """Write one JSON evidence record with a closed descriptor."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8") as handle:
        json.dump(payload, handle, indent=2, sort_keys=True)
        handle.write("\n")