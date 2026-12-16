# Separate roadmap-domain errors from export and filesystem errors

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: IN PROGRESS

Branch: `issue-211-separate-domain-errors-from-export-and-filesystem-errors`

Roadmap item: none.

The task packet supplies the outcome, constraints, acceptance criteria, and a
four-task coding plan, and instructs implementation. That standing instruction
satisfies the approval gate, so this plan is executed as written and updated as
evidence accumulates.

## Purpose / big picture

`mapsplice` is a Rust CLI that splices roadmap-shaped Markdown. Its public
error type `MapspliceError` currently mixes three concerns: roadmap grammar and
dependency failures, export-contract failures, and filesystem failures. Every
construction site in the roadmap domain names the crate-wide enum, so the
domain imports an adapter-facing type and cannot state its own error contract.

After this change, a caller can run the same commands and observe identical
diagnostics, classes, and exit statuses, while the code is split so that:

1. `RoadmapError` owns the grammar, dependency, anchor, completion, parse, and
   render failures, with `RoadmapResult<T>` as its result alias.
2. `ExportError` stays at the export boundary and is constructed only under
   `src/export_command`.
3. `MapspliceError::Io` stays at the filesystem adapter `src/fs.rs`.
4. `MapspliceError` becomes the CLI-boundary enum that wraps a `RoadmapError`
   transparently and is converted at `run_request`, the export command, and
   `main`.

A reader can observe success by failing the same commands as before and seeing
the same `Display` text, the same `class()` string, and the same `source()`
presence. The new domain-purity rule rejects the crate error names inside
`src/roadmap`, so a future leak fails `make lint`.

## Constraints

- `Display` output, `class()` output, and `source()` presence for every
  existing failure must remain unchanged. `tests/error_contract.rs` pins them
  before the refactor and must pass both before and after.
- `make check-domain-purity` must pass throughout, including for every
  intermediate commit.
- `make check-fmt`, `make typecheck`, `make lint`, `make test`, and
  `make markdownlint` must pass before delivery.
- `src/roadmap` production files must not name `MapspliceError`,
  `ExportError`, or `crate::error` after the change.
- No new dependencies. No behaviour changes in parsing, splicing, rendering,
  export bytes, metrics, or exit status.
- The public API change is authorized by issue #211: `parse_roadmap`,
  `parse_fragment`, `parse_anchor`, `apply_command`, `render_roadmap`, the
  number constructors, and `RoadmapAnchor::from_str` return `RoadmapResult`;
  `SourceLocation`, `RoadmapError`, and `RoadmapResult` are re-exported from
  the crate root. This crate is unpublished (`publish = false`), so no deployed
  consumer requires a compatibility layer.
- The 400-line file limit, module documentation, doc-comment placement, custom
  assertion messages, and en-GB-oxendict spelling rules in `AGENTS.md` apply.
- Completed ExecPlans are historical; this plan is not retroactively updated
  after merge.

## Tolerances (exception triggers)

- Files: more than 90 non-ExecPlan files changed, excluding generated output.
- Code: more than 1,800 net lines of Rust test and production changes.
- Configuration: any change outside `Makefile`,
  `scripts/check-domain-purity.sh`, and `.github/` would exceed scope; none is
  planned.
- Documentation: more than 250 net lines across `docs/developers-guide.md`,
  `docs/migrations/0.2.0.md`, and this ExecPlan. The ExecPlan is excluded.
- Interface: any public change beyond the list in `Constraints`.
- Dependencies: any new crate or version change.
- Architecture: any plan to keep a roadmap-domain path that names an
  adapter-facing error type, or any plan to move filesystem or export
  construction into `src/roadmap`.
- Iterations: three failed attempts at the same gate without a materially new
  diagnosis.

Counting base is the merge base `aebf1d7` (`git diff --numstat aebf1d7`).
Generated `target/` output and the ExecPlan file are excluded. No comparable
history of repeated budget increases exists in this repository.

