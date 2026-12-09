"""Validate the manifest's mutation, trust, evidence, child, and ledger records.

These checks are about the records themselves: that a mutation targets exactly
one occurrence of a real file and conserves the module's item total, that the
trust inventory matches the proof tree and the current pins, that each
recorded result is attributable to a revision, that a behavioural child cannot
be marked proven without a reviewed proven claim, and that the ledger's claim
IDs equal the manifest's non-open claims.
"""

from __future__ import annotations

import re
from pathlib import Path

from verification_common import CLAIM_ID, is_full_revision, read_text


class RecordsChecker:
    """Validate recorded evidence, mutation controls, trust, and the ledger."""

    def __init__(self, repo: Path, data: dict, claim_index: dict, category) -> None:
        """Store the repository, manifest, and the caller's claim lookup."""
        self.repo = repo
        self.data = data
        self.claim_index = claim_index
        self.category = category
        self.problems: list[str] = []

    def check(self) -> list[str]:
        """Return every record and ledger problem found."""
        self._check_mutations()
        self._check_trust_entries()
        self._check_evidence()
        self._check_children()
        self._check_ledger()
        self._check_fixture_copy()
        return self.problems

    def _problem(self, message: str) -> None:
        """Record one problem."""
        self.problems.append(message)

    def _check_mutations(self) -> None:
        """Check mutation fields, uniqueness, targets, and recorded evidence."""
        witness_index = {entry.get("id"): entry for entry in self.data.get("witness", [])}
        evidence_index = {entry.get("id"): entry for entry in self.data.get("evidence", [])}
        mandatory = [
            entry for entry in self.data.get("mutation", []) if entry.get("mandatory") is True
        ]
        if len(mandatory) != 1:
            self._problem(
                "manifest: exactly one mutation must be mandatory in continuous integration"
            )
        elif mandatory[0].get("id") != "selector-fragment-guard-dropped":
            self._problem(
                "manifest: the mandatory mutation must be selector-fragment-guard-dropped"
            )
        for mutation in self.data.get("mutation", []):
            self._check_mutation(mutation, witness_index, evidence_index)

    def _check_mutation(self, mutation: dict, witness_index: dict, evidence_index: dict) -> None:
        """Check one mutation record."""
        mutation_id = mutation.get("id", "<unknown>")
        if mutation.get("claim") not in self.claim_index:
            self._problem(f"manifest: mutation {mutation_id} names unknown claim")
        for field in (
            "file",
            "find",
            "replace",
            "expected_obligation_text",
            "expected_location_file",
        ):
            if not isinstance(mutation.get(field), str) or not mutation[field]:
                self._problem(f"manifest: mutation {mutation_id} is missing {field}")
        source = self.repo / str(mutation.get("file", ""))
        if not source.is_file():
            self._problem(f"manifest: mutation {mutation_id} file {source} is missing")
        elif isinstance(mutation.get("find"), str):
            count = read_text(source).count(mutation["find"])
            if count != 1:
                self._problem(
                    f"manifest: mutation {mutation_id} target matched {count} times in "
                    f"{mutation['file']}; it must match exactly once"
                )
        self._check_expected_counts(mutation, mutation_id)
        if mutation.get("expected_location_symbol"):
            self._check_symbol(mutation["expected_location_symbol"], mutation_id)
        for reference in mutation.get("cargo_witnesses", []) or []:
            witness = witness_index.get(reference)
            if witness is None:
                self._problem(
                    f"manifest: mutation {mutation_id} references unknown witness {reference}"
                )
            elif "cargo_filter" not in witness:
                self._problem(
                    f"manifest: mutation {mutation_id} witness {reference} has no cargo filter"
                )
        evidence = evidence_index.get(mutation.get("recorded_evidence"))
        if evidence is None:
            self._problem(f"manifest: mutation {mutation_id} names no recorded evidence")
        elif evidence.get("recorded_result") != "expected_rejection":
            self._problem(
                f"manifest: mutation {mutation_id} evidence must record expected_rejection"
            )
        self._check_auxiliary_edits(mutation)

    def _check_expected_counts(self, mutation: dict, mutation_id: str) -> None:
        """Require the recorded counts to be integers that conserve the total."""
        for field in ("expected_verified", "expected_errors"):
            if not isinstance(mutation.get(field), int):
                self._problem(f"manifest: mutation {mutation_id} is missing integer {field}")
        module = next(
            (
                entry
                for entry in self.data.get("module", [])
                if entry.get("path") == mutation.get("proof_module")
            ),
            None,
        )
        if (
            module is not None
            and isinstance(mutation.get("expected_verified"), int)
            and isinstance(mutation.get("expected_errors"), int)
            and mutation["expected_verified"] + mutation["expected_errors"]
            != module.get("proof_total")
        ):
            self._problem(f"manifest: mutation {mutation_id} must conserve the module proof_total")

    def _check_symbol(self, symbol: str, owner: str) -> None:
        """Report when a named symbol is not declared anywhere in `src/`."""
        pattern = re.compile(rf"\bfn\s+{re.escape(symbol)}\s*(?:<[^>]*>)?\s*[<(]")
        for path in sorted((self.repo / "src").rglob("*.rs")):
            if pattern.search(read_text(path)):
                return
        self._problem(f"manifest: {owner} names no declared symbol {symbol!r} under src/")

    def _check_auxiliary_edits(self, mutation: dict) -> None:
        """Check the named auxiliary edits that accompany a compile gate."""
        compile_gate = mutation.get("compile_gate_file")
        auxiliary = mutation.get("auxiliary", [])
        if compile_gate and not auxiliary:
            self._problem(
                f"manifest: mutation {mutation.get('id')} has a compile gate but no auxiliary edits"
            )
        for edit in auxiliary:
            edit_id = edit.get("id", "<unknown>")
            if edit.get("kind") not in {"replace", "remove_block"}:
                self._problem(f"manifest: auxiliary edit {edit_id} has unknown kind")
            for field in ("file", "description"):
                if not isinstance(edit.get(field), str) or not edit[field].strip():
                    self._problem(f"manifest: auxiliary edit {edit_id} is missing {field}")
            if edit.get("kind") == "remove_block":
                self._check_remove_block(edit, edit_id)
            elif edit.get("kind") == "replace":
                self._check_replace_edit(edit, edit_id)

    def _check_remove_block(self, edit: dict, edit_id: str) -> None:
        """Check a remove-block edit's markers and target file."""
        for field in ("start", "end"):
            if not isinstance(edit.get(field), str) or not edit[field]:
                self._problem(f"manifest: auxiliary edit {edit_id} is missing {field}")
        source = self.repo / str(edit.get("file", ""))
        if not source.is_file():
            return
        body = read_text(source)
        for field in ("start", "end"):
            if isinstance(edit.get(field), str) and body.count(edit[field]) != 1:
                self._problem(
                    f"manifest: auxiliary edit {edit_id} {field} marker must occur exactly once"
                )

    def _check_replace_edit(self, edit: dict, edit_id: str) -> None:
        """Check a replace edit's target file and unique find text."""
        source = self.repo / str(edit.get("file", ""))
        if source.is_file() and isinstance(edit.get("find"), str):
            count = read_text(source).count(edit["find"])
            if count != 1:
                self._problem(f"manifest: auxiliary edit {edit_id} target matched {count} times")

    def _check_trust_entries(self) -> None:
        """Check the trust inventory's recorded fields and pins."""
        for trust in self.data.get("trust", []):
            trust_id = trust.get("id", "<unknown>")
            if trust.get("asserts_obligation") is not False:
                self._problem(f"manifest: trust {trust_id} must record asserts_obligation = false")
            for field in ("kind", "dependency", "justification", "reviewed_by", "open_item"):
                if not isinstance(trust.get(field), str) or not trust[field].strip():
                    self._problem(f"manifest: trust {trust_id} is missing {field}")
            if trust.get("kind") not in {"local", "external"}:
                self._problem(
                    f"manifest: trust {trust_id} has unknown kind {trust.get('kind')!r}"
                )
            if trust.get("kind") == "local":
                for field in ("file", "symbol", "construct"):
                    if not isinstance(trust.get(field), str) or not trust[field].strip():
                        self._problem(f"manifest: local trust {trust_id} is missing {field}")
            self._check_pin(trust, trust_id)

    def _check_pin(self, trust: dict, trust_id: str) -> None:
        """Require the recorded pin value to be present in its pin file."""
        pin_file = trust.get("pin_file")
        pin_value = trust.get("pin_value")
        if not isinstance(pin_file, str) or not isinstance(pin_value, str):
            self._problem(f"manifest: trust {trust_id} must record pin_file and pin_value")
            return
        path = self.repo / pin_file
        if not path.exists():
            self._problem(f"manifest: trust {trust_id} names missing pin file {pin_file}")
            return
        if pin_value not in read_text(path):
            self._problem(f"manifest: trust {trust_id} pin {pin_value!r} is absent from {pin_file}")

    def _check_evidence(self) -> None:
        """Check evidence fields and their recorded revisions."""
        mutation_ids = {entry.get("id") for entry in self.data.get("mutation", [])}
        for evidence in self.data.get("evidence", []):
            evidence_id = evidence.get("id", "<unknown>")
            if evidence.get("kind") not in {
                "verus_baseline",
                "verus_control",
                "mutation_control",
            }:
                self._problem(f"manifest: evidence {evidence_id} has unknown kind")
            if not is_full_revision(str(evidence.get("source_revision", ""))):
                self._problem(
                    f"manifest: evidence {evidence_id} source_revision must be a full SHA"
                )
            for field in ("recorded_result", "pin", "recorded_at"):
                if not isinstance(evidence.get(field), str) or not evidence[field].strip():
                    self._problem(f"manifest: evidence {evidence_id} is missing {field}")
            for reference in evidence.get("claims", []) or []:
                if reference not in self.claim_index:
                    self._problem(
                        f"manifest: evidence {evidence_id} names unknown claim {reference}"
                    )
            mutation = evidence.get("mutation")
            if mutation is not None and mutation not in mutation_ids:
                self._problem(
                    f"manifest: evidence {evidence_id} names unknown mutation {mutation}"
                )

    def _check_children(self) -> None:
        """Require a reviewed proven claim before a behavioural child is proven."""
        issues: set[int] = set()
        for child in self.data.get("behavioural_child", []):
            issue = child.get("issue")
            if not isinstance(issue, int) or issue <= 0:
                self._problem("manifest: behavioural child has no issue number")
                continue
            if issue in issues:
                self._problem(f"manifest: duplicate behavioural child issue {issue}")
            issues.add(issue)
            self._check_child(child, issue)
        expected = {158, 159, 160, 161, 162, 163, 164, 165, 166, 167}
        if issues != expected:
            self._problem(
                "manifest: behavioural children must record issues 158-167; "
                f"found {sorted(issues)}"
            )

    def _check_child(self, child: dict, issue: int) -> None:
        """Check one behavioural child's status and linked claims."""
        status = child.get("status")
        if status not in {"open", "sampled", "proven"}:
            self._problem(f"manifest: behavioural child {issue} has unknown status {status!r}")
            return
        claims = child.get("claims", []) or []
        if not claims:
            self._problem(f"manifest: behavioural child {issue} links no claim")
        for reference in claims:
            if reference not in self.claim_index:
                self._problem(
                    f"manifest: behavioural child {issue} names unknown claim {reference}"
                )
        present = [self.claim_index[reference] for reference in claims if reference in self.claim_index]
        if status == "proven":
            reviewed = [
                claim
                for claim in present
                if self.category(claim) == "proven" and claim.get("reviewed_by")
            ]
            if not reviewed:
                self._problem(
                    f"manifest: behavioural child {issue} is proven without a reviewed proven claim"
                )
        if status == "sampled" and not any(
            self.category(claim) == "sampled" for claim in present
        ):
            self._problem(
                f"manifest: behavioural child {issue} is sampled without a sampled claim"
            )
        if status == "open":
            for claim in present:
                if self.category(claim) not in {"open", "sampled"}:
                    self._problem(
                        f"manifest: open behavioural child {issue} links "
                        f"{self.category(claim)} claim {claim.get('id')}; a proven claim "
                        "must be reviewed before the child leaves open"
                    )

    def _check_ledger(self) -> None:
        """Compare ledger claim IDs with the manifest's non-open claim IDs."""
        ledger = read_text(self.repo / "docs" / "verification.md")
        ledger_ids = ledger_claim_ids(ledger)
        expected = {
            claim_id
            for claim_id, claim in self.claim_index.items()
            if self.category(claim) != "open"
        }
        for identifier in sorted(ledger_ids - expected):
            self._problem(f"manifest: ledger ID {identifier} is not a non-open manifest claim")
        for identifier in sorted(expected - ledger_ids):
            self._problem(f"manifest: claim {identifier} has no ledger row")
        if len(ledger_ids) != len(expected):
            self._problem(
                "manifest: ledger IDs and non-open claim IDs differ in size "
                f"({len(ledger_ids)} vs {len(expected)})"
            )

    def _check_fixture_copy(self) -> None:
        """Require the ledger and its test fixture to stay byte-identical."""
        ledger = read_text(self.repo / "docs" / "verification.md")
        fixture = read_text(self.repo / "tests" / "data" / "verification_ledger" / "real.md")
        if ledger != fixture:
            self._problem(
                "manifest: tests/data/verification_ledger/real.md must be a byte copy of "
                "docs/verification.md; re-copy it after editing the ledger"
            )


def ledger_claim_ids(ledger: str) -> set[str]:
    """Return the claim IDs in the ledger's first table column.

    The claim table starts at the `## Claim ledger` heading and continues while
    lines begin with a pipe. Header and separator rows carry no ID. A row whose
    first cell carries no recognized ID is reported by the caller as a missing
    claim rather than silently skipped.
    """
    identifiers: set[str] = set()
    in_table = False
    for line in ledger.splitlines():
        if line.startswith("## Claim ledger"):
            in_table = True
            continue
        if not in_table:
            continue
        if not line.startswith("|"):
            if identifiers:
                break
            continue
        cell = line.split("|")[1].strip()
        candidate = cell.strip("`").strip()
        if CLAIM_ID.fullmatch(candidate):
            identifiers.add(candidate)
    return identifiers