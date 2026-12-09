"""Export a revision and expose the prover tree and pins inside the copy.

The mutation controls never inspect the developer's working tree: they export
one resolved revision with `git archive`, link the pre-provisioned prover tree
into that copy, and read the pins from the exported files.
"""

from __future__ import annotations

import hashlib
from pathlib import Path

from verification_common import VerificationError, read_text, run_command


def export_revision(repo: Path, root: Path, revision: str) -> None:
    """Export `revision` into `root`."""
    archive = root / ".mapsplice-head.tar"
    result = run_command(
        ["git", "archive", "--format=tar", "--output", str(archive), revision], repo, 120
    )
    if result.returncode != 0:
        raise VerificationError(f"git archive failed: {result.output.strip()}")
    extract = run_command(["tar", "-xf", str(archive), "-C", str(root)], root, 120)
    if extract.returncode != 0:
        raise VerificationError(f"tar extraction failed: {extract.output.strip()}")
    archive.unlink()


def link_verus(repo: Path, root: Path) -> None:
    """Link the pre-provisioned prover tree into the copy."""
    source = repo / ".verus"
    if not source.is_dir():
        raise VerificationError(
            f"{source} is not provisioned; run `make verus-install` before the mutation controls"
        )
    target = root / ".verus"
    if target.exists():
        return
    target.symlink_to(source, target_is_directory=True)


def pins(root: Path) -> dict:
    """Return the pinned inputs and the solver identity from the archive."""
    pins = {
        "verus": read_text(root / "tools" / "verus" / "VERSION").strip(),
        "runner": read_text(root / "tools" / "rust-prover-tools" / "REF").strip(),
    }
    z3 = root / ".verus" / "z3" / "z3"
    if z3.is_file():
        pins["z3_sha256"] = hashlib.sha256(z3.read_bytes()).hexdigest()
    return pins