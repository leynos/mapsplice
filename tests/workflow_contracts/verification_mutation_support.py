"""Synthetic repository, recorders, and helpers for the mutation controls.

The fake Verus and Cargo recorders answer from the exported copy's state, so a
control is only accepted when the baseline verified, the mutated run reached
the verifier for the recorded obligation, the compile-time self-check failed
first, and every production witness failed for its own test name. The
recorders are launched through `sys.executable`, never executed directly.
"""

from __future__ import annotations

import json
import os
import shlex
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GATE = ROOT / "scripts" / "verification_gate.py"
# The synthetic control drives real `git archive`, `tar` and a subprocess gate
# on a shared host. Ten seconds was too tight under compile-queue load; this
# bound still fails loudly on a genuine hang.
TIMEOUT_SECONDS = 60
REVISION = "a" * 40
CONTROLLED_ENV = {
    "LC_ALL": "C.UTF-8",
    "LANG": "C.UTF-8",
    "PYTHONIOENCODING": "utf-8",
    "TZ": "UTC",
}

FAKE_VERUS = '''"""Answer a proof run from the exported copy's state."""
import os
import sys
import time
from pathlib import Path

cwd = Path.cwd()
root_log = os.environ.get("FAKE_ROOT_LOG")
if root_log:
    with open(root_log, "a", encoding="utf-8") as handle:
        handle.write(str(cwd) + "\\n")
remove_evidence = os.environ.get("FAKE_REMOVE_EVIDENCE")
if remove_evidence:
    import shutil
    shutil.rmtree(remove_evidence, ignore_errors=True)
mode = os.environ.get("FAKE_VERUS_MODE", "faithful")
if mode == "sleep":
    time.sleep(30)
macro = (cwd / "src/selector.macro.rs").read_text(encoding="utf-8")
mutated = "None => $cross_unique," in macro
if mode == "compiler_error" and mutated:
    print("error[E0308]: mismatched types")
    print("Verus proofs failed (exit 1).")
    raise SystemExit(1)
if mode == "forged" or (not mutated and mode != "baseline_failure"):
    print("verification results:: 46 verified, 0 errors")
    raise SystemExit(0)
    print("verification results:: 24 verified, 0 errors")
    raise SystemExit(0)
lines = (cwd / "verus/lib.rs").read_text(encoding="utf-8").splitlines()
line = next((number for number, text in enumerate(lines, 1) if "fn select_resolution" in text), 1)
text = (
    "invariant not satisfied at end of loop body"
    if mode in {"wrong_obligation", "baseline_failure"}
    else "postcondition not satisfied"
)
print(f"error: {text}")
print(f" --> verus/lib.rs:{line}:9")
print("verification results:: 45 verified, 1 errors")
print("error: aborting due to 1 previous error")
print("Verus proofs failed (exit 1).")
raise SystemExit(1)
'''

FAKE_CARGO = '''"""Answer a Cargo run from the exported copy's state."""
import os
import sys
import time
from pathlib import Path

arguments = sys.argv[1:]
if "--exact" in arguments:
    separator = arguments.index("--") if "--" in arguments else len(arguments)
    if arguments.index("--exact") < separator:
        print("error: libtest flags must follow the cargo separator")
        raise SystemExit(8)
cwd = Path.cwd()
root_log = os.environ.get("FAKE_ROOT_LOG")
if root_log:
    with open(root_log, "a", encoding="utf-8") as handle:
        handle.write(str(cwd) + "\\n")
mode = os.environ.get("FAKE_CARGO_MODE", "faithful")
if os.environ.get("RUSTFLAGS") or os.environ.get("CARGO_ENCODED_RUSTFLAGS") or os.environ.get("CARGO_BUILD_TARGET"):
    print("error: the cargo leg inherited a caller's build configuration")
    raise SystemExit(9)
if mode == "sleep":
    time.sleep(30)
macro = (cwd / "src/selector.macro.rs").read_text(encoding="utf-8")
gate = (cwd / "src/remap.rs").read_text(encoding="utf-8")
mutated = "None => $cross_unique," in macro
gate_present = "target references must never use cross-source fallback" in gate
if "check" in arguments:
    if mode == "compiler_error":
        print("error[E0308]: mismatched types")
        raise SystemExit(1)
    if mode == "unrelated_const":
        print("error[E0080]: evaluation of constant value failed")
        print(" --> src/unrelated.rs:1:1")
        print("target references must never use cross-source fallback")
        raise SystemExit(1)
    if mutated and gate_present:
        marker = "target references must never use cross-source fallback"
        marker_line = next(
            (
                number
                for number, text in enumerate(gate.splitlines(), 1)
                if marker in text
            ),
            1,
        )
        print("error[E0080]: evaluation of constant value failed")
        print(f" --> src/remap.rs:{marker_line}:5")
        print(marker)
        raise SystemExit(1)
    raise SystemExit(0)
filter_name = next(
    (argument for argument in arguments if argument.startswith("replace_sub_task")),
    "",
)
if mode == "two_tests" and not mutated:
    print("test result: ok. 2 passed; 0 failed")
    raise SystemExit(0)
if mode == "bypass" or not mutated:
    print("test result: ok. 1 passed; 0 failed")
    raise SystemExit(0)
if mode == "wrong_cause":
    print("error[E0433]: failed to resolve")
    raise SystemExit(1)
if mode == "wrong_test":
    print("test result: FAILED. 0 passed; 1 failed")
    print("some_other_test")
    raise SystemExit(1)
print("test result: FAILED. 0 passed; 1 failed")
print(filter_name)
raise SystemExit(1)
'''