Rebase scope (2026-12-09): the branch was rebased onto `bc8f2b1` after #158
merged, so a comparison from `aebf1d7` includes inherited #158 work. That
comparison changes 96 non-ExecPlan files and 4,294 net Rust lines, which
exceeds both triggers; it is not PR-owned scope and is not a regression in this
change. Against the current target after the 2026-12-15 merge, the split
changes 93 non-ExecPlan files and 1,508 net Rust lines under `src/` and
`tests/`. The line count is within the 1,800-line trigger; the file count
exceeds the 90-file trigger by three, and that exception is recorded rather
than assumed: the extra files are the domain-purity masker module and its Perl
test suite, split out once the gate grew direct tests, plus the test modules
that keep every file under the 400-line limit, so the growth is review tooling
and its tests rather than feature surface. The rebased base is the counting
base for this PR's scope; the original merge-base comparison remains recorded
as history.

## Risks

- Risk: the transparent wrapper changes `source()` behaviour.
  Severity: medium. Likelihood: low. Mitigation: `tests/error_contract.rs`
  asserts `source()` presence and `Display`/`class()` for every case before the
  refactor, and is rerun after.
- Risk: a missed construction site in a nested domain module makes the purity
  gate or the compiler fail. Severity: low. Likelihood: medium. Mitigation: the
  compiler and the new gate enumerate them; migrate module by module and commit
  per milestone.
- Risk: `FromStr::Err` change alters Clap's user-facing anchor diagnostic.
  Severity: low. Likelihood: low. Mitigation: `Display` text is copied
  verbatim, and the CLI process contract tests assert the message.
- Risk: the new purity pattern over-matches unrelated identifiers.
  Severity: low. Likelihood: medium. Mitigation: whole-identifier boundaries,
  accepted cases in `tests/domain_purity.rs`, and a negative control.
- Risk: tests that match on the old flat variants break in ways that hide a
  real behaviour change. Severity: low. Likelihood: medium. Mitigation: only
  the match path changes; expected messages and case tables stay identical.

## Progress

- [x] (2026-12-08 00:00Z) Reconnaissance of the error type, construction sites,
      domain modules, tests, gates, and documentation.
- [x] (2026-12-08 00:00Z) Branch renamed and tracking name chosen; rationale
      recorded in the session.
- [x] (2026-12-08 19:00Z) `EP-M1` contract tests pin `Display`, `class()`, and
      `source()`; the table passed on the unmodified base revision.
- [x] (2026-12-08 19:40Z) `EP-M2` `RoadmapError`, `RoadmapResult`, and the
      domain-owned `SourceLocation` exist; the library type-checks.
- [x] (2026-12-09 03:30Z) `EP-M3` boundaries convert and every caller is
      updated; `check-fmt`, `typecheck`, `lint`, `markdownlint`, `spelling`,
      and `nixie` pass.
- [x] (2026-12-09 03:30Z) `EP-M4` purity gate, documentation, and migration
      notes updated.
- [x] (2026-12-09 05:15Z) `make test` passed on the pre-rebase candidate:
      923 tests and 13 doctests, with no failures or skips, after refreshing
      the verification-ledger fixture.
- [x] (2026-12-09 06:45Z) Four CodeRabbit agent-review rounds completed and
      every finding addressed: validation wording, the `source()` invariant,
      bare/renamed and post-nested boundary imports, `rstest` verdict cases,
      the purity-gate limit note, the `make fmt`/`make nixie` gate sequence,
      and `TestResult` propagation in the shared contract builders.
- [x] (2026-12-09 07:55Z) Rebased onto `origin/main` `bc8f2b1` (#158 proof
      parsing), applied the error split to the new anchor-kernel, validation,
      classification, block-event, and numbered-prefix modules, and adapted
      the new structural tests. All seven gates pass at `ffefa87` with 1017
      tests and 13 doctests.
- [x] (2026-12-16 02:00Z) `EP-M4` extended: the domain-purity gate's
      `use`-tree and qualified-path classification hardened over five review
      rounds, with the masker split into `purity_mask.pm`, `purity_uses.pm`,
      and `purity_paths.pm`; ADR 0030 renumbered to 0031 with a title-derived
      slug and the checkbox-detail ADR amended; the Perl prerequisite and the
      command-level error wrapper documented; and a masker property test added.
      `scripts/purity_mask.t` holds 93 assertions and `tests/domain_purity`
      runs every shape through the real gate.
- [x] (2026-12-17 09:00Z) CI (`build-test`, `verify`, Gecko) is green at head
      `942fdd1`; the pull request is ready pending the hosted review decision.
- [ ] Open the draft PR, reach equilibrium, and merge.

## Surprises & discoveries

