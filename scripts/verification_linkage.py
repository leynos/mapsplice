"""Check production linkage against the proof and the shared executable body.

These checks are structural. They establish that the proof and the product
include and expand the same shared body, that the production registration is
not `cfg`-gated, that the named theorems live inside a `verus!` block in the
proof closure, and that the recorded `ensures` obligation is present. They do
not establish a call graph: a caller name is a review aid, and production
reachability is evidenced by the named integration tests and mutation
controls. Witness and trust checks live in [`verification_witnesses`].
"""

from __future__ import annotations

import re
from pathlib import Path

from verification_common import (
    CommandResult,
    include_paths,
    proof_closure,
    read_text,
    run_command,
    strip_comments,
    strip_comments_and_literals,
)
from verification_rust import (
    attributes_before,
    declaration_range,
    find_declaration,
    inside_any,
    keyword_block_ranges,
)
from verification_witnesses import check_trust_scan, check_witnesses

PROVEN_CLASSES = {
    "executable_body_refinement",
    "local_correctness",
    "cross_stage_preservation",
    "whole_pipeline_composition",
}


def check_linkage(repo: Path, data: dict, make_runner=None) -> list[str]:
    """Return every linkage, witness, and trust problem in `data`.

    `check-manifest` is a validation query, but proving the Make target routes
    the proof through the classifier needs one `make --dry-run`. The dry run
    evaluates no recipe, so it starts no compiler and writes nothing; it is the
    only external call this query makes. `make_runner` is the seam that lets a
    test substitute it (or forbid it), and the real runner is the default.
    """
    checker = LinkageChecker(repo, data, make_runner or _dry_run_make)
    return checker.check()


def _dry_run_make(repo: Path, target: str) -> CommandResult:
    """Return the printed recipe of one Make target without running it."""
    return run_command(
        [
            "make",
            "--no-print-directory",
            "--dry-run",
            target,
            "VERUS_RUN=verification-recording-runner",
        ],
        repo,
        60,
    )


