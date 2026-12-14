"""Negative contract tests for the obligation manifest gate.

Each case copies the real checkout, breaks one structural obligation, and
requires the gate to name it. The first test is the positive control: the
unmodified copy must pass, so a rejection case cannot succeed because the
fixture itself is already invalid.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scripts"))

from verification_linkage import check_linkage
from verification_manifest import load_manifest
from verification_test_support import (
    assert_rejected,
    check_manifest,
    copy_repository,
    edit,
)


def test_manifest_accepts_the_copied_repository(tmp_path: Path) -> None:
    """The copied repository is the positive control for every negative case."""
    repo = copy_repository(tmp_path)
    result = check_manifest(repo)
    assert result.returncode == 0, result.stderr


def test_manifest_rejects_a_missing_theorem(tmp_path: Path) -> None:
    """A claim whose theorem is renamed must fail even when the name survives in prose."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "lib.rs",
        "proof fn target_text_never_uses_the_cross_source_fallback",
        "proof fn target_text_never_uses_the_cross_source_fallback_renamed",
    )
    assert_rejected(
        repo,
        "theorem target_text_never_uses_the_cross_source_fallback is not a proof fn",
    )


def test_manifest_rejects_missing_production_wiring(tmp_path: Path) -> None:
    """A production module that stops expanding the shared body is a bypass."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "src" / "roadmap" / "ops" / "remap_kernel.rs",
        "select_resolution_body!(local, cross_unique, source_is_fragment)",
        "match local { Some(mapped) => Some(mapped), None => None }",
    )
    assert_rejected(repo, "production expansion 'select_resolution_body!' is missing")


def test_manifest_rejects_a_gated_registration(tmp_path: Path) -> None:
    """A cfg-gated production registration hides the module from normal builds."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "src" / "roadmap" / "ops" / "mod.rs",
        "mod remap_kernel;",
        "#[cfg(test)]\nmod remap_kernel;",
        1,
    )
    assert_rejected(repo, "production registration 'mod remap_kernel;' is cfg-gated")


def test_manifest_rejects_a_missing_witness_function(tmp_path: Path) -> None:
    """A witness that disappears from its file leaves the claim unwitnessed."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "tests" / "roadmap_golden" / "nested_requires.rs",
        "fn c3_nested_bullet_requires_rewrite",
        "fn c3_nested_bullet_requires_rewrite_renamed",
    )
    assert_rejected(repo, "witness W-SEL-GOLDEN-C3 function c3_nested_bullet_requires_rewrite")


def test_manifest_rejects_an_unregistered_witness(tmp_path: Path) -> None:
    """A witness file removed from its module tree is no longer compiled."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "tests" / "roadmap_golden.rs",
        '#[path = "roadmap_golden/nested_requires.rs"]',
        '#[path = "roadmap_golden/other.rs"]',
    )
    assert_rejected(repo, "is not registered by tests/roadmap_golden.rs")


def test_manifest_rejects_an_unlisted_trust_construct(tmp_path: Path) -> None:
    """A local assume must be inventoried before it can sit in the proof."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "source_span_proofs.rs",
        "\n} // verus!\n",
        "\nproof fn trust_probe()\n{\n    assume(true);\n}\n\n} // verus!\n",
    )
    result = check_manifest(repo)
    assert result.returncode != 0
    assert "unlisted trust construct assume" in result.stderr, result.stderr
    assert "at trust_probe" in result.stderr, result.stderr


def test_manifest_rejects_a_stale_trust_entry(tmp_path: Path) -> None:
    """An inventory entry with no matching construct is stale."""
    repo = copy_repository(tmp_path)
    stale = """
[[trust]]
id = "LOCAL-FAKE"
kind = "local"
dependency = "fake"
file = "verus/lib.rs"
symbol = "select_resolution"
construct = "admit"
asserts_obligation = false
justification = "fixture"
reviewed_by = "fixture"
open_item = "fixture"
"""
    with (repo / "verus" / "obligations.toml").open("a", encoding="utf-8") as handle:
        handle.write(stale)
    assert_rejected(repo, "local trust entry LOCAL-FAKE is stale")


def test_manifest_rejects_a_trust_entry_that_asserts_an_obligation(tmp_path: Path) -> None:
    """A trust boundary may not assert the property the programme discharges."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'id = "VSTD-OPTION-IS-SOME"\nkind = "external"\n'
        'dependency = "vstd::option::Option::is_some"\nasserts_obligation = false',
        'id = "VSTD-OPTION-IS-SOME"\nkind = "external"\n'
        'dependency = "vstd::option::Option::is_some"\nasserts_obligation = true',
    )
    assert_rejected(repo, "trust VSTD-OPTION-IS-SOME must record asserts_obligation = false")


