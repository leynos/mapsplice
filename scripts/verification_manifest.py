"""Load and validate the obligation manifest's shape, claims, and witnesses.

The manifest states each claim's identity, evidence category, proof entry
point, shared body, production wiring, witnesses, negative controls, trust
dependencies, recorded result, and review status. This module checks the
schema, the claims, and the witnesses. The recorded mutation, trust, evidence,
child, and ledger checks live in [`verification_records`]; the linkage checks
live in [`verification_linkage`]; the command-line entry point is
`scripts/verification_gate.py`.
"""

from __future__ import annotations

import re
import tomllib
from pathlib import Path

from verification_common import CLAIM_ID, VerificationError
from verification_records import RecordsChecker
from verification_schema import (
    CATEGORY_FIELDS,
    EVIDENCE_ID,
    MUTATION_ID,
    PROOF_FIELDS,
    PROVEN_FIELDS,
    RECORDED_RESULTS,
    RESULT_CLASSES,
    SCHEMA_VERSION,
    WITNESS_ID,
)

def _string_list(value: object) -> list[str]:
    """Return the string elements of a manifest list, ignoring other values."""
    if not isinstance(value, list):
        return []
    return [element for element in value if isinstance(element, str)]


def _non_string_elements(value: object) -> list[object]:
    """Return the elements of a manifest list that are not strings."""
    if not isinstance(value, list):
        return []
    return [element for element in value if not isinstance(element, str)]


def manifest_path(repo: Path) -> Path:
    """Return the obligation manifest path inside `repo`."""
    return repo / "verus" / "obligations.toml"


def load_manifest(repo: Path) -> dict:
    """Load the obligation manifest.

    Raises:
        VerificationError: The manifest is absent or not valid TOML.
    """
    path = manifest_path(repo)
    try:
        with path.open("rb") as handle:
            return tomllib.load(handle)
    except OSError as error:
        raise VerificationError(f"cannot read obligation manifest {path}: {error}") from error
    except tomllib.TOMLDecodeError as error:
        raise VerificationError(f"invalid TOML in {path}: {error}") from error


def duplicate_ids(entries: list[dict], field: str = "id") -> list[str]:
    """Return every repeated `field` value in `entries`, once each."""
    seen: set[str] = set()
    duplicates: list[str] = []
    for entry in entries:
        if not isinstance(entry, dict):
            continue
        value = entry.get(field)
        if not isinstance(value, str):
            continue
        if value in seen and value not in duplicates:
            duplicates.append(value)
        seen.add(value)
    return duplicates