- Observation: the plan says "nine existing domain variants", but
  `MapspliceError` currently has ten roadmap-grammar variants, plus `Markdown`.
  Evidence: `src/error.rs` at base `aebf1d7`. Impact: `RoadmapError` carries
  all eleven, because `parse_roadmap` must be able to return a Markdown parse
  failure without naming the crate enum. Documented in the migration notes.
- Observation: `MapspliceError::UnexpectedFragment` is defined but constructed
  nowhere in `src/`. Evidence: `grep -rn UnexpectedFragment src`. Impact: the
  contract test constructs it directly, per the plan, so the public variant and
  its class stay pinned.
- Observation: the remote branch `origin/issue-211-...` did not exist at the
  start. Impact: upstream is set by the first `git push -u`.
- Observation: several domain modules import the crate result alias through
  nested `use crate::{ error::..., ... }` blocks rather than the literal path
  `crate::error::`, so the mechanical import rewrite had to handle both forms.
  Evidence: `grep -rn '^ *error::' src/roadmap` before the nested fix. Impact:
  the compiler enumerated the nested forms; the purity gate now matches
  first-level nested, bare, and renamed forms, while the deeper
  `roadmap::{error::...}` grouping remains a textual limit recorded in D7.
- Observation: focused Cargo builds queue behind other agents on this host and
  take roughly ten minutes even when nothing is wrong. Evidence:
  `build-limits-status` showed a saturated pool during both checks. Impact:
  milestones were validated in batches rather than after every edit.

## Decision log

- D1. Keep `Markdown` inside `RoadmapError` rather than flattening it or
  changing its message. Rationale: `parse_roadmap` returns `RoadmapResult`, and
  the parser failure is a domain input failure, not an export or filesystem
  concern. This preserves the `markdown` class and the exact message.
- D2. Model `MapspliceError` with
  `#[error(transparent)] Roadmap(#[from] RoadmapError)`, mirroring the existing
  `Export` variant. Rationale: a transparent wrapper preserves `Display` and
  delegates `source()`, so the observable contract is unchanged and call sites
  get `?` conversion.
- D3. Move `SourceLocation` into `src/roadmap/source_location.rs` beside the
  parser-position conversion, and re-export it from the crate root. Rationale:
  the domain error owns its coordinates, and the module already documents the
  single parser-to-domain crossing point.
- D4. Keep the metrics and outcome classification based on
  `MapspliceError::Export(ExportError::Drift { .. })`. Rationale: the export
  command boundary remains typed as `MapspliceError`; only the domain returns
  `RoadmapResult`.
- D5. Add the ownership rule to the existing textual gate rather than a new
  script. Rationale: `make lint` already runs the gate, and one rule set keeps
  the failure narrative coherent.
- D6. Extract the dependency-rewrite cases and the help/version metric case
  into sibling test modules. Rationale: `tests/roadmap_ops.rs` already exceeded
  the 400-line file limit at the base revision, and adding the metrics module
  would have widened the breach. The extraction keeps each file within the
  limit and groups related cases without changing any test body.
- D7. Match first-level `error` members in `use crate::{ ... }` in the purity
  gate as well as the literal `crate::error` path. Rationale: the mechanical
  migration revealed that this is the dominant import spelling in the domain,
  and it reaches the same boundary module. The gate matches first-level `error`
  members, including bare or renamed imports and ones that follow a nested
  group, and it rejects aliasing the crate root (`use crate as boundary;`),
  which could otherwise reach the error module without naming it. The remaining
  limit is the deeper `use crate::{ roadmap::{ error::... } }` grouping, which
  the gate does not match; the gate's own comments record the conservative
  breadth that limit buys.

## Outcomes & retrospective

The split is implemented. `RoadmapError` owns the twelve roadmap-domain
variants with their original messages and classes; `MapspliceError` wraps it
transparently and keeps the export, CLI, configuration, and filesystem
variants. The export adapter no longer names the export-contract error, and the
purity gate rejects both the literal `crate::error` path and first-level nested
`use crate::{ error::... }` imports.

The contract table passed on the base revision and after the split, so
`Display`, `class()`, and `source()` are demonstrably unchanged for invalid
anchors, located and unlocated roadmap failures, missing fragments, level
mismatches, missing anchors, dangling dependencies, renderer failures, direct
parser and fragment variants, missing roadmaps, missing committed exports,
drift, and serialization failures.

