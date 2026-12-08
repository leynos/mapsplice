"""Validate runtime witnesses and inventory local trust constructs.

A witness is a named test that exercises a claim's production evidence. The
checks here establish that the file exists, the function is declared with the
recorded test attribute, and the file is reachable from a test target or a
module declaration. The trust scan inventories every `assume`, admitted proof,
axiom, and `external_body` construct in the proof tree and the files it
includes, and requires each local hit to be listed with
`asserts_obligation = false`. Neither check proves production reachability;
the integration witnesses and mutation controls carry that evidence.
"""

from __future__ import annotations

import re
from pathlib import Path

from verification_common import (
    attribute_preceding,
    find_declaration,
    inside_any,
    keyword_block_ranges,
    proof_closure,
    read_text,
    strip_comments_and_literals,
)

TRUST_PATTERNS = {
    "assume": re.compile(r"\bassume\s*\("),
    "assume_specification": re.compile(r"\bassume_specification\b"),
    "admit": re.compile(r"\badmit\s*\("),
    "axiom": re.compile(r"(?:\baxiom\s+(?:fn|proof)\b|verifier::axiom)"),
    "external_body": re.compile(r"\bexternal_body\b"),
}

DECLARATION = re.compile(
    r"(?m)^[ \t]*(?:pub(?:\([^)]*\))?\s+)?(?:open\s+|closed\s+)?"
    r"(?:proof\s+|spec\s+|exec\s+)?(?:fn|struct|enum|impl)\s+([A-Za-z0-9_]+)"
)


def check_witnesses(repo: Path, data: dict) -> list[str]:
    """Return every witness file, attribute, and registration problem."""
    problems: list[str] = []
    for witness in data.get("witness", []):
        problems.extend(_check_witness(repo, witness))
    return problems


def _check_witness(repo: Path, witness: dict) -> list[str]:
    """Check one witness and return its problems."""
    witness_id = witness.get("id")
    file_name = witness.get("file")
    function = witness.get("function")
    path = repo / str(file_name)
    if not path.is_file():
        return [f"manifest: witness {witness_id} file {file_name} is missing"]
    text = read_text(path)
    if find_declaration(text, str(function)) is None:
        return [f"manifest: witness {witness_id} function {function} is missing from {file_name}"]
    problems = _check_attribute(witness_id, witness, text)
    problems.extend(_check_registration(repo, witness_id, witness))
    return problems


def _check_attribute(witness_id: str, witness: dict, text: str) -> list[str]:
    """Require the declared test attribute or an enclosing proptest block."""
    function = witness.get("function")
    attribute = witness.get("attribute")
    if attribute == "proptest":
        stripped = strip_comments_and_literals(text)
        match = find_declaration(stripped, str(function))
        if match is None or not inside_any(
            match.start(), keyword_block_ranges(stripped, "proptest!")
        ):
            return [f"manifest: witness {witness_id} is not inside a proptest! block"]
        return []
    attributes = attribute_preceding(text, str(function))
    if attribute not in attributes:
        return [
            f"manifest: witness {witness_id} function {function} has no #[{attribute}] attribute"
        ]
    return []


def _check_registration(repo: Path, witness_id: str, witness: dict) -> list[str]:
    """Require the witness file to be reachable from a test target or module."""
    file_name = str(witness.get("file"))
    registered_by = witness.get("registered_by")
    if registered_by == "self":
        text = read_text(repo / file_name)
        if "mod tests" not in text:
            return [
                f"manifest: witness {witness_id} claims inline registration without mod tests"
            ]
        return []
    if registered_by == "cargo":
        if not file_name.startswith("tests/") or file_name.count("/") != 1:
            return [
                f"manifest: witness {witness_id} is not a top-level integration-test target"
            ]
        return []
    parent = repo / str(registered_by)
    if not parent.is_file():
        return [f"manifest: witness {witness_id} registered_by file {registered_by} is missing"]
    text = read_text(parent)
    relative = (repo / file_name).relative_to(parent.parent)
    if f'#[path = "{relative}"]' not in text:
        return [
            f"manifest: witness {witness_id} file {file_name} is not registered by {registered_by}"
        ]
    return []


def check_trust_scan(repo: Path, data: dict) -> list[str]:
    """Inventory local trust constructs and compare them with the manifest."""
    hits = _trust_hits(repo)
    listed: set[tuple[str, str, str]] = set()
    problems: list[str] = []
    for trust in data.get("trust", []):
        if trust.get("kind") != "local":
            continue
        key = (trust.get("file"), trust.get("symbol"), trust.get("construct"))
        listed.add(key)
        if key not in hits:
            problems.append(
                f"manifest: local trust entry {trust.get('id')} is stale: no matching construct"
            )
    for relative, symbol, construct in sorted(hits):
        if (relative, symbol, construct) not in listed:
            problems.append(
                f"manifest: unlisted trust construct {construct} in {relative} at {symbol}"
            )
    return problems


def _trust_hits(repo: Path) -> set[tuple[str, str, str]]:
    """Return every trust construct in the proof tree and its includes."""
    scanned: set[Path] = {path.resolve() for path in repo.glob("verus/**/*.rs")}
    scanned.update(path.resolve() for path in proof_closure(repo, "verus/lib.rs"))
    hits: set[tuple[str, str, str]] = set()
    root = repo.resolve()
    for path in sorted(scanned):
        text = read_text(path)
        stripped = strip_comments_and_literals(text)
        relative = str(path.relative_to(root))
        for construct, pattern in TRUST_PATTERNS.items():
            for match in pattern.finditer(stripped):
                hits.add((relative, _enclosing_symbol(stripped, match.start()), construct))
    return hits


def _enclosing_symbol(stripped: str, offset: int) -> str:
    """Return the last declaration name before `offset`."""
    symbol = "<module>"
    for match in DECLARATION.finditer(stripped, 0, offset):
        symbol = match.group(1)
    return symbol