class ManifestChecker:
    """Validate the manifest's schema, claims, witnesses, and records."""

    def __init__(self, repo: Path, data: dict) -> None:
        """Store the repository root and parsed manifest."""
        self.repo = repo
        self.data = data
        self.problems: list[str] = []
        self.fatal = False

    def check(self) -> list[str]:
        """Return every manifest and ledger problem found."""
        self._check_shape()
        self._check_result_classes()
        if self.fatal:
            return self.problems
        self._check_claims()
        self._check_witnesses()
        self.problems.extend(
            RecordsChecker(self.repo, self.data, self._claim_index(), self._category).check()
        )
        return self.problems

    def _problem(self, message: str) -> None:
        """Record one problem."""
        self.problems.append(message)

    def _check_shape(self) -> None:
        """Check the schema version and required table families."""
        if self.data.get("schema") != SCHEMA_VERSION:
            self.fatal = True
            self._problem(
                f"manifest: schema must be {SCHEMA_VERSION}, found {self.data.get('schema')!r}"
            )
        for family in ("module", "claim", "witness", "mutation", "trust", "evidence"):
            entries = self.data.get(family)
            if not isinstance(entries, list):
                self.fatal = True
                self._problem(f"manifest: table family {family!r} must be an array of tables")
                continue
            for entry in entries:
                if not isinstance(entry, dict):
                    self.fatal = True
                    self._problem(
                        f"manifest: every {family} entry must be a table, found {entry!r}"
                    )
        for family, pattern in (
            ("claim", CLAIM_ID),
            ("witness", WITNESS_ID),
            ("evidence", EVIDENCE_ID),
            ("mutation", MUTATION_ID),
        ):
            entries = self.data.get(family, [])
            for duplicate in duplicate_ids(entries):
                self._problem(f"manifest: duplicate {family} ID {duplicate}")
            for entry in entries:
                if not isinstance(entry, dict):
                    continue
                identifier = entry.get("id")
                if not isinstance(identifier, str) or not pattern.fullmatch(identifier):
                    self._problem(f"manifest: malformed {family} ID {identifier!r}")

    def _check_result_classes(self) -> None:
        """Require the manifest's class-to-category map to be the fixed map."""
        mapping = self.data.get("result_classes")
        if mapping != RESULT_CLASSES:
            self._problem(
                "manifest: result_classes must map exactly the eight documented result classes"
            )

    def _claims(self) -> list[dict]:
        """Return the claim entries, ignoring a malformed family."""
        return [claim for claim in self.data.get("claim", []) if isinstance(claim, dict)]

    def _claim_index(self) -> dict[str, dict]:
        """Return claims keyed by ID."""
        return {
            claim.get("id"): claim
            for claim in self._claims()
            if isinstance(claim.get("id"), str)
        }

    def _category(self, claim: dict) -> str | None:
        """Return the evidence category for a claim, or None when unknown."""
        value = claim.get("result_class")
        if not isinstance(value, str):
            return None
        return RESULT_CLASSES.get(value)

    def _check_claims(self) -> None:
        """Check claim fields, categories, review status, and references."""
        witness_ids = {entry.get("id") for entry in self.data.get("witness", [])}
        witness_owners = {
            entry.get("id"): [entry.get("claim"), *_string_list(entry.get("also_supports"))]
            for entry in self.data.get("witness", [])
            if isinstance(entry, dict)
        }
        mutation_ids = {entry.get("id") for entry in self.data.get("mutation", [])}
        trust_ids = {entry.get("id") for entry in self.data.get("trust", [])}
        evidence_ids = {entry.get("id") for entry in self.data.get("evidence", [])}
        for claim in self._claims():
            claim_id = claim.get("id", "<unknown>")
            category = self._category(claim)
            if category is None:
                self._problem(
                    f"manifest: claim {claim_id} has unknown result class "
                    f"{claim.get('result_class')!r}"
                )
                continue
            self._check_claim_common(claim, claim_id)
            if category == "proven":
                self._check_proven_claim(claim, claim_id)
            else:
                self._check_unproven_claim(claim, claim_id, category)
            self._check_references(
                claim, claim_id, witness_owners, mutation_ids, trust_ids, evidence_ids
            )

    def _check_references(
        self,
        claim: dict,
        claim_id: str,
        witness_owners: dict,
        mutation_ids: set,
        trust_ids: set,
        evidence_ids: set,
    ) -> None:
        """Require every referenced witness, mutation, trust entry, and evidence."""
        for field in ("witnesses", "mutations", "trust_dependencies", "evidence"):
            for element in _non_string_elements(claim.get(field)):
                self._problem(
                    f"manifest: claim {claim_id} field {field} holds a non-string element "
                    f"{element!r}"
                )
        for reference in _string_list(claim.get("witnesses")):
            owners = witness_owners.get(reference)
            if owners is None:
                self._problem(f"manifest: claim {claim_id} references unknown witness {reference}")
            elif claim_id not in owners:
                self._problem(
                    f"manifest: claim {claim_id} references witness {reference}, which does not "
                    f"name it among {owners!r}"
                )
        for reference in _string_list(claim.get("mutations")):
            if reference not in mutation_ids:
                self._problem(f"manifest: claim {claim_id} references unknown mutation {reference}")
        for reference in _string_list(claim.get("trust_dependencies")):
            if reference not in trust_ids:
                self._problem(
                    f"manifest: claim {claim_id} references unknown trust entry {reference}"
                )
        for reference in _string_list(claim.get("evidence")):
            if reference not in evidence_ids:
                self._problem(
                    f"manifest: claim {claim_id} references unknown evidence {reference}"
                )

    def _check_claim_common(self, claim: dict, claim_id: str) -> None:
        """Check fields every claim carries whatever its category."""
        if not isinstance(claim.get("title"), str) or not claim["title"].strip():
            self._problem(f"manifest: claim {claim_id} has no title")
        review = claim.get("reviewed_by")
        category = self._category(claim)
        if category == "open":
            if review != "":
                self._problem(f"manifest: open claim {claim_id} must have an empty reviewed_by")
        elif not isinstance(review, str) or not review.strip():
            self._problem(f"manifest: claim {claim_id} is not open but has no reviewed_by")
        if claim.get("recorded_result") != RECORDED_RESULTS.get(category):
            self._problem(
                f"manifest: claim {claim_id} recorded_result must be "
                f"{RECORDED_RESULTS.get(category)!r} for its evidence category"
            )
        for field in PROOF_FIELDS:
            present = field in claim and claim[field] not in (None, "", [])
            if category != "proven" and present:
                self._problem(
                    f"manifest: {category} claim {claim_id} must not carry proof field {field}"
                )
        completion = claim.get("completion_issue")
        if category in {"open", "sampled"} and completion is not None:
            if not isinstance(completion, int) or completion <= 0:
                self._problem(
                    f"manifest: claim {claim_id} completion_issue must be a positive issue number"
                )

    def _check_proven_claim(self, claim: dict, claim_id: str) -> None:
        """Check the fields and recorded evidence of a proven claim."""
        for field in PROVEN_FIELDS:
            if field not in claim:
                self.fatal = True
                self._problem(
                    f"manifest: proven claim {claim_id} is missing required field {field}"
                )
        for field in (
            "executable_file",
            "executable_function",
            "shared_body_file",
            "shared_macro",
            "proof_module",
            "proof_include",
            "proof_expansion",
            "production_module",
            "production_include",
            "production_expansion",
            "production_registration",
            "production_registration_marker",
            "specification_function",
            "ensures_file",
            "ensures_contains",
        ):
            value = claim.get(field)
            if not isinstance(value, str) or not value.strip():
                self.fatal = True
                self._problem(
                    f"manifest: proven claim {claim_id} field {field} must be a non-blank string"
                )
        for field in ("witnesses", "evidence", "production_callers", "theorems", "prerequisites"):
            if not isinstance(claim.get(field), list):
                self._problem(f"manifest: proven claim {claim_id} field {field} must be a list")
        if not claim.get("witnesses"):
            self._problem(f"manifest: proven claim {claim_id} has no witnesses")
        if not claim.get("evidence"):
            self._problem(f"manifest: proven claim {claim_id} has no recorded evidence")
        if claim.get("theorems") == [] and not claim.get("ensures_contains"):
            self._problem(
                f"manifest: proven claim {claim_id} names no theorem and no ensures obligation"
            )
        callers = claim.get("production_callers", [])
        if not isinstance(callers, list):
            self._problem(f"manifest: proven claim {claim_id} production_callers must be a list")
        else:
            for caller in callers:
                if not isinstance(caller, dict):
                    self._problem(
                        f"manifest: claim {claim_id} production_caller {caller!r} is not a table"
                    )
                    continue
                self._check_caller(claim, claim_id, caller)

    def _check_caller(self, claim: dict, claim_id: str, caller: dict) -> None:
        """Check one production caller's fields and review-aid marker."""
        for field in ("file", "function"):
            if not isinstance(caller.get(field), str) or not caller[field].strip():
                self._problem(f"manifest: claim {claim_id} caller is missing {field}")
        if caller.get("review_aid") is not True:
            self._problem(
                f"manifest: claim {claim_id} caller {caller.get('function')!r} must be "
                "marked review_aid = true; a name match is not a call-graph proof"
            )

    def _check_unproven_claim(self, claim: dict, claim_id: str, category: str) -> None:
        """Check the category-specific fields of a non-proven claim."""
        for field in CATEGORY_FIELDS[category]:
            if field not in claim or claim[field] in (None, "", []):
                self._problem(
                    f"manifest: {category} claim {claim_id} is missing required field {field}"
                )
        if category in {"type_enforced", "checked_output", "sampled"}:
            for field in ("executable_file", "executable_function"):
                if not isinstance(claim.get(field), str) or not claim[field].strip():
                    self._problem(
                        f"manifest: {category} claim {claim_id} is missing required field {field}"
                    )
        if category == "type_enforced":
            self._check_type_enforced(claim, claim_id)
        if category in {"checked_output", "sampled"} and not claim.get("witnesses"):
            self._problem(f"manifest: {category} claim {claim_id} has no witnesses")

    def _check_type_enforced(self, claim: dict, claim_id: str) -> None:
        """Require a complete compile-time self-check record."""
        enforced = claim.get("type_enforced_by")
        if not isinstance(enforced, dict) or not all(
            isinstance(enforced.get(field), str) and enforced[field].strip()
            for field in ("file", "contains", "description")
        ):
            self._problem(
                f"manifest: type-enforced claim {claim_id} needs a complete type_enforced_by table"
            )

    def _check_witnesses(self) -> None:
        """Check witness identity, references, and mutation-use annotations."""
        claim_ids = set(self._claim_index())
        for witness in self.data.get("witness", []):
            if isinstance(witness, dict):
                self._check_witness(witness, claim_ids)

    def _check_witness(self, witness: dict, claim_ids: set) -> None:
        """Check one witness record."""
        witness_id = witness.get("id", "<unknown>")
        if witness.get("claim") not in claim_ids:
            self._problem(
                f"manifest: witness {witness_id} names unknown claim {witness.get('claim')!r}"
            )
        if witness.get("kind") not in {"integration", "golden", "unit", "property"}:
            self._problem(
                f"manifest: witness {witness_id} has unknown kind {witness.get('kind')!r}"
            )
        if witness.get("attribute") not in {"test", "rstest", "proptest"}:
            self._problem(
                f"manifest: witness {witness_id} has unknown attribute "
                f"{witness.get('attribute')!r}"
            )
        if not isinstance(witness.get("demonstrates"), str) or not witness["demonstrates"].strip():
            self._problem(f"manifest: witness {witness_id} has no demonstrates text")
        for field in ("file", "function", "registered_by"):
            if not isinstance(witness.get(field), str) or not witness[field].strip():
                self._problem(f"manifest: witness {witness_id} is missing {field}")
        if ("cargo_target" in witness) != ("cargo_filter" in witness):
            self._problem(
                f"manifest: witness {witness_id} must set cargo_target and cargo_filter together"
            )