Lessons: the mechanical import rewrite had to handle both the literal and the
nested crate import spellings; a textual gate should be probed with accepted
near-misses before being trusted; the local Merman CLI had to be aligned with
the CI-pinned 0.8.0 before `make nixie` could run; editing a document that a
test fixture mirrors requires re-copying that fixture; and compile-admission
congestion on this host makes batched gate runs the practical unit of
validation.

## Context and orientation

The repository is a single unpublished Rust package, `mapsplice`, in the Lody
worktree for this session (the repository root; see *Artefacts and notes*),
base revision `aebf1d7`. The library entry points are in `src/lib.rs`; the
binary adapter is `src/main.rs`.

Relevant current structure:

- `src/error.rs` defines `Result<T>`, `SourceLocation`, `MapspliceError`, and
  `ExportError`.
- `src/roadmap/mod.rs` declares the domain modules and re-exports the public
  domain types.
- `src/roadmap/source_location.rs` converts Markdown parser positions into
  `SourceLocation`.
- Domain failures are constructed in `src/roadmap/anchor.rs`,
  `src/roadmap/model.rs`, `src/roadmap/model_task_entry.rs`,
  `src/roadmap/parse/**`, `src/roadmap/ops/**`, `src/roadmap/render*.rs`, and
  `src/roadmap/export/**`.
- `src/export_command/mod.rs` owns export orchestration and constructs
  `ExportError`. `src/roadmap/export/mod.rs` currently serializes and maps to
  `ExportError::Serialization`; this moves outward.
- `src/fs.rs` owns every `MapspliceError::Io` construction.
- `src/cli.rs` and `src/cli_config.rs` construct `Configuration` and `Clap`
  errors; `src/cli_complete.rs` validates the completion suffix.
- Tests matching domain errors: `tests/roadmap_parse.rs`,
  `tests/roadmap_ops.rs`, `tests/roadmap_ops/assertions.rs`,
  `tests/golden/assertions.rs`, `tests/roadmap_export/diagnostics.rs`, and
  `src/export_command/tests.rs`.
- The domain-purity gate is `scripts/check-domain-purity.sh`, tested by
  `tests/domain_purity.rs` and wired as a prerequisite of `make lint`.
- The golden fixture `tests/fixtures/golden/f5_render_failure_in_place/`
  carries an image node, which the rewrite renderer rejects. It supplies the
  renderer-failure contract case.

Gate commands: `make fmt` applies formatting before `make check-fmt`;
`make check-fmt`, `make typecheck`, `make lint`, `make test`,
`make markdownlint`, `make spelling`, and `make nixie` verify the candidate.
`make test` uses `cargo nextest` (falling back to `cargo test`) and doctests.
Cargo builds share a compile admission pool; queued builds are normal. Long
gate output is captured with `tee` under `/tmp`.

## Conformance basis

No upstream Terms of Reference or technical-design document governs this change
beyond the repository design documents:

- `docs/mapsplice-design.md` (error and boundary descriptions, sections 3 and
  12).
- `docs/developers-guide.md` sections 2 and 3 (architecture boundaries and
  public library APIs).
- `docs/migrations/0.2.0.md` (the unreleased public-API record).
- GitHub issue #211 and its acceptance criteria.
- `AGENTS.md` (code style, error handling, testing, and documentation rules).

Named requirements:

- `REQ-domain-own`: roadmap parsing, validation, mutation, and rendering expose
  a domain error enum and result alias.
- `REQ-boundary-own`: `ExportError` is constructed only in the export command
  and `Io` only in the filesystem adapter.
- `REQ-contract`: `Display`, `class()`, and `source()` are unchanged.
- `REQ-purity`: `src/roadmap` names no crate-wide or export error type.
- `REQ-docs`: the migration and developer guides record the change.

Trace links:

```plaintext
issue-211/REQ-domain-own -> EP-M2 -> tests/error_contract.rs + make test
issue-211/REQ-boundary-own -> EP-M3 -> grep + make lint
issue-211/REQ-contract -> EP-M1 -> tests/error_contract.rs
issue-211/REQ-purity -> EP-M4 -> scripts/check-domain-purity.sh + tests/domain_purity.rs
issue-211/REQ-docs -> EP-M4 -> docs/migrations/0.2.0.md + docs/developers-guide.md
```

## Verification plan

### Abstract model

