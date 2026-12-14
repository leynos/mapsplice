"""Check the verification ledger against the manifest.

The ledger shares the manifest's claim IDs, and its test fixture must stay a
byte copy of the document. These checks live apart from the other record
validation so the ledger's table shape and the claim records stay independently
reviewable.
"""

from __future__ import annotations

from pathlib import Path

from verification_common import CLAIM_ID, read_text


def check_ledger(repo: Path, claim_index: dict, category) -> list[str]:
    """Return the ledger ID mismatches with the manifest's non-open claims."""
    problems: list[str] = []
    ledger = read_text(repo / "docs" / "verification.md")
    for identifier in duplicate_ledger_rows(ledger):
        problems.append(f"manifest: ledger claim {identifier} has more than one row")
    ledger_ids = ledger_claim_ids(ledger)
    known = set(claim_index)
    expected = {
        claim_id
        for claim_id, claim in claim_index.items()
        if category(claim) != "open"
    }
    for identifier in sorted(ledger_ids - known):
        problems.append(f"manifest: ledger ID {identifier} is not a manifest claim")
    for identifier in sorted(expected - ledger_ids):
        problems.append(f"manifest: claim {identifier} has no ledger row")
    return problems


def check_fixture_copy(repo: Path) -> list[str]:
    """Return the problem when the ledger and its fixture are not byte-identical."""
    problems: list[str] = []
    ledger_path = repo / "docs" / "verification.md"
    fixture_path = repo / "tests" / "data" / "verification_ledger" / "real.md"
    try:
        ledger = ledger_path.read_bytes()
        fixture = fixture_path.read_bytes()
    except OSError as error:
        problems.append(f"manifest: cannot compare the ledger fixture: {error}")
        return problems
    if ledger != fixture:
        problems.append(
            "manifest: tests/data/verification_ledger/real.md must be a byte copy of "
            "docs/verification.md; re-copy it after editing the ledger"
        )
    return problems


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


def duplicate_ledger_rows(ledger: str) -> list[str]:
    """Return the claim IDs that appear in more than one ledger row."""
    ids = ledger_row_ids(ledger)
    return sorted({identifier for identifier in ids if ids.count(identifier) > 1})


def ledger_row_ids(ledger: str) -> list[str]:
    """Return every claim ID in the ledger table, in row order."""
    ids: list[str] = []
    in_table = False
    for line in ledger.splitlines():
        if line.startswith("## Claim ledger"):
            in_table = True
            continue
        if not in_table:
            continue
        if not line.startswith("|"):
            if ids:
                break
            continue
        cell = line.split("|")[1].strip()
        candidate = cell.strip("`").strip()
        if CLAIM_ID.fullmatch(candidate):
            ids.append(candidate)
    return ids