MANIFEST = '''schema = 1

[[module]]
path = "verus/lib.rs"
make_target = "verus"
expected_verified = 46
proof_total = 46
expected_errors = 0

[[claim]]
id = "SEL-IDENTITY"
title = "Identity preservation"
result_class = "local_correctness"
recorded_result = "verified"
reviewed_by = "fixture"

[[witness]]
id = "W-SEL-REPLACE-DANGLING"
claim = "SEL-IDENTITY"
kind = "integration"
file = "tests/replacement.rs"
function = "replace_sub_task_required_by_a_surviving_consumer_is_rejected"
attribute = "rstest"
registered_by = "cargo"
cargo_target = "roadmap_sub_task_invariants"
cargo_filter = "replace_sub_task_required_by_a_surviving_consumer_is_rejected"
demonstrates = "fixture"

[[mutation]]
id = "selector-fragment-guard-dropped"
claim = "SEL-IDENTITY"
mandatory = true
file = "src/selector.macro.rs"
find = """        match $local {
            Some(mapped) => Some(mapped),
            None => {
                if $source_is_fragment { $cross_unique } else { None }
            }
        }"""
replace = """        match $local {
            Some(mapped) => Some(mapped),
            None => $cross_unique,
        }"""
description = "fixture"
proof_module = "verus/lib.rs"
expected_verified = 45
expected_errors = 1
expected_obligation_text = "postcondition not satisfied"
expected_location_file = "verus/lib.rs"
expected_location_symbol = "select_resolution"
compile_gate_file = "src/remap.rs"
compile_gate_contains = "target references must never use cross-source fallback"
recorded_evidence = "E-MUTATION-GUARD-DROP"
cargo_witnesses = ["W-SEL-REPLACE-DANGLING"]

[[mutation.auxiliary]]
id = "remove-const-self-check"
kind = "remove_block"
file = "src/remap.rs"
start = "const _: () = {"
end = "};"
description = "fixture"

[[evidence]]
id = "E-MUTATION-GUARD-DROP"
kind = "mutation_control"
mutation = "selector-fragment-guard-dropped"
recorded_result = "expected_rejection"
source_revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
recorded_at = "2026-12-08"
pin = "fixture"
'''

SELECTOR = """        match $local {
            Some(mapped) => Some(mapped),
            None => {
                if $source_is_fragment { $cross_unique } else { None }
            }
        }
"""

REMAP = """const _: () = {
    assert!(
        select_resolution(None, Some(2u8), false).is_none(),
        "target references must never use cross-source fallback"
    );
};

fn select_resolution<T: Copy>(value: T) -> T {
    value
}
"""

PROOF = """use vstd::prelude::*;

verus! {

pub fn select_resolution<T: Copy>(local: Option<T>) -> Option<T> {
    local
}

} // verus!

fn main() {}
"""