The observable contract is a total function from a deterministic failure
scenario to the triple (`Display` string, `class()` string, `source()`
presence). The refactor may change internal types and match paths but must keep
this triple fixed. The scenarios are finite and named, so a parameterized table
is the proportionate method.

### Invariants and lemmas

- `INV-display`: for each listed scenario, `format!("{error}")` equals the
  recorded string.
- `INV-class`: for each listed scenario, `class()` equals the recorded stable
  class.
- `INV-source`: for each listed scenario except the filesystem failure,
  `source().is_none()` holds, matching the current typed contract. The
  missing-roadmap `Io` scenario instead exposes its underlying `std::io::Error`.
- `INV-conversion`: converting a `RoadmapError` into `MapspliceError` yields the
  same triple as the pre-refactor flat variant. This is the lemma that makes
  the boundary conversion behaviour-preserving.
- `INV-purity`: no production file under `src/roadmap` names
  `MapspliceError`, `ExportError`, or `crate::error`.
- `INV-export-boundary`: `ExportError` construction occurs only under
  `src/export_command`.
- `INV-io-boundary`: `MapspliceError::Io` construction occurs only in
  `src/fs.rs`.

### Axioms (trusted, not verified here)

- `AXIOM-thiserror-transparent`: thiserror's `#[error(transparent)]` forwards
  `Display` to the inner error and `source()` to the inner error's source, as
  documented by thiserror 2.x. The contract test exercises this behaviour
  directly rather than trusting it silently.
- `AXIOM-clap-fromstr`: Clap renders a value-parser `FromStr::Err` through its
  `Display`; the contract scenario for an invalid anchor through
  `run_from_args` exercises it.
- `AXIOM-fs`: the operating-system behaviour behind `std::io::Error` is not
  re-verified; only the mapping into the error type is.

### Methods per obligation

- Obligation `INV-display`, `INV-class`, `INV-source`, `INV-conversion`.
  Method: parameterized integration test with `rstest` cases plus explicit
  assertion messages. Rationale: the scenario set is finite and
  diagnostic-critical. Domain: every variant reachable through public
  behaviour, plus direct construction for the two variants with no production
  constructor. Artefact: `tests/error_contract.rs`. Evidence: the test passes
  on the unmodified base revision, then still passes after each milestone. A
  wrong message, class, or source presence fails the table. Non-vacuity: the
  table holds at least one case per variant and includes at least one located
  and one unlocated case; a deliberate message change would fail it.
- Obligation `INV-purity`, `INV-export-boundary`, `INV-io-boundary`.
  Method: textual gate plus gate-contract tests and a repository grep.
  Rationale: the rule is architectural and otherwise invisible to the compiler.
  Domain: production `.rs` files under `src/roadmap`, plus tree-level greps for
  boundary ownership. Artefact: `scripts/check-domain-purity.sh` and
  `tests/domain_purity.rs`. Evidence: rejected cases naming each forbidden
  identifier fail; accepted cases using `RoadmapError` pass; `make lint` runs
  the gate. Non-vacuity: each rejected pattern has a case, and an accepted
  near-miss (`RoadmapError`) proves the boundary guard.

### Formal verification decision

No new non-trivial invariant over unbounded inputs is introduced; the change is
a type-boundary refactor whose obligations are finite and diagnostic. A proof
or model check would add no coverage beyond the parameterized contract table.
This is recorded in D1-D7.

### Suggested BDD features

Not adopted. The repository's behavioural tests live in `tests/` as integration
tests, and the contract table is the direct acceptance artefact.

## Plan of work

### `EP-M1` Pin the contract

Create `tests/error_contract.rs`. Obtain errors through public behaviour and
convert each with `let boundary: MapspliceError = error.into();`. Assert the
full `Display` string, `class()`, and `source().is_none()`. Cover invalid
anchors; located and unlocated invalid roadmaps; missing fragments; level and
append-level mismatches; missing anchors; located dangling dependencies through
`run_request`; the renderer failure fixture; direct `Markdown` and
`UnexpectedFragment`; a missing roadmap (`Io`); a missing committed export,
drift, and a directly constructed `ExportError::Serialization`. Extend the
`run_from_args` metrics tests for parse, operation, export validation, I/O, and
Clap-option failures, keeping help and version assertions. Run the test on the
current code and confirm it passes without `src/` edits.

### `EP-M2` Add the domain error

