# Verification gates: enforce production linkage, explicit trust boundaries and attributable proof failures

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: COMPLETE

Branch:
`issue-157-verification-gates-enforce-production-linkage-explicit-trust-boundaries-and-attributable-proof-failures`

Roadmap item: none. This plan closes GitHub issue
[#157](https://github.com/leynos/mapsplice/issues/157), a work package of the
[#155](https://github.com/leynos/mapsplice/issues/155) verification programme.
The user supplied the coding plan in the task packet and instructed its
execution, so the approval gate is satisfied by that standing instruction.

## Purpose / big picture

Mapsplice already pins Verus, proves a small set of production-used kernels,
rejects a deliberately false smoke proof, and checks that each ledger claim
names a declaration in `src/`. Those checks are necessary but not sufficient. A
name in `src/`, a source hash, a proof count, or a green exit status does not
show that the verified body is the body the product compiles, that its
arguments are prepared as assumed, or that a change to the production body is
rejected for the intended reason.

After this change, a maintainable obligation manifest records each claim's
executable definition, production callers, specification, input domain,
prerequisites, proof entry point, trust dependencies, result class, witnesses,
negative controls, recorded result, and reviewed status. A static gate fails
when a claim, proof module, witness, trust inventory entry, or mutation control
disappears or becomes unregistered. Verus outcomes are classified by cause, not
by exit code plus a banner, and mutation controls run the production-used body
in an isolated revision-attributed copy and require the intended contract to
reject the defect. Documentation states exactly which linkage properties the
tooling checks, which require review, and which external semantics remain
trusted.

Normal CLI behaviour is unchanged. The cost is more CI runtime and a manifest
that must be maintained alongside each new proof.

## Constraints

- Extend the existing harness. Do not add a second verification system: the
  pinned `rust-prover-tools` runner, `make verus`, `make verus-selftest`, the
  shared-kernel macro splice, the ledger, and
  `scripts/check-verification-ledger.sh` remain the only path.
- A static name check is a review aid, never a call-graph proof. Production
  reachability is evidenced by integration tests and targeted mutations, and
  those are test evidence rather than formal proofs.
- No `assume`, admitted lemma, axiom, or `external_body` may assert an
  obligation the programme exists to discharge. Every local occurrence is
  inventoried; every external dependency is named against the current pin.
- Mutation controls run in isolated `git archive` copies attributed to `HEAD`,
  never mutate the working tree, and never install a prover or terminate other
  agents' builds.
- The false-proof smoke control is runner liveness only; it is not a
  non-vacuity witness for every theorem.
- Existing formatting, lint, typecheck, tests, Markdown, Mermaid, spelling, and
  verification checks continue to pass.
- CI keeps the repository's pinned provisioning and resource policy: Verus and
  Z3 come from the shared `install-prover-tools` action, Cargo caches come from
  pinned shared actions, and the mutation sweep is scoped to the mandatory
  control on pull requests.

## Tolerances (exception triggers)

- If the pinned Verus release cannot be run locally (provisioning absent or
  unhealthy admission), capture fixtures on a host where it can, or record the
  exact blocker and leave the affected evidence explicitly open. Do not
  substitute synthetic counts for real output.
- If `cargo test` in the mutation copy cannot compile for a reason unrelated to
  the mutation, the control reports an infrastructure failure and does not
  count as a successful kill.
- If a generated fixture or documentation byte-identity check churns on an
  unrelated commit, stop and restore the contract rather than accepting the
  churn.

## Risks

- A manifest that merely restates the ledger adds maintenance without adding
  evidence. The mitigation is that every non-open claim must be registered in
  the ledger by ID, and every proven claim must name a theorem that the gate
  finds inside a `verus!` block, a production include and expansion of the same
  shared body, and at least one reviewed witness.
- Mutation controls are expensive. Only the guard-drop selector mutation is
  mandatory on pull requests; the remaining mutations run by dispatch or
  schedule. The controls share one scratch copy and one clean baseline per
  module where possible, and they run serially.
- Classifying by diagnostic text is brittle across Verus upgrades. Fixtures are
  captured from the pinned release, carry provenance, and are recaptured after
  a pin bump; the text is documented as an observed machine interface rather
  than a supported one.
- The static gate can be gamed by text that resembles a real splice. The
  manifest labels caller checks as review aids, and the mutation controls and
  production witnesses catch a caller that bypasses the kernel.

## Progress

- [x] M1: Obligation manifest, static gate, ledger IDs, and Makefile
      registration. `verus/obligations.toml`, the standard-library Python
      modules listed in the developers' guide, `make
      check-verification-manifest`, ledger IDs, and the negative and positive
      contract tests are in place.
- [x] M2: Cause-based Verus outcome classification with captured pinned-release
      diagnostics, routed through `make verus` and `make verus-selftest`.
      Nine outcomes, ten fixtures with provenance, interpreter-launched stubs,
      and exact invocation-count assertions are in place.
- [x] M3: Revision-attributed mutation controls with branch-specific production
      witnesses, plus the positive fallback and precedence witnesses. The four
      manifest mutations, `git archive` attribution, JSON evidence, and 14
      synthetic-repository tests are in place.
- [x] M4: Mandatory mutation evidence in the Verus workflow, workflow contract
      tests, and documentation of evidence categories, review items, and trust
      boundaries. The workflow, the dispatch input, the build-standard and
      workflow contract tests, the evidence/linkage tables, the developers'
      guide, the contributing guide, and the ADR amendment are written. Both
      continuous-integration workflows pass on the head commit, including the
      mandatory production-body mutation control and the evidence upload.

## Surprises & discoveries

- The pinned runner exits non-zero with only
  `Verus binary not found after install: <path>` when `--no-install-missing`
  cannot find Verus. There is no banner and no summary, so the existing
  `make verus` would report a shell failure but the selftest is what currently
  catches a missing install. The classifier must reject a summary-less run even
  when a future runner exits zero.
- A proof file that omits `use vstd::prelude::*;` is rejected before type
  checking with `error: Error: The verus_builtin crate was not imported`. This
  is a compiler/configuration failure, not a verification result.
- A clean `verus/lib.rs` run reports `24 verified, 0 errors` on
  `0.2026.09.06.8dea4a2`. Both selector body mutations (guard drop and lost
  local precedence) are rejected at `verus/lib.rs` line 108 with
  `postcondition not satisfied` and `23 verified, 1 errors`, naming
  `result == select_resolution_spec(...)`.
- `Verus proofs failed (exit 1).` is printed for verification rejections and
  for compiler failures alike, so the banner alone cannot distinguish them.
- The pinned release prints a second `error:` line,
  `error: aborting due to 1 previous error`, after the verification summary.
  The classifier must ignore that line when pairing failures with locations, or
  every real rejection looks like two failures.
- Several new modules crossed the repository's 400-line limit on their first
  draft. They were split by responsibility (records, witnesses, recorders, test
  support) rather than by trimming documentation.
- The host's shared Cargo build-directory lock was held by other agents'
  builds for an extended period. The gate was left queued rather than starting
  a second build, as the compile-admission policy requires.

## Decision log

- The manifest is TOML read with the standard-library `tomllib` (Python 3.11+,
  CI 3.12/3.13). JSON would lose comments and table ergonomics for no gain.
- Claim IDs live in the ledger's first column, executable functions stay in the
  second, so the existing awk checker still reads `$3` and its substitution
  contract and fixture are unchanged in behaviour.
- The classifier emits exactly one of nine outcomes: `verified`,
  `expected_rejection`, `unexpected_acceptance`, `unexpected_rejection`,
  `compiler_error`, `unsupported_feature`, `empty_proof_set`,
  `startup_failure`, and `timeout`. Compiler errors take precedence over the
  rejection banner. A rejection is accepted only when the recorded obligation
  and location are present and the item total is conserved.
- Mutation controls are declared in the manifest and executed by
  `scripts/verification_gate.py mutate`. The existing source-span script's two
  mutations are migrated into the manifest rather than kept as a parallel
  system; the script remains only until the migration is validated, then is
  removed in favour of the manifest.
- The mandatory mutation is the selector fragment-guard drop. Its proof leg
  rejects at the `select_resolution` `ensures`; its Cargo leg first fails the
  `remap_kernel.rs` compile-time self-check, then compiles once only that
  self-check block is removed, and its production witness must fail with
  `DanglingDependency`.
- Local precedence is witnessed by the golden case
  `c3_nested_bullet_requires_rewrite`; the insert-before nested-bullet CLI test
  is not a guard-drop witness because it can pass for the wrong reason.
- External trust is recorded against the pins in `tools/verus/VERSION` and
  `tools/rust-prover-tools/REF`, plus the vstd `Option::is_some` contract and
  its open transitive-activation review item. The vstd inventory is explicitly
  not claimed exhaustive.

## Plan of work

### M1: obligation manifest and static gate

Create `verus/obligations.toml` with claim, proof-module, mutation, trust,
witness, and evidence tables. Add `scripts/verification_gate.py` with a
`check-manifest` subcommand, and wire `check-verification-manifest` into
`make lint` beside `check-verification-ledger`.

The gate validates required fields, unique IDs, witness and mutation
references, result-class to evidence-category mapping, reviewed status for
proven claims, open completion items, and evidence-category rules. It checks
macro includes and expansions in both the proof and the ungated production
module, the proof wrapper's `ensures`, theorem definitions inside `verus!`, and
Make proof-entry-point registration through `make -n` with a recording
`VERUS_RUN`. It audits `cfg` and `cfg_attr` in the shared and registration
files, validates witness files, functions, test attributes, and registration,
and scans `verus/**/*.rs` plus recursively included files for trust constructs.
It compares ledger claim IDs with non-open manifest claim IDs.

Add claim IDs to the ledger's first column and update
`tests/data/verification_ledger/real.md` byte-for-byte. Add the manifest field
and linkage tests to `tests/verus_harness/` and negative cases to the Python
workflow-contract suite.

### M2: attributable outcome classification

Capture real output from the pinned release into `tests/data/verus_output/`
with provenance: installation, clean verification, smoke rejection, guard-drop
mutation and its diff, syntax error, type/compiler error, unsupported feature,
missing install, and an empty proof file. Record the observed banner, summary,
obligation, compiler, parse, and unsupported markers in a fixture index.

Add `classify` to `scripts/verification_gate.py`: run the command with a
configurable timeout and combined output, parse the markers, and emit one of
the nine outcomes. Route `make verus` and `make verus-selftest` through it with
the manifest's module baselines. Extend the Rust fake-runner harness to serve
the captured fixtures through an interpreter, log NUL-separated argv, clear
`MAKEFLAGS`/`MFLAGS`/`MAKELEVEL`, and assert outcomes and invocation counts.

### M3: revision-attributed mutation controls

Add `mutate --mandatory` and `mutate --id` to `scripts/verification_gate.py`.
Each mutation records `HEAD`, exports the tracked revision with `git archive`,
links the pre-provisioned `.verus/` tree read-only, uses a temporary-root
`CARGO_TARGET_DIR`, and never installs a prover. For every mutation: require a
clean `verified` baseline, require the find text exactly once, run the proof
leg and require `expected_rejection` at the recorded obligation and location,
then run the Cargo leg with branch-specific witnesses. The selector mutations
first require the body-only edit to fail at the `remap_kernel.rs` const
assertion, then remove only that self-check block with named auxiliary edits
and require every witness to fail with `FAILED` and no other cause. A passing
witness is reported as `production_bypass`.

Write JSON evidence with the revision, pins, diff, outcomes, and log digests;
compare against the manifest's recorded result; restore pristine files between
mutants; clean up in `finally`; retain failure logs.

Add the positive public-operation fallback witness (target
`1.1.1 Prerequisite`, fragment task `9.9.9`, no local mapping, one cross-source
mapping, expected `Requires 1.1.2.`), a fragment-local precedence witness, and
a matching `RenumberPlan` unit case. Record them as sampled reachability and
precondition evidence, not proofs.

### M4: CI registration and documentation

Add the mandatory control to `.github/workflows/verus.yml` after the proof and
smoke steps, with build-tool installation, `$HOME/.local/bin` registration, and
preflight before the control. Add a `workflow_dispatch` input selecting all
manifest mutations; pull requests run only the mandatory set. Upload evidence
with a SHA-pinned action. Keep provisioning and caching in the pinned shared
actions.

Extend the Rust workflow contract tests for step order, provisioning, no
`continue-on-error` or `if:` on the mutation step, SHA pins, evidence upload,
the dispatch input, and installer-owned caching. Register `verus.yml` in the
build-standard CI step list and add install/preflight/flag-order checks to the
Python build-standard tests.

Update `docs/verification.md` with the evidence-category table and the linkage
table separating tooling checks, review items, and trusted components; update
`docs/contributing.md` with the new gate and the increased runtime; note
fixture recapture after a pin bump. Keep the ledger and its fixture
byte-identical.

## Outcomes & retrospective

The manifest, classifier, mutation controls, CI registration, and documentation
are in place. The following evidence was observed on the implementation head:

- `make check-fmt`, `make markdownlint`, `make spelling`, and
  `make interrogate` pass.
- `make lint` passes: the verification ledger, the obligation manifest, domain
  purity, Clippy with warnings denied, Whitaker, yamllint, and actionlint.
- `make typecheck` and `make test` pass, including the unit, integration,
  behavioural, golden, trybuild, and doctest suites.
- `make verus` reports `24 verified, 0 errors`; `make verus-selftest` reports
  `0 verified, 1 errors` and is classified `expected_rejection`.
- The pull-request `verify` workflow passes `make verus`, `make verus-selftest`,
  the build-tool preflight, and the mandatory production-body mutation control,
  and uploads the JSON evidence.
- The pull-request `build-test` workflow passes formatting, typecheck, Markdown,
  Mermaid, lint, interrogate, spelling, the workflow-contract suite, and the
  coverage tests.

Two environment observations are worth carrying forward. First, the shared
development host's compile-admission queue made a cold Cargo build in the
mutation scratch copy exceed a one-hour subprocess timeout; the control
classified that as `timeout` rather than a failed witness, and the same control
passes on the dedicated CI runner. Second, an external cleanup removed the
repository's `target/` directory while a control was running; the evidence
writer now recreates its directory, so this cannot silently discard the record.

The residual obligations are the behavioural children recorded as open in the
manifest (#158-#165 and #167) and the sampled evidence for #166. No open item
is presented as proved.

## Verification plan

- `make check-fmt` (Rust and Markdown formatting).
- `make lint` (ledger, manifest, domain purity, Clippy, Whitaker, YAML,
  actionlint).
- `make typecheck`.
- `make test` (Rust unit, integration, behavioural, golden, harness).
- `make test-workflow-contracts` (Python classifier, manifest, and mutation
  contract tests).
- `make markdownlint`, `make spelling`, and `make nixie`.
- `make verus` (24 verified, 0 errors on the pin).
- `make verus-selftest` (smoke proof rejected for its own assertion).
- `make verus-mutation-controls` (mandatory mutation rejected for the recorded
  obligation with attributable Cargo witnesses).

Acceptance for each milestone is the full applicable gate set plus a CodeRabbit
review with no unresolved concerns before the next milestone starts.

## Idempotence and recovery

Mutation controls operate only on exported copies. Re-running a control starts
from a fresh `git archive` of `HEAD`, so a previous failure leaves no state.
Test fixtures are regenerated only by the documented capture procedure and are
committed with provenance. A failed gate leaves the working tree untouched; the
only mutable artefacts are under the output directory.

## Artefacts and notes

- `verus/obligations.toml`: the obligation manifest.
- `scripts/verification_gate.py`: manifest validation, outcome classification,
  and mutation controls.
- `tests/data/verus_output/`: captured pinned-release diagnostics with
  provenance.
- `tests/workflow_contracts/verification_gate_test.py`: classifier, manifest,
  and mutation contract tests.
- `tests/verus_harness/`: Make-target and workflow contract tests.
- `docs/verification.md`, `docs/contributing.md`: linkage, evidence categories,
  review items, and trust boundaries.

## Interfaces and dependencies

`scripts/verification_gate.py` is a standard-library-only Python 3.11+ program.
Subcommands: `check-manifest [--repo-root DIR]`,
`classify --expect {verified,expected_rejection} --module FILE [--repo-root DIR]
[--obligation NAME] [--obligation-text TEXT] [--expected-verified N]
[--expected-errors N] [--expected-file FILE] [--timeout SECONDS]
[--log FILE] -- COMMAND…`,
and
`mutate [--mandatory | --all | --id ID…] [--repo-root DIR] [--verus-run COMMAND]
[--cargo COMMAND] [--output-dir DIR] [--timeout-verus SECONDS]
[--timeout-cargo SECONDS]`.
`--module` is required for `classify`. The `mutate` selectors are optional and
mutually exclusive, and the default is `--mandatory`, which is what pull
requests run.

Exit status 0 means the expectation was met; 1 a classified mismatch or an
unresolved manifest obligation; 2 a usage or infrastructure error; and 130 an
interrupted `mutate`, which writes an `interrupted` evidence record and then
attempts to remove its archive copy, suppressing removal errors. The Makefile
invokes the gate through `PYTHON`/`VERIFICATION_GATE`, and CI invokes the same
Make targets. The Verus workflow's `workflow_dispatch` input `mutations` selects
`mandatory` (pull requests) or `all`.

## Revision note

Initial plan created for issue #157 implementation.

Revision 2 (14 December 2026): merged `main` at 3125795, which landed the
anchor kernel from #158. Registered the anchor claims, added the anchor
mutation control, recaptured the classifier fixtures for the 46-item baseline,
and broadened the anchor property test. Addressed two CodeRabbit review rounds:
cause-attributed mutation legs, an injectable Make and span-lookup seam, and
the exit-status and module documentation recorded above.
