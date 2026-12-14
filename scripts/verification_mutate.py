"""Run revision-attributed mutation controls in isolated archive copies.

Each control mutates only a production-used shared body, leaves the
specification unchanged, and requires the verifier to reject the defect for
the recorded obligation at the recorded function. For selector mutations the
Cargo leg first requires the module-level const self-check to fail, then
removes only that self-check with a named auxiliary edit and requires every
recorded production witness to fail. A witness that passes is reported as
`production_bypass`.

The source tree is exported with `git archive <resolved HEAD>`, and the
manifest, pins, witnesses, and mutation records are read from that archive, so
the evidence and the tested inputs describe one revision. The pre-provisioned
`.verus/` tree is linked into the copy and `--no-install-missing` is required,
so a control never installs a prover. Temporary roots are removed in
`finally`; logs and a JSON evidence record are retained in the output
directory. A failed attempt removes any previous success record before it
starts, so a stale report cannot be collected as the current result.
"""

from __future__ import annotations

import json
import shutil
import tempfile
from dataclasses import dataclass
from pathlib import Path

from verification_archive import export_revision, link_verus, pins
from verification_classify import Expectation
from verification_common import VerificationError, command_prefix, git_head, read_text
from verification_manifest import load_manifest
from verification_recorders import (
    LegResult,
    apply_replace,
    cargo_baseline,
    cargo_leg,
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
    selection: dict,
    verus_run: str,
    cargo: str,
    output_dir: Path,
    timeout_verus: float = 900.0,
    timeout_cargo: float = 1800.0,
) -> int:
    """Run the selected mutations and return a process exit status."""
    output_dir.mkdir(parents=True, exist_ok=True)
    evidence_path = output_dir / "verification-evidence.json"
    evidence_path.unlink(missing_ok=True)
    logs_dir = output_dir / "logs"
    shutil.rmtree(logs_dir, ignore_errors=True)
    logs_dir.mkdir(parents=True, exist_ok=True)
    verus_argv = command_prefix(verus_run)
    if "--no-install-missing" not in verus_argv:
        raise VerificationError(
            "--verus-run must include --no-install-missing; a control never installs a prover"
        )
    head = git_head(repo)
    root = Path(tempfile.mkdtemp(prefix="mapsplice-verification-"))
    try:
        export_revision(repo, root, head)
        link_verus(repo, root)
        data = load_manifest(root)
        archived_runner = read_text(root / "tools" / "rust-prover-tools" / "REF").strip()
        if archived_runner not in verus_run:
            raise VerificationError(
                "the runner in --verus-run does not match tools/rust-prover-tools/REF in the "
                "exported revision"
            )
        selections = _select(data, selection, root)
        return _run_in_root(
            root,
            data,
            selections,
            head,
            verus_argv,
            cargo,
            logs_dir,
            evidence_path,
            timeout_verus,
            timeout_cargo,
        )
    except KeyboardInterrupt:
        _write_json(
            evidence_path,
            {
                "schema": 1,
                "status": "interrupted",
                "source_revision": head,
                "pins": pins(root),
            },
        )
        return 130
    except VerificationError as error:
        _write_json(
            evidence_path,
            {
                "schema": 1,
                "status": "failed",
                "source_revision": head,
                "pins": pins(root),
                "error": str(error),
            },
        )
        raise
    finally:
        shutil.rmtree(root, ignore_errors=True)


def _write_record(
    path: Path, head: str, root: Path, status: str, error: str | None = None
) -> None:
    """Write a failure record, omitting pins the archive does not hold."""
    record: dict = {"schema": 1, "status": status, "source_revision": head}
    try:
        record["pins"] = _pins(root)
    except VerificationError:
        record["pins"] = {}
    if error is not None:
        record["error"] = error
    _write_json(path, record)