Create `src/roadmap/error.rs` with the eleven variants, identical fields and
strings, conditional location-prefix formatting, `const fn class()`, and
`RoadmapResult`. Move `SourceLocation` and its `Display` into
`src/roadmap/source_location.rs`. Re-export `RoadmapError`, `RoadmapResult`, and
`SourceLocation` from `src/roadmap/mod.rs` and the crate root. Replace the
flat variants in `src/error.rs` with a transparent
`Roadmap(#[from] RoadmapError)` and delegate `class()`. Migrate domain imports,
signatures, and constructions. Make `roadmap::export::serialize` return
`Result<String, serde_json::Error>` and map it to `ExportError::Serialization`
in `src/export_command/mod.rs` with the same message text.

### `EP-M3` Convert at the boundaries

In `src/lib.rs`, use `?` for parse, apply, and render errors in `run_request`
and add `.into()` at explicit `Err(...)` sites. Adapt
`src/export_command/mod.rs` without changing `export_schema`, `verify_export`,
outcome classification, or drift matching. Convert anchor parse errors in
`src/cli.rs` and `src/cli_config.rs` with `?` or `.into()`. Keep the `Clap`
special case and `class()` reporting in `src/main.rs`; build the trace-class
test error from `RoadmapError::InvalidRoadmap { .. }.into()`. Update tests to
match `RoadmapError` for direct domain calls and
`MapspliceError::Roadmap(RoadmapError::...)` at command boundaries. Update
`tests/ui/public_api.rs`.

### `EP-M4` Enforce and document

Add the ownership pattern to `scripts/check-domain-purity.sh` and matching
accepted/rejected cases to `tests/domain_purity.rs`. Update the error-handling
section of `docs/developers-guide.md` and `docs/migrations/0.2.0.md`, including
the corrected statement that an unreadable committed export becomes
`InvalidCommitted` rather than `Io`. Run `make fmt` before `make check-fmt`,
then the full gate sequence including `make nixie`, and CodeRabbit.

## Concrete steps

Working directory: repository worktree root.

```plaintext
Red:   cargo test --test error_contract -> the table fails for a wrong expectation
Green: cargo test --test error_contract -> all cases pass on the base revision
M1:    make check-fmt; make typecheck
M2-M3: make check-fmt; make typecheck; make lint; make test
M4:    make fmt; make check-fmt; make typecheck; make lint; make test; make markdownlint; make spelling; make nixie
```

Long outputs are captured with `tee` under
`/tmp/<action>-mapsplice-<branch>.out` and executed with `set -o pipefail`.
CodeRabbit runs after each major milestone once the deterministic gates pass.

## Validation and acceptance

- `tests/error_contract.rs` passes on the base revision and after the refactor,
  proving `Display`, `class()`, and `source()` are unchanged.
- `make check-domain-purity` passes and rejects a temporary
  `MapspliceError` reference under `src/roadmap`.
- `grep -rn "ExportError" src/roadmap` is empty;
  `grep -rn "MapspliceError::Io" src` finds only `src/fs.rs` and tests.
- `make check-fmt`, `make typecheck`, `make lint`, `make test`,
  `make markdownlint`, `make spelling`, and `make nixie` pass.
- The PR is draft, titled with `(#211)`, states `Closes #211`, and links the
  Lody session under `## References`.

## Idempotence and recovery

Each milestone is a separate commit. Re-running a gate is safe. Reverting a
milestone is a normal `git revert`. No generated files or persisted formats are
involved. The compile admission pool may queue builds; that is normal.

## Artefacts and notes

- Base revision: `aebf1d7`.
- Worktree: the Lody worktree for this session, addressed by the repository
  root rather than a machine-specific absolute path.
- Lody session: `60165783-8eda-454c-b573-5149e43522fd`.
- Expected contract examples: an invalid anchor displays
  `invalid roadmap anchor ...` with class `invalid_anchor`; a located roadmap
  failure prefixes its message with `line N, column M:` and uses class
  `invalid_roadmap`; export drift uses class `export_drift`; and a filesystem
  failure uses class `io`.
- `EP-M1` baseline evidence: `cargo test --test error_contract` passed one test
  on `aebf1d7` before any `src/` edit, proving the contract table describes the
  pre-refactor behaviour.
- `EP-M2` evidence: `cargo check --lib` finished successfully after migrating
  the domain, the boundary enum, the export adapter, and the crate exports.