def test_manifest_rejects_a_missing_ledger_row(tmp_path: Path) -> None:
    """Every non-open claim needs a ledger row."""
    repo = copy_repository(tmp_path)
    for name in ("docs/verification.md", "tests/data/verification_ledger/real.md"):
        path = repo / name
        lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
        path.write_text(
            "".join(line for line in lines if not line.startswith("| `SEL-IDENTITY`")),
            encoding="utf-8",
        )
    assert_rejected(repo, "claim SEL-IDENTITY has no ledger row")


def test_manifest_rejects_an_unknown_ledger_id(tmp_path: Path) -> None:
    """A ledger row may not name a claim the manifest does not carry."""
    repo = copy_repository(tmp_path)
    for name in ("docs/verification.md", "tests/data/verification_ledger/real.md"):
        edit(repo / name, "| `SEL-IDENTITY`", "| `SEL-BOGUS`")
    assert_rejected(repo, "ledger ID SEL-BOGUS is not a manifest claim")


def test_manifest_rejects_a_duplicate_claim_id(tmp_path: Path) -> None:
    """Two claims with one ID make every reference ambiguous."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'id = "SEL-LOCAL-PRECEDENCE"',
        'id = "SEL-IDENTITY"',
        1,
    )
    assert_rejected(repo, "duplicate claim ID SEL-IDENTITY")


def test_manifest_rejects_an_unreviewed_proven_claim(tmp_path: Path) -> None:
    """A proven claim without a reviewer has not left the open set legitimately."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'id = "SEL-IDENTITY"\ntitle = "Identity preservation: a target-text reference never '
        'resolves through the cross-source fallback"\nresult_class = "local_correctness"\n'
        'recorded_result = "verified"\nreviewed_by = "issue-157 review"',
        'id = "SEL-IDENTITY"\ntitle = "Identity preservation: a target-text reference never '
        'resolves through the cross-source fallback"\nresult_class = "local_correctness"\n'
        'recorded_result = "verified"\nreviewed_by = ""',
    )
    assert_rejected(repo, "claim SEL-IDENTITY is not open but has no reviewed_by")


def test_manifest_rejects_a_proof_entry_on_an_open_claim(tmp_path: Path) -> None:
    """An open obligation must not present a proof entry point."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'id = "PARSE-OPEN-158"',
        'id = "PARSE-OPEN-158"\nproof_module = "verus/lib.rs"',
    )
    assert_rejected(repo, "open claim PARSE-OPEN-158 must not carry proof field proof_module")


def test_manifest_rejects_a_missing_module_file(tmp_path: Path) -> None:
    """A registered proof module that disappears is a missing obligation."""
    repo = copy_repository(tmp_path)
    (repo / "verus" / "smoke.rs").unlink()
    assert_rejected(repo, "expected file verus/smoke.rs is missing")


def test_manifest_rejects_a_make_route_without_the_module(tmp_path: Path) -> None:
    """The Make target must name the proof module it classifies."""
    repo = copy_repository(tmp_path)
    edit(repo / "Makefile", "--module verus/lib.rs", "--module verus/other.rs", 1)
    assert_rejected(repo, "make verus does not pass '--module verus/lib.rs'")


def test_manifest_rejects_an_absent_mutation_target(tmp_path: Path) -> None:
    """A mutation whose find text no longer occurs cannot be a control."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        "while (index > 0 && !(bytes[index - 1] == b'\\n' || bytes[index - 1] == b'\\r'))",
        "while (index > 0)",
        1,
    )
    assert_rejected(repo, "target matched 0 times")


def test_manifest_rejects_a_recorded_result_mismatch(tmp_path: Path) -> None:
    """Mutation evidence must record the outcome the control is meant to produce."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'id = "E-MUTATION-GUARD-DROP"\nkind = "mutation_control"\n'
        'mutation = "selector-fragment-guard-dropped"\nrecorded_result = "expected_rejection"',
        'id = "E-MUTATION-GUARD-DROP"\nkind = "mutation_control"\n'
        'mutation = "selector-fragment-guard-dropped"\nrecorded_result = "verified"',
    )
    assert_rejected(repo, "evidence must record expected_rejection")


def test_manifest_rejects_a_proven_child_without_a_reviewed_claim(tmp_path: Path) -> None:
    """A behavioural child cannot leave open without a reviewed proven claim."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        '[[behavioural_child]]\nissue = 166\ntitle = "Verification evidence: add independent '
        'semantic oracles and adversarial whole-pipeline properties"\nstatus = "sampled"',
        '[[behavioural_child]]\nissue = 166\ntitle = "Verification evidence: add independent '
        'semantic oracles and adversarial whole-pipeline properties"\nstatus = "proven"',
    )
    assert_rejected(repo, "behavioural child 166 is proven without a reviewed proven claim")