def _select(data: dict, selection: dict, root: Path) -> list[MutationSelection]:
    """Select mutations and their records from the archived revision."""
    mutations = [entry for entry in data.get("mutation", []) if isinstance(entry, dict)]
    kind = selection.get("kind")
    if kind == "ids":
        selected = []
        for identifier in selection.get("ids", []):
            match = next((entry for entry in mutations if entry.get("id") == identifier), None)
            if match is None:
                raise VerificationError(
                    f"no mutation is registered as {identifier!r} in revision {root.name}"
                )
            selected.append(match)
    elif kind == "all":
        selected = list(mutations)
    else:
        selected = [entry for entry in mutations if entry.get("mandatory") is True]
    if not selected:
        raise VerificationError("no mutation is selected")
    identifiers = [mutation.get("id") for mutation in selected]
    duplicates = sorted({value for value in identifiers if identifiers.count(value) > 1})
    if duplicates:
        raise VerificationError(f"duplicate mutation selection: {duplicates}")
    evidence_index = {entry.get("id"): entry for entry in data.get("evidence", [])}
    witness_index = {entry.get("id"): entry for entry in data.get("witness", [])}
    selections = []
    for mutation in selected:
        _require_inside(root, mutation.get("file"), f"mutation {mutation.get('id')} file")
        _require_inside(
            root,
            mutation.get("expected_location_file"),
            f"mutation {mutation.get('id')} expected location",
        )
        compile_gate = mutation.get("compile_gate_file")
        if compile_gate:
            _require_inside(root, compile_gate, f"mutation {mutation.get('id')} compile gate")
        for edit in mutation.get("auxiliary", []):
            _require_inside(
                root, edit.get("file"), f"auxiliary edit {edit.get('id')} file"
            )
        evidence = evidence_index.get(mutation.get("recorded_evidence"))
        if not isinstance(evidence, dict):
            raise VerificationError(
                f"mutation {mutation.get('id')} names unknown evidence "
                f"{mutation.get('recorded_evidence')!r}"
            )
        witnesses = []
        for reference in mutation.get("cargo_witnesses", []) or []:
            witness = witness_index.get(reference)
            if not isinstance(witness, dict):
                raise VerificationError(
                    f"mutation {mutation.get('id')} names unknown witness {reference}"
                )
            witnesses.append(witness)
        if mutation.get("mandatory") is True and not witnesses:
            raise VerificationError(
                f"mandatory mutation {mutation.get('id')} records no Cargo witness"
            )
        selections.append(MutationSelection(mutation, evidence, witnesses))
    return selections


def _require_inside(root: Path, path_text: object, owner: str) -> Path:
    """Require a manifest path to stay inside the exported archive."""
    if not isinstance(path_text, str) or not path_text:
        raise VerificationError(f"{owner} has no relative path")
    relative = Path(path_text)
    if relative.is_absolute() or ".." in relative.parts:
        raise VerificationError(f"{owner} path {path_text!r} must stay inside the archive")
    resolved = (root / relative).resolve()
    archive = root.resolve()
    if resolved != archive and archive not in resolved.parents:
        raise VerificationError(f"{owner} path {path_text!r} escapes the archive")
    return resolved


def _run_in_root(
    root: Path,
    data: dict,
    selections: list[MutationSelection],
    head: str,
    verus_argv: list[str],
    cargo: str,
    logs_dir: Path,
    evidence_path: Path,
    timeout_verus: float,
    timeout_cargo: float,
) -> int:
    """Run every selection and write the evidence record."""
    records: list[dict] = []
    failed = False
    for selection in selections:
        record = _run_one(
            root,
            data,
            selection,
            verus_argv,
            cargo,
            logs_dir,
            timeout_verus,
            timeout_cargo,
        )
        records.append(record)
        if not record["passed"]:
            failed = True
    _write_json(
        evidence_path,
        {
            "schema": 1,
            "status": "failed" if failed else "passed",
            "source_revision": head,
            "pins": pins(root),
            "mutations": records,
        },
    )
    return 1 if failed else 0


def _run_one(
    root: Path,
    data: dict,
    selection: MutationSelection,
    verus_argv: list[str],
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
    files = _mutated_files(root, mutation)
    pristine = {path: read_text(path) for path in files}
    try:
        baseline = verus_leg(
            root,
            verus_argv,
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
        apply_replace(
            _require_inside(root, mutation["file"], "mutation file"),
            mutation["find"],
            mutation["replace"],
        )
        proof = verus_leg(
            root,
            verus_argv,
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
        recorded = selection.evidence.get("recorded_result")
        if not proof.passed or proof.outcome != recorded:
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
        for path, text in pristine.items():
            path.write_text(text, encoding="utf-8")


def _mutated_files(root: Path, mutation: dict) -> list[Path]:
    """Return every archive path a mutation or its auxiliary edits touch."""
    names = {mutation["file"]}
    if mutation.get("compile_gate_file"):
        names.add(mutation["compile_gate_file"])
    for edit in mutation.get("auxiliary", []):
        names.add(edit["file"])
    return [
        _require_inside(root, name, f"mutation {mutation.get('id')} edited file")
        for name in sorted(names)
    ]


def _module(data: dict, path: str) -> dict:
    """Return the archived module entry for `path`."""
    for module in data.get("module", []):
        if isinstance(module, dict) and module.get("path") == path:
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