- `EP-M2`/`EP-M3` focused evidence after the split: `error_contract` 1 passed;
  `roadmap_ops` 41 passed, including five new failure-metric cases;
  `roadmap_parse` 41 passed; `roadmap_sub_tasks` 12 passed;
  `roadmap_successive_commands` 2 passed; `domain_purity` 13 passed; the
  library unit suite passed 311 tests.
- Purity probe: a first-level `use crate::{error::..., ...}` is rejected in
  both member positions; the legitimate `use crate::{roadmap::{error::...}}`
  grouping is accepted; the current tree passes the gate.
- Gate evidence (2026-12-09): `make check-fmt`, `make typecheck` (12m37s),
  `make lint` (33m, including Whitaker, yamllint, and actionlint),
  `make markdownlint`, `make spelling`, `make nixie`, and `make test` pass. The
  first `make test` attempt was stopped by the background harness at its
  two-hour cap during `compile_time` with no observed failure; the first full
  nextest run then failed only `the_fixture_is_a_copy_of_the_real_ledger`
  because `docs/verification.md` had changed, and re-copying the fixture made
  the warm rerun pass 923 tests and 13 doctests with no failures or skips. The
  local `merman-cli` was upgraded from 0.7.0 to the CI-pinned 0.8.0 because
  only 0.8.0 supports the Makefile's `batch` form.