def test_manifest_rejects_a_ledger_fixture_drift(tmp_path: Path) -> None:
    """The ledger and its fixture must stay one document."""
    repo = copy_repository(tmp_path)
    with (repo / "docs" / "verification.md").open("a", encoding="utf-8") as handle:
        handle.write("\nDrift.\n")
    assert_rejected(repo, "must be a byte copy of docs/verification.md")

def test_manifest_rejects_a_cfg_gated_production_expansion(tmp_path: Path) -> None:
    """A feature gate on the production splice is a bypass."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "src" / "roadmap" / "ops" / "remap_kernel.rs",
        "    select_resolution_body!(local, cross_unique, source_is_fragment)",
        "    #[cfg(test)]\n"
        "    select_resolution_body!(local, cross_unique, source_is_fragment)",
    )
    assert_rejected(repo, "production expansion is cfg-gated")


def test_manifest_ignores_an_include_in_a_raw_string(tmp_path: Path) -> None:
    """A raw string that shows an include must not enter the proof closure."""
    repo = copy_repository(tmp_path)
    with (repo / "verus" / "lib.rs").open("a", encoding="utf-8") as handle:
        handle.write('\nconst _: &str = r#"include!("missing.rs")"#;\n')
    result = check_manifest(repo)
    # The appended literal is not a proof claim, so it must not abort the gate.
    assert "missing.rs" not in result.stderr, result.stderr


def test_manifest_rejects_a_wrapper_without_the_emitted_ensures(tmp_path: Path) -> None:
    """The matcher's `ensures` keyword must not stand in for the emitted clause."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "src" / "roadmap" / "verified_function.macro.rs",
        "ensures $($postcondition)*",
        "ensures",
    )
    assert_rejected(repo, "does not emit 'ensures $($postcondition)*'")


def test_manifest_rejects_a_blank_production_expansion(tmp_path: Path) -> None:
    """An empty expansion string would match every file."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'production_expansion = "select_resolution_body!"',
        'production_expansion = ""',
        1,
    )
    assert_rejected(repo, "field production_expansion must be a non-blank string")


def test_manifest_rejects_an_unregistered_mutation_module(tmp_path: Path) -> None:
    """A mutation may not name a proof module the manifest does not register."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'proof_module = "verus/lib.rs"\nexpected_verified = 45',
        'proof_module = "verus/other.rs"\nexpected_verified = 45',
        1,
    )
    assert_rejected(repo, "proof module 'verus/other.rs' is not registered")


def test_manifest_rejects_a_blank_trust_pin(tmp_path: Path) -> None:
    """An empty pin value would match every file."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'pin_value = "0.2026.09.06.8dea4a2"',
        'pin_value = ""',
        1,
    )
    assert_rejected(repo, "pin_value must be non-blank")


def test_manifest_rejects_a_mandatory_mutation_without_witnesses(tmp_path: Path) -> None:
    """The mandatory control must exercise a production witness."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'cargo_witnesses = ["W-SEL-REPLACE-DANGLING"]',
        "cargo_witnesses = []",
        1,
    )
    assert_rejected(repo, "is mandatory but records no Cargo witness")


def test_manifest_rejects_an_escaping_mutation_path(tmp_path: Path) -> None:
    """A mutation path may not read or edit outside the archive."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        '\nfile = "src/roadmap/ops/select_resolution.macro.rs"',
        '\nfile = "../outside.rs"',
        1,
    )
    assert_rejected(repo, "must be a relative path inside the repository")


def test_manifest_rejects_a_commented_out_registration(tmp_path: Path) -> None:
    """A commented-out module declaration is not a live registration."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "src" / "roadmap" / "ops" / "mod.rs",
        "mod remap_kernel;",
        "// mod remap_kernel;",
        1,
    )
    assert_rejected(repo, "production registration 'mod remap_kernel;' is missing")


def test_manifest_rejects_a_crlf_ledger_fixture(tmp_path: Path) -> None:
    """Line-ending normalization must not hide a fixture that is not a byte copy."""
    repo = copy_repository(tmp_path)
    path = repo / "tests" / "data" / "verification_ledger" / "real.md"
    text = path.read_text(encoding="utf-8")
    path.write_bytes(text.replace("\n", "\r\n").encode("utf-8"))
    assert_rejected(repo, "must be a byte copy of docs/verification.md")