def controlled_environment(extra: dict[str, str]) -> dict[str, str]:
    """Return the gate environment with a fixed locale and recorder modes."""
    environment = os.environ.copy()
    for key in ("MAKEFLAGS", "MFLAGS", "MAKELEVEL"):
        environment.pop(key, None)
    environment.update(CONTROLLED_ENV)
    environment.update(extra)
    return environment


def write(path: Path, contents: str) -> None:
    """Write a text file, creating its parent directory."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(contents, encoding="utf-8")


def git(repo: Path, *arguments: str) -> None:
    """Run one Git command in the synthetic repository."""
    subprocess.run(
        [
            "git",
            "-c",
            "user.email=mutation-control@example.com",
            "-c",
            "user.name=Mutation Control",
            "-c",
            "commit.gpgsign=false",
            *arguments,
        ],
        cwd=str(repo),
        check=True,
        capture_output=True,
        text=True,
        timeout=TIMEOUT_SECONDS,
    )


def synthetic_repository(tmp_path: Path, selector: str = SELECTOR) -> Path:
    """Create a committed repository with one registered mutation."""
    repo = tmp_path / "repo"
    repo.mkdir()
    write(repo / "verus" / "obligations.toml", MANIFEST)
    write(repo / "verus" / "lib.rs", PROOF)
    write(repo / "src" / "selector.macro.rs", selector)
    write(repo / "src" / "remap.rs", REMAP)
    write(
        repo / "tests" / "replacement.rs",
        """#[rstest]
fn replace_sub_task_required_by_a_surviving_consumer_is_rejected() {}
""",
    )
    write(repo / "tools" / "verus" / "VERSION", "0.2026.09.06.8dea4a2\n")
    write(repo / "tools" / "rust-prover-tools" / "REF", REVISION + "\n")
    write(repo / ".verus" / "z3" / "z3", "solver fixture\n")
    git(repo, "init", "-q")
    git(repo, "add", ".")
    git(repo, "commit", "-q", "-m", "fixture")
    return repo


def recorders(tmp_path: Path) -> tuple[Path, Path]:
    """Write the fake Verus and Cargo recorders outside the repository."""
    directory = tmp_path / "recorders"
    directory.mkdir()
    verus = directory / ("fake_verus_" + REVISION + ".py")
    cargo = directory / "fake_cargo.py"
    verus.write_text(FAKE_VERUS, encoding="utf-8")
    cargo.write_text(FAKE_CARGO, encoding="utf-8")
    return verus, cargo


def run_mutation(
    repo: Path,
    recorders_paths: tuple[Path, Path],
    *,
    verus_mode: str = "faithful",
    cargo_mode: str = "faithful",
    extra_arguments: list[str] | None = None,
    extra_env: dict[str, str] | None = None,
    timeout: float = TIMEOUT_SECONDS,
) -> subprocess.CompletedProcess[str]:
    """Run the mutation control against the synthetic repository."""
    verus, cargo = recorders_paths
    arguments = [
        "mutate",
        "--repo-root",
        str(repo),
        "--verus-run",
        shlex.join([sys.executable, str(verus), "--no-install-missing"]),
        "--cargo",
        shlex.join([sys.executable, str(cargo)]),
        "--output-dir",
        str(repo / "evidence"),
        *(extra_arguments or []),
    ]
    return subprocess.run(
        [sys.executable, "-I", str(GATE), *arguments],
        cwd=str(repo),
        env=controlled_environment(
            {
                "FAKE_VERUS_MODE": verus_mode,
                "FAKE_CARGO_MODE": cargo_mode,
                "FAKE_ROOT_LOG": str(repo / "roots.log"),
                **(extra_env or {}),
            }
        ),
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )


def evidence(repo: Path) -> dict:
    """Load the JSON evidence record."""
    path = repo / "evidence" / "verification-evidence.json"
    return json.loads(path.read_text(encoding="utf-8"))


def assert_failed_with(repo: Path, result: subprocess.CompletedProcess[str], outcome: str) -> None:
    """Assert the control failed with the recorded leg outcome."""
    assert result.returncode == 1, result.stdout + result.stderr
    record = evidence(repo)
    assert record["status"] == "failed", record
    assert record["mutations"][0]["failure"]["outcome"] == outcome, record