class LinkageChecker:
    """Validate the structural obligations of the obligation manifest."""

    def __init__(self, repo: Path, data: dict, make_runner=None) -> None:
        """Store the repository root, parsed manifest, and the Make seam."""
        self.repo = repo
        self.data = data
        self.make_runner = make_runner or _dry_run_make
        self.problems: list[str] = []
        self.modules = {module.get("path"): module for module in data.get("module", [])}
        self.claims = [claim for claim in data.get("claim", []) if claim.get("result_class")]
        self.claim_index = {claim.get("id"): claim for claim in data.get("claim", [])}

    def check(self) -> list[str]:
        """Run every linkage check and return the problems found."""
        self._check_modules()
        self._check_wrapper()
        for claim in self.claims:
            self._check_claim(claim)
        self.problems.extend(check_witnesses(self.repo, self.data))
        self.problems.extend(check_trust_scan(self.repo, self.data))
        return self.problems

    def _problem(self, message: str) -> None:
        """Record one problem."""
        self.problems.append(message)

    def _text(self, relative: str) -> str | None:
        """Read a repository-relative file, reporting a missing file once."""
        path = self.repo / relative
        if not path.is_file():
            self._problem(f"manifest: expected file {relative} is missing")
            return None
        return read_text(path)

    def _check_modules(self) -> None:
        """Check proof modules, their baselines, and Make registration."""
        for path, module in self.modules.items():
            if not isinstance(path, str):
                self._problem("manifest: module entry has no path")
                continue
            self._text(path)
            self._check_module_counts(path, module)
            self._check_make_registration(path, module)

    def _check_module_counts(self, path: str, module: dict) -> None:
        """Require integer counts that account for every verified item."""
        expected = module.get("expected_verified")
        total = module.get("proof_total")
        errors = module.get("expected_errors")
        if not isinstance(expected, int) or expected < 0:
            self._problem(
                f"manifest: module {path} expected_verified must be a non-negative integer"
            )
        if not isinstance(total, int) or not isinstance(errors, int):
            self._problem(
                f"manifest: module {path} needs integer proof_total and expected_errors"
            )
        elif isinstance(expected, int) and total != expected + errors:
            self._problem(
                f"manifest: module {path} proof_total must equal "
                "expected_verified + expected_errors"
            )

    def _check_make_registration(self, path: str, module: dict) -> None:
        """Require the module's Make target to route the proof through classify."""
        target = module.get("make_target")
        if not isinstance(target, str) or not target:
            self._problem(f"manifest: module {path} has no make_target")
            return
        result = self.make_runner(self.repo, target)
        if result.returncode != 0:
            self._problem(f"manifest: make {target} failed its dry run: {result.output.strip()}")
            return
        # `make --dry-run` prints a continued recipe as one line per physical
        # line, so the logical command is assembled before it is inspected.
        logical = re.sub(r"\\\n", " ", result.output)
        invocations = [
            line.strip()
            for line in logical.splitlines()
            if "verification_gate.py" in line and "classify" in line
        ]
        if not invocations:
            self._problem(
                f"manifest: make {target} does not route the proof through the classifier"
            )
            return
        first = Path(invocations[0].split()[0]).name
        if not first.startswith("python"):
            self._problem(
                f"manifest: make {target} must invoke the classifier, not merely print its "
                "command"
            )
        # The arguments must belong to the classifier invocation itself, not to
        # a later recipe line that merely prints them.
        joined = " ".join(invocations)
        for required in (f"--proof-file {path}", f"--module {path}"):
            if required not in joined:
                self._problem(f"manifest: make {target} does not pass {required!r}")

    def _check_wrapper(self) -> None:
        """Require the proof wrapper to emit the contract on its verified arm."""
        wrapper = "src/roadmap/verified_function.macro.rs"
        text = self._text(wrapper)
        if text is None:
            return
        stripped = strip_comments_and_literals(text)
        for phrase in (
            "requires $($requirement)*",
            "ensures $($postcondition)*",
            "invariant $($invariant)*",
            "decreases $($decrease)*",
        ):
            if phrase not in stripped:
                self._problem(f"manifest: {wrapper} verified arm does not emit {phrase!r}")

    def _check_claim(self, claim: dict) -> None:
        """Check one claim's category-specific linkage."""
        category = claim.get("result_class")
        claim_id = claim.get("id")
        executable_file = claim.get("executable_file")
        executable = claim.get("executable_function")
        if isinstance(executable_file, str) and isinstance(executable, str):
            text = self._text(executable_file)
            masked = strip_comments_and_literals(text) if text is not None else ""
            if text is not None and find_declaration(masked, executable) is None:
                self._problem(
                    f"manifest: claim {claim_id} executable {executable} is not declared in "
                    f"{executable_file}"
                )
        if category in PROVEN_CLASSES:
            self._check_proven_linkage(claim)
        if category == "type_enforced":
            self._check_type_enforced(claim)
        if category in {"checked_output", "sampled", "type_enforced"}:
            for caller in claim.get("production_callers", []) or []:
                self._check_caller(claim_id, caller)
        if category == "open" and not claim.get("completion_issue"):
            self._problem(f"manifest: open claim {claim_id} has no completion issue")

    def _check_caller(self, claim_id: str, caller: dict) -> None:
        """Check that a recorded production caller is a real declaration."""
        file_name = caller.get("file")
        function = caller.get("function")
        if not isinstance(file_name, str) or not isinstance(function, str):
            return
        text = self._text(file_name)
        masked = strip_comments_and_literals(text) if text is not None else ""
        if text is not None and find_declaration(masked, function) is None:
            self._problem(
                f"manifest: claim {claim_id} caller {function} is not declared in {file_name}"
            )

    def _check_proven_linkage(self, claim: dict) -> None:
        """Check the shared-body splice, ensures, theorems, and registration."""
        claim_id = claim.get("id")
        proof_module = claim.get("proof_module")
        shared_file = claim.get("shared_body_file")
        if proof_module not in self.modules:
            self._problem(
                f"manifest: claim {claim_id} proof module {proof_module!r} is not registered"
            )
            return
        proof_text = self._text(proof_module)
        shared_text = self._text(shared_file)
        production_text = self._text(claim.get("production_module"))
        if proof_text is None or shared_text is None or production_text is None:
            return
        self._check_shared_macro(claim_id, shared_file, shared_text)
        self._check_include(
            claim_id, "proof", proof_module, claim.get("proof_include"), shared_file
        )
        self._check_include(
            claim_id,
            "production",
            claim.get("production_module"),
            claim.get("production_include"),
            shared_file,
        )
        closure = proof_closure(self.repo, proof_module)
        closure_text = "\n".join(
            strip_comments_and_literals(read_text(path)) for path in closure
        )
        if claim.get("proof_expansion") not in closure_text:
            self._problem(
                f"manifest: claim {claim_id} proof expansion {claim.get('proof_expansion')!r} "
                "is missing from the proof closure"
            )
        production_code = strip_comments_and_literals(production_text)
        expansion = claim.get("production_expansion")
        if expansion not in production_code:
            self._problem(
                f"manifest: claim {claim_id} production expansion "
                f"{expansion!r} is missing from "
                f"{claim.get('production_module')}"
            )
        else:
            self._check_expands_to_definition(claim_id, expansion, shared_text)
        self._check_registration(claim)
        self._check_ensures(claim, closure)
        self._check_theorems(claim, closure)
        self._check_cfg(claim, shared_text, proof_text, production_text)
        for caller in claim.get("production_callers", []) or []:
            self._check_caller(claim_id, caller)

    def _check_expands_to_definition(self, claim_id: str, expansion: str, shared: str) -> None:
        """Require the expansion to name a macro that emits an executable body."""
        macro = re.match(r"([A-Za-z0-9_]+)!", expansion)
        if macro is None:
            return
        name = macro.group(1)
        stripped = strip_comments_and_literals(shared)
        if f"macro_rules! {name}" not in stripped:
            self._problem(
                f"manifest: claim {claim_id} expansion {expansion!r} names no macro defined in "
                "the shared body"
            )
            return
        # A body-expression macro (the selector) emits a value inside a
        # function the caller declares; a kernel macro emits the whole
        # function. Either way the expansion must reach executable text.
        emits_function = re.search(r"\bfn\s+[A-Za-z0-9_]+", stripped) is not None
        emits_expression = re.search(r"=>\s*\{", stripped) is not None
        if not emits_function and not emits_expression:
            self._problem(
                f"manifest: claim {claim_id} shared macro {name} emits no executable text"
            )

    def _check_shared_macro(self, claim_id: str, shared_file: str, text: str) -> None:
        """Require the shared body to define the named macro."""
        macro = self.claim_index.get(claim_id, {}).get("shared_macro")
        if isinstance(macro, str) and f"macro_rules! {macro}" not in strip_comments_and_literals(
            text
        ):
            self._problem(
                f"manifest: claim {claim_id} shared macro {macro} is missing from {shared_file}"
            )

    def _check_include(
        self, claim_id: str, leg: str, module: str, include: str, shared_file: str
    ) -> None:
        """Require `include!("...")` in `module` and resolve it to the shared body."""
        if not isinstance(include, str):
            return
        text = read_text(self.repo / module)
        if include not in include_paths(text):
            self._problem(
                f"manifest: claim {claim_id} {leg} include {include!r} is missing from {module}"
            )
            return
        resolved = (self.repo / module).parent / include
        if resolved.resolve() != (self.repo / shared_file).resolve():
            self._problem(
                f"manifest: claim {claim_id} {leg} include {include!r} resolves to {resolved} "
                f"rather than {shared_file}"
            )

    def _check_registration(self, claim: dict) -> None:
        """Require an ungated production module registration."""
        claim_id = claim.get("id")
        file_name = claim.get("production_registration")
        marker = claim.get("production_registration_marker")
        text = self._text(file_name)
        if text is None:
            return
        offset = strip_comments(text).find(marker)
        if offset == -1:
            self._problem(
                f"manifest: claim {claim_id} production registration {marker!r} is missing "
                f"from {file_name}"
            )
            return
        attributes = attributes_before(text, offset)
        if attributes & {"cfg", "cfg_attr"}:
            self._problem(
                f"manifest: claim {claim_id} production registration {marker!r} is cfg-gated"
            )

    def _check_ensures(self, claim: dict, closure: list[Path]) -> None:
        """Require the obligation in the executable function's own ensures clause."""
        claim_id = claim.get("id")
        needle = claim.get("ensures_contains")
        function = claim.get("executable_function")
        if not isinstance(needle, str) or not isinstance(function, str):
            return
        candidates = list(closure)
        ensures_file = claim.get("ensures_file")
        if isinstance(ensures_file, str):
            candidates.append(self.repo / ensures_file)
        for path in candidates:
            if not path.is_file():
                continue
            masked = strip_comments_and_literals(read_text(path))
            span = declaration_range(masked, function)
            if span is None:
                continue
            start, end = span
            lines = masked.splitlines()[start - 1:end - 1]
            body = "\n".join(lines)
            # The contract sits between the signature and the body. Once the
            # parameter list closes, the first line that opens the body is the
            # `{` after `ensures ...`; anything in the body is not a promise.
            contract = self._contract_before_body(body)
            if needle in contract:
                return
        self._problem(
            f"manifest: claim {claim_id} ensures obligation {needle!r} is missing from "
            f"the {function} ensures clause in {ensures_file}"
        )

    @staticmethod
    def _contract_before_body(body: str) -> str:
        """Return the signature and contract text before the function body."""
        depth = 0
        started = False
        for index, character in enumerate(body):
            if character == "(":
                depth += 1
                started = True
            elif character == ")":
                depth -= 1
            elif character == "{" and started and depth == 0:
                return body[:index]
        return body

    def _check_theorems(self, claim: dict, closure: list[Path]) -> None:
        """Require every named theorem to be a proof fn inside a verus! block."""
        claim_id = claim.get("id")
        for theorem in claim.get("theorems", []) or []:
            if not self._theorem_found(theorem, closure):
                self._problem(
                    f"manifest: claim {claim_id} theorem {theorem} is not a proof fn inside a "
                    "verus! block of the proof closure"
                )

    def _theorem_found(self, theorem: str, closure: list[Path]) -> bool:
        """Return whether `theorem` is a proof fn inside a verus! block."""
        pattern = re.compile(rf"\bproof\s+fn\s+{re.escape(theorem)}\s*(?:<[^>]*>)?\s*\(")
        for path in closure:
            stripped = strip_comments_and_literals(read_text(path))
            match = pattern.search(stripped)
            if match is not None and inside_any(
                match.start(), keyword_block_ranges(stripped, "verus!")
            ):
                return True
        return False

    def _check_cfg(
        self, claim: dict, shared_text: str, proof_text: str, production_text: str
    ) -> None:
        """Reject conditional compilation on the shared body, proof, and splice."""
        claim_id = claim.get("id")
        for label, text in (("shared body", shared_text), ("proof module", proof_text)):
            stripped = strip_comments_and_literals(text)
            if re.search(r"#\[cfg(?:_attr)?\b", stripped):
                self._problem(
                    f"manifest: claim {claim_id} {label} carries a cfg or cfg_attr attribute"
                )
        include = claim.get("production_include")
        expansion = claim.get("production_expansion")
        markers = []
        if isinstance(include, str):
            markers.append((f'include!("{include}")', "production include"))
        if isinstance(expansion, str):
            markers.append((expansion, "production expansion"))
        for marker, label in markers:
            offset = strip_comments(production_text).find(marker)
            if offset == -1:
                continue
            if attributes_before(production_text, offset) & {"cfg", "cfg_attr"}:
                self._problem(
                    f"manifest: claim {claim_id} {label} is cfg-gated in the production module"
                )

    def _check_type_enforced(self, claim: dict) -> None:
        """Require the compile-time self-check to exist."""
        claim_id = claim.get("id")
        enforced = claim.get("type_enforced_by")
        if not isinstance(enforced, dict):
            return
        text = self._text(enforced.get("file"))
        live = strip_comments(text) if text is not None else ""
        if text is not None and enforced.get("contains") not in live:
            self._problem(
                f"manifest: type-enforced claim {claim_id} marker is missing from "
                f"{enforced.get('file')}"
            )