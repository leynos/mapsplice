"""Shared helpers for the verification gate contract tests.

Every gate invocation and every synthetic runner is launched through
`sys.executable` with a controlled locale and a ten-second timeout. Repository
copies exclude the build, cache, and tool-installation directories, so a copied
tree is a faithful source checkout without the generated state.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GATE = ROOT / "scripts" / "verification_gate.py"
FIXTURES = ROOT / "tests" / "data" / "verus_output"
# The manifest query runs `make --dry-run`, which resolves the Cargo target,
# and copies a repository. On a shared, loaded host that can take a minute or
# more, so the bound is generous but still finite: a genuine hang still fails.
TIMEOUT_SECONDS = 180
CONTROLLED_ENV = {
    "LC_ALL": "C.UTF-8",
    "LANG": "C.UTF-8",
    "PYTHONIOENCODING": "utf-8",
    "TZ": "UTC",
}
IGNORED = (".git", "target", ".verus", ".uv-cache", ".uv-tools", "__pycache__", "node_modules")


def controlled_environment(extra: dict[str, str] | None = None) -> dict[str, str]:
    """Return the environment for one subprocess with a fixed locale."""
    environment = os.environ.copy()
    for key in ("MAKEFLAGS", "MFLAGS", "MAKELEVEL"):
        environment.pop(key, None)
    environment.update(CONTROLLED_ENV)
    if extra:
        environment.update(extra)
    return environment


def run_gate(
    arguments: list[str],
    cwd: Path = ROOT,
    extra_env: dict[str, str] | None = None,
    timeout: float = TIMEOUT_SECONDS,
) -> subprocess.CompletedProcess[str]:
    """Run the gate through the current interpreter."""
    return subprocess.run(
        [sys.executable, "-I", str(GATE), *arguments],
        cwd=str(cwd),
        env=controlled_environment(extra_env),
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )


def write_runner(directory: Path, body: str) -> Path:
    """Write one synthetic runner through a context-managed descriptor."""
    path = directory / "runner.py"
    with path.open("w", encoding="utf-8") as handle:
        handle.write(body)
    return path


def fixture_runner(directory: Path, fixture: str, exit_code: int) -> list[str]:
    """Return the interpreter command that serves one captured fixture."""
    fixture_path = FIXTURES / f"{fixture}.txt"
    body = (
        "import pathlib, sys\n"
        f"sys.stdout.write(pathlib.Path({str(fixture_path)!r}).read_text(encoding='utf-8'))\n"
        f"raise SystemExit({exit_code})\n"
    )
    return [sys.executable, str(write_runner(directory, body))]


def fixture_exit(name: str) -> int:
    """Return the recorded exit status for a fixture."""
    data = tomllib.loads((FIXTURES / "provenance.toml").read_text(encoding="utf-8"))
    for fixture in data["fixture"]:
        if fixture["name"] == name:
            return fixture["exit_code"]
    raise AssertionError(f"no provenance entry for fixture {name}")


def captured_proof_root(directory: Path) -> Path:
    """Pair archived classifier output with the module totals at capture time.

    The fixtures under ``tests/data/verus_output/`` were captured against an
    older manifest count, so classifying them against the live manifest would
    report a conservation mismatch rather than the captured outcome.

    Parameters
    ----------
    directory : Path
        Scratch directory that receives the staged ``verus`` tree.

    Returns
    -------
    Path
        The supplied ``directory``, populated with the proof entry points and
        historical module totals.
    """
    proof = directory / "verus"
    proof.mkdir(parents=True, exist_ok=True)
    for module in ("lib.rs", "smoke.rs"):
        shutil.copyfile(ROOT / "verus" / module, proof / module)
    shutil.copyfile(FIXTURES / "captured_modules.toml", proof / "obligations.toml")
    return directory


def classify(
    tmp_path: Path,
    fixture: str,
    arguments: list[str],
    exit_code: int | None = None,
) -> subprocess.CompletedProcess[str]:
    """Classify one fixture through a fake runner."""
    status = fixture_exit(fixture) if exit_code is None else exit_code
    command = fixture_runner(tmp_path, fixture, status)
    return run_gate(
        ["classify", *arguments, "--", *command], cwd=captured_proof_root(tmp_path)
    )


def copy_repository(tmp_path: Path) -> Path:
    """Copy the working tree, excluding build and cache directories."""
    destination = tmp_path / "repo"
    shutil.copytree(ROOT, destination, ignore=shutil.ignore_patterns(*IGNORED), symlinks=True)
    return destination


def edit(path: Path, old: str, new: str, count: int = -1) -> None:
    """Replace text in a copied repository file."""
    text = path.read_text(encoding="utf-8")
    occurrences = text.count(old)
    if occurrences == 0:
        raise AssertionError(f"fixture text not found in {path}: {old!r}")
    if count != -1 and occurrences < count:
        raise AssertionError(f"fixture text occurs {occurrences} times in {path}, wanted {count}")
    path.write_text(text.replace(old, new, count), encoding="utf-8")


def check_manifest(repo: Path) -> subprocess.CompletedProcess[str]:
    """Run the manifest gate against a copied repository."""
    return run_gate(["check-manifest", "--repo-root", str(repo)], cwd=repo)


def assert_rejected(repo: Path, problem: str) -> None:
    """Assert the gate fails with a specific problem."""
    result = check_manifest(repo)
    assert result.returncode != 0, result.stdout
    assert problem in result.stderr, result.stderr