- Rebase evidence (2026-12-09): main advanced to `bc8f2b1` (#158) before merge,
  changing the anchor kernel, document validation, parse classification, block
  events, and numbered prefixes. The rebase preserved the error split by
  migrating those new modules and adapting `tests/roadmap_parse_structure.rs`.
  All seven gates pass at `ffefa87`: `typecheck` 12m55s, `lint` 29m36s,
  `make test` 1017/1017 plus 13 doctests, and the fast formatting, Markdown,
  spelling, and Mermaid gates.
- Pre-merge review evidence (2026-12-09): the draft-PR pre-merge checks warned
  that the design document and decision record did not cover the split, and
  that the purity rule rested on hand-picked examples. `tests/domain_purity/`
  `properties.rs` now states the rule as two `proptest` properties over
  generated identifiers and group positions, the focused suite passes 31 tests,
  [ADR 0031](../adrs/adr-0031-own-roadmap-domain-errors-in-the-domain.md)
  records the decision, and `docs/mapsplice-design.md` section 3 describes the
  ownership boundary.

## Interfaces and dependencies

At the end of `EP-M2`:

```rust
pub enum RoadmapError { /* twelve variants, unchanged strings */ }
pub type RoadmapResult<T> = std::result::Result<T, RoadmapError>;
pub struct SourceLocation { pub line: usize, pub column: usize }
```

At the end of `EP-M3`:

```rust
pub enum MapspliceError {
    Roadmap(RoadmapError),
    Export(ExportError),
    Clap(clap::Error),
    Configuration { message: String },
    Io { action: &'static str, path: Utf8PathBuf, source: std::io::Error },
}
pub fn parse_roadmap(markdown: &str) -> RoadmapResult<RoadmapDocument>;
pub fn parse_fragment(markdown: &str) -> RoadmapResult<RoadmapFragment>;
pub fn parse_anchor(value: &str) -> RoadmapResult<RoadmapAnchor>;
pub fn apply_command(/* ... */) -> RoadmapResult<u64>;
pub fn render_roadmap(roadmap: &RoadmapDocument) -> RoadmapResult<String>;
```

No dependency changes. Reused helpers: the existing `SourceLocation` display
and the existing `ExportError` class delegation.

## Revision note

- 2026-12-08: Initial plan recorded from the task packet and reconnaissance.
- 2026-12-08: Recorded the `EP-M1` baseline, the `EP-M2`/`EP-M3` implementation
  evidence, decisions D6 and D7, and the test-module extraction forced by the
  file-size limit. Remaining work is the full deterministic gate run, the
  CodeRabbit review, and delivery.
- 2026-12-09: Recorded the green gate evidence, the Clippy repairs
  (`ok_or_else`, `map_or`, assertion-free `Result` tests, and the contract
  record constructor), the Merman 0.8.0 alignment, and the verification-ledger
  fixture refresh. `make test` now passes 923 tests and 13 doctests.
- 2026-12-09: Addressed three minor CodeRabbit findings: corrected the
  `FromStr` migration wording, corrected the `INV-source` invariant for the
  `Io` case, and strengthened the purity gate to reject bare or renamed
  first-level `error` imports. The focused `domain_purity` suite passes 13
  tests.
- 2026-12-09: Addressed the second CodeRabbit round: preserved the same
  `source()` presence in the success description, extended the purity gate
  across nested grouped members before a first-level `error` import, and
  parameterized the boundary-error verdicts as `rstest` cases.
- 2026-12-09: Corrected the D7 note and the related discovery to distinguish
  first-level `error` members, which the gate matches, from the deeper
  `roadmap::{error::...}` grouping, which it does not.
- 2026-12-09: Rebased onto `origin/main` `bc8f2b1` (#158 proof parsing). The
  rebase preserved the error split while adopting the new anchor kernel,
  document validation, parse classification, block events, and numbered
  prefixes, and adapted the new structural tests. All seven gates pass at
  `ffefa87` with 1017 tests and 13 doctests.
- 2026-12-09: Closed the fifth CodeRabbit finding: the purity gate now rejects
  `use crate as ...` aliases, with a rejected `rstest` case and the developer
  guide updated to match.
- 2026-12-09: Addressed the fourth CodeRabbit round: added `make fmt` and
  `make nixie` to the plan's gate sequence and acceptance list, and returned
  the four contract builders to `TestResult` with `?` propagation so shared
  fixtures do not panic. Remaining work is delivery.
- 2026-12-09: Closed the two draft-PR pre-merge warnings: added property tests
  for the purity rule's whole-identifier and group-position semantics, recorded
  the decision in ADR 0031, and described the ownership boundary in the design
  document and the developers' guide. Remaining work is the delivery gates and
  the merge.
- 2026-12-09: Addressed the ExecPlan completeness assessment on `dee4503`: the
  purity gate now rejects a grouped crate-root alias wherever `self` sits (with
  a generalized group-position property), the contract table covers
  `UnsupportedAnchorLevel` and `UnsafeCompletionEdit` through `run_request`,
  the CLI process test pins the invalid-anchor diagnostic, and the tolerance
  section records the rebased counting base.
- 2026-12-14: Closed the follow-up review findings. Two `shadow_unrelated`
  Clippy denials in `tests/cli_process_contract.rs` were renamed; this is the
  CI failure the hosted lint gate reported at `0dfd11c`. The two completion
  contract rows were run against base `bc8f2b1` and the candidate head with an
  identical probe, and both produced the same triple:
  `unsupported_anchor_level` displays "cannot complete phase anchor `1`: only
  tasks and addendum sub-tasks have checkboxes" with class
  `unsupported_anchor_level` and no source, and `unsafe_completion_edit`
  displays "cannot complete item `1.1.1` safely: the suffix cannot be placed
  without rewriting the title" with class `unsafe_completion_edit` and no
  source. The scope figures were corrected to 84 non-ExecPlan files and 1,096
  net Rust lines against `bc8f2b1`.
- 2026-12-16: Hardened the domain-purity gate through five hosted-review
  rounds, all at head `942fdd1`. The masker (`scripts/purity_mask.pm`) was
  split from two classifiers: the `use`-tree classifier
  (`scripts/purity_uses.pm`) and the qualified-path classifier
  (`scripts/purity_paths.pm`). Module depth is now derived from the source's
  path relative to `src/roadmap`, never the checkout location, and a `mod.rs`
  is one step shallower. The gate treats an initial `self` before a `super`
  chain, a `$crate` root, a raw `r#` member, a nested `super::{super::…}`
  group, a qualified `super::error::Result` outside a `use`, and a slurp whose
  handle reports an I/O error as the import forms they stand for, while still
  accepting a genuinely empty file and the equivalent domain-local paths. The
  module paths reach Perl through `@ARGV`, so a checkout directory containing
  `}` no longer aborts the masker. ADR 0030 was renumbered to 0031 with a
  title-derived slug and an amendment recorded on the checkbox-detail ADR. The
  developer guide documents the Perl prerequisite, the users' guide shows the
  command-level `MapspliceError::Roadmap(RoadmapError::…)` wrapper, and a
  property test pins the masker's central invariant. `scripts/purity_mask.t`
  holds 93 assertions and `tests/domain_purity` runs every shape through the
  real gate. CI (`build-test`, `verify`, Gecko) is green at `942fdd1`.