def test_manifest_rejects_a_commented_out_type_enforced_marker(tmp_path: Path) -> None:
    """A compile-time check moved into a comment no longer enforces anything."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "src" / "roadmap" / "ops" / "remap_kernel.rs",
        '"target references must never use cross-source fallback"',
        '/* "target references must never use cross-source fallback" */',
        1,
    )
    assert_rejected(repo, "type-enforced claim SEL-CONST-CONTEXT marker is missing")


def test_manifest_rejects_a_malformed_claim_entry(tmp_path: Path) -> None:
    """A non-table claim entry is reported, not a traceback."""
    repo = copy_repository(tmp_path)
    (repo / "verus" / "obligations.toml").write_text(
        "schema = 1\nclaim = [1]\nmodule = []\nwitness = []\nmutation = []\n"
        "trust = []\nevidence = []\nresult_classes = {}\n",
        encoding="utf-8",
    )
    result = check_manifest(repo)
    assert result.returncode != 0
    assert "every claim entry must be a table" in result.stderr, result.stderr
    assert "Traceback" not in result.stderr


def test_manifest_rejects_a_duplicate_ledger_row(tmp_path: Path) -> None:
    """A claim with two ledger rows would make its category ambiguous."""
    repo = copy_repository(tmp_path)
    for name in ("docs/verification.md", "tests/data/verification_ledger/real.md"):
        path = repo / name
        lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
        index = next(
            i for i, line in enumerate(lines) if line.startswith("| `SEL-IDENTITY`")
        )
        lines.insert(index + 1, lines[index])
        path.write_text("".join(lines), encoding="utf-8")
    assert_rejected(repo, "ledger claim SEL-IDENTITY has more than one row")


def test_manifest_rejects_a_missing_executable_declaration(tmp_path: Path) -> None:
    """A claim whose executable function is absent must be reported."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "src" / "roadmap" / "ops" / "remap_kernel.rs",
        "pub const fn select_resolution<T: Copy>(",
        "pub const fn select_resolution_renamed<T: Copy>(",
    )
    assert_rejected(repo, "executable select_resolution is not declared")


def test_manifest_rejects_a_missing_production_caller(tmp_path: Path) -> None:
    """A recorded production caller that no longer exists must be reported."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "src" / "roadmap" / "renumber_plan.rs",
        "pub fn resolve_reference(",
        "pub fn resolve_reference_renamed(",
    )
    assert_rejected(repo, "caller resolve_reference is not declared")


def test_manifest_rejects_a_missing_auxiliary_edit_file(tmp_path: Path) -> None:
    """An auxiliary edit naming an absent file must be reported, not ignored."""
    repo = copy_repository(tmp_path)
    edit(
        repo / "verus" / "obligations.toml",
        'file = "src/roadmap/ops/remap_kernel.rs"\nstart = "const _: () = {"',
        'file = "src/roadmap/ops/absent.rs"\nstart = "const _: () = {"',
        1,
    )
    assert_rejected(repo, "auxiliary edit remove-const-self-check file")


def test_the_manifest_query_is_read_only_with_one_make_dry_run(tmp_path: Path) -> None:
    """`check-manifest` writes nothing to the working tree.

    The query proves the Make route with `make --dry-run`, which evaluates no
    recipe; every other check is text analysis. A snapshot of every file's
    contents and modification time must be unchanged after the query.
    """
    repo = copy_repository(tmp_path)

    def snapshot() -> dict[str, tuple[int, bytes]]:
        """Return each file's modification time and bytes."""

        return {
            str(path.relative_to(repo)): (path.stat().st_mtime_ns, path.read_bytes())
            for path in sorted(repo.rglob("*"))
            if path.is_file()
        }

    before = snapshot()
    result = check_manifest(repo)
    assert result.returncode == 0, result.stderr
    after = snapshot()
    assert after == before, "check-manifest must not write to the working tree"


def test_the_make_seam_can_forbid_the_dry_run(tmp_path: Path) -> None:
    """The Make dry run is one substitutable boundary, not a hidden call."""
    repo = copy_repository(tmp_path)
    data = load_manifest(repo)
    calls: list[str] = []

    def forbidden(_repo: Path, target: str):
        """Record the target and refuse to run it."""

        calls.append(target)
        raise AssertionError(f"the query must not run make {target}")

    try:
        check_linkage(repo, data, forbidden)
    except AssertionError as error:
        assert "must not run make" in str(error)
    else:
        raise AssertionError("the seam must be consulted for each registered module")
    assert calls, "the seam must be consulted for each registered module"
