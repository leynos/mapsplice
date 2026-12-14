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
    VerificationError,
    proof_closure,
    read_text,
    strip_comments,
    strip_comments_and_literals,
)
from verification_rust import (
    attribute_preceding,
    attributes_before,
    find_declaration,
    inside_any,
    keyword_block_ranges,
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
    r"(?:proof\s+|spec\s+|exec\s+|axiom\s+)?(?:fn|struct|enum|impl)\s+([A-Za-z0-9_]+)"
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
    masked = strip_comments_and_literals(text)
    if find_declaration(masked, str(function)) is None:
        return [f"manifest: witness {witness_id} function {function} is missing from {file_name}"]
    problems = _check_attribute(witness_id, witness, masked)
    problems.extend(_check_registration(repo, witness_id, witness))
    return problems


def _check_attribute(witness_id: str, witness: dict, text: str) -> list[str]:
    """Require the declared test attribute or an enclosing proptest block."""
    function = witness.get("function")
    attribute = witness.get("attribute")
    if attribute == "proptest":
        match = find_declaration(text, str(function))
        if match is None or not inside_any(
            match.start(), keyword_block_ranges(text, "proptest!")
        ):
            return [f"manifest: witness {witness_id} is not inside a proptest! block"]
        return []
    attributes = attribute_preceding(text, str(function))
    if attribute not in attributes:
        return [
            f"manifest: witness {witness_id} function {function} has no #[{attribute}] attribute"
        ]
    conditions = _cfg_conditions(text, find_declaration(text, str(function)).start())
    if [condition for condition in conditions if condition != "test"]:
        return [
            f"manifest: witness {witness_id} test {function} is gated by a non-test cfg"
        ]
    return []


def _check_registration(repo: Path, witness_id: str, witness: dict) -> list[str]:
    """Require the witness file to be reachable from a test target or module."""
    file_name = str(witness.get("file"))
    registered_by = witness.get("registered_by")
    if registered_by in {"self", "inline"}:
        text = strip_comments(read_text(repo / file_name))
        if not re.search(r"^\s*mod\s+[A-Za-z0-9_]+", text, re.MULTILINE):
            return [
                f"manifest: witness {witness_id} claims inline registration without an inline "
                "module"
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
    live = strip_comments(read_text(parent))
    try:
        relative = (repo / file_name).relative_to(parent.parent)
    except ValueError:
        return [
            f"manifest: witness {witness_id} file {file_name} is outside the module tree of "
            f"{registered_by}"
        ]
    marker = f'#[path = "{relative}"]'
    offset = live.find(marker)
    if offset == -1:
        return [
            f"manifest: witness {witness_id} file {file_name} is not registered by {registered_by}"
        ]
    tail = live[offset + len(marker):offset + len(marker) + 240]
    if re.search(r"\bmod\s+[A-Za-z0-9_]+", tail) is None:
        return [
            f"manifest: witness {witness_id} path attribute is not attached to a live module "
            f"in {registered_by}"
        ]
    conditions = _cfg_conditions(live, offset)
    # `cfg(test)` is the ordinary test-module guard and enables the witness.
    # Any other condition can disable it, so the witness would never run.
    if [condition for condition in conditions if condition != "test"]:
        return [
            f"manifest: witness {witness_id} registration is gated by a non-test cfg in "
            f"{registered_by}"
        ]
    return []


def _cfg_conditions(text: str, offset: int) -> list[str]:
    """Return the cfg conditions attached to the item that starts at `offset`."""
    prefix = text[:offset].rstrip()
    conditions: list[str] = []
    while prefix.endswith("]"):
        start = prefix.rfind("#[")
        if start == -1:
            break
        group = prefix[start:]
        match = re.fullmatch(r"#\[cfg(?:_attr)?\(([^)]*)\)\]", group)
        if match is not None:
            conditions.insert(0, match.group(1).strip())
            prefix = prefix[:start].rstrip()
            continue
        attribute = re.fullmatch(r"#\[[^\]]*\]", group)
        if attribute is not None:
            prefix = prefix[:start].rstrip()
            continue
        break
    return conditions


def check_trust_scan(repo: Path, data: dict) -> list[str]:
    """Inventory local trust constructs and compare them with the manifest."""
    hits = _trust_hits(repo, data)
    # A manifest entry covers every occurrence of the same construct at the
    # same symbol; each occurrence is still inventoried, so two `assume`s in
    # one function remain two hits and a stale entry is still reported.
    listed: set[tuple[str, str, str]] = set()
    problems: list[str] = []
    for trust in data.get("trust", []):
        if trust.get("kind") != "local":
            continue
        key = (trust.get("file"), trust.get("symbol"), trust.get("construct"))
        listed.add(key)
        if not any(hit[:3] == key for hit in hits):
            problems.append(
                f"manifest: local trust entry {trust.get('id')} is stale: no matching construct"
            )
    for relative, symbol, construct, line in sorted(hits):
        key = (relative, symbol, construct)
        if key not in listed:
            problems.append(
                f"manifest: unlisted trust construct {construct} in {relative}:{line} at {symbol}"
            )
    return problems


def _trust_hits(repo: Path, data: dict) -> set[tuple[str, str, str, int]]:
    """Return every trust construct in every registered proof closure."""
    scanned: set[Path] = {path.resolve() for path in repo.glob("verus/**/*.rs")}
    skipped: list[str] = []
    for module in data.get("module", []):
        if not isinstance(module, dict):
            continue
        entry = module.get("path")
        if isinstance(entry, str) and entry:
            try:
                scanned.update(path.resolve() for path in proof_closure(repo, entry))
            except VerificationError as error:
                # The trust inventory is unreliable for this module, so the
                # scan reports the gap rather than claiming a clean result.
                skipped.append(f"{entry}: {error}")
    hits: set[tuple[str, str, str, int]] = set()
    root = repo.resolve()
    for path in sorted(scanned):
        text = read_text(path)
        stripped = strip_comments_and_literals(text)
        relative = str(path.relative_to(root))
        for construct, pattern in TRUST_PATTERNS.items():
            for match in pattern.finditer(stripped):
                line = stripped.count("\n", 0, match.start()) + 1
                hits.add(
                    (
                        relative,
                        _enclosing_symbol(stripped, match.start(), construct),
                        construct,
                        line,
                    )
                )
    if skipped:
        # A partial closure is a gap in the inventory, not a clean scan.
        hits.add(("<incomplete-trust-scan>", "; ".join(skipped), "incomplete", 1))
    return hits


def _enclosing_symbol(stripped: str, offset: int, construct: str) -> str:
    """Return the declaration a trust construct belongs to.

    An item-level attribute such as `external_body` or `axiom` belongs to the
    declaration that follows it; a body-level `assume` or `admit` belongs to
    the enclosing function, which is the last declaration before it.
    """
    if construct in {"external_body", "axiom"}:
        following = DECLARATION.search(stripped, offset)
        if following is not None:
            return following.group(1)
    symbol = "<module>"
    for match in DECLARATION.finditer(stripped, 0, offset):
        symbol = match.group(1)
    return symbol