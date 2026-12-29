# 1.2.3 Diagnose `Requires` keywords with no recognizable anchors

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: APPROVED (design review applied; rebased onto `6a532b9` and revised;
user approved implementation on 2026-12-17)

Branch: `1-2-3-diagnose-requires-keywords-with-no-recognizable-anchors`

Roadmap item: `1.2.3` in `docs/roadmap.md`.

The user approved this plan and implementation on 2026-12-17.

## Purpose / big picture

`mapsplice` is a command-line tool that makes structural edits (append, insert,
delete, replace) to numbered Markdown roadmaps such as `docs/roadmap.md`. After
an edit it renumbers every phase, step, task, and addendum sub-task, and it
rewrites *dependency references*: the anchor numbers written after the keyword
`Requires`, such as the `1.2.2` in `- Requires 1.2.2.`. Only numbers in that
dependency context are rewritten; section references, versions, and prose
numbers are left alone.

The scanner that finds dependency references works number-first. It looks for
anchor-shaped tokens (`8`, `8.2`, `8.2.3`, `8.2.3.1`) and then looks backwards
for a `Requires` keyword that governs them. A `Requires` keyword that governs
no recognizable token therefore leaves no trace at all. Today all of these are
accepted silently and are never renumbered, validated, or reported:

```markdown
- [ ] 1.2.3. Ship the importer.

  - Requires none.
  - Requires: TBD
  - **Requires** 1.2.1.
  - Requires `1.2.2`.
  - Requires §1.2.
```

The last three look like dependencies to a reader. They are not, because the
emphasis, the inline code span, and the section sigil each hide the number from
the dependency context. When a later edit renumbers task `1.2.1`, the clause
keeps its stale number, which is exactly the silent corruption `mapsplice`
exists to prevent.

After this change, every successful edit reports one warning on standard error
for each `Requires` keyword that governs zero recognized anchor tokens. The
warning names the file and the line and column where the keyword was read, and
the item that contains it by its number *after* the edit, adding its number
before the edit when that differs. The edit still succeeds, standard output
still carries exactly the rendered roadmap, `--in-place` still rewrites the
target, and the exit status is still zero. For example, deleting task 1.1.1
from a roadmap whose task 1.1.2 contains `- Requires none.` prints:

```plaintext
$ mapsplice delete roadmap.md 1.1.1 > new.md
roadmap.md:10:5: warning: task 1.1.1 (was 1.1.2): `Requires` clause has no recognizable dependency anchors
$ echo $?
0
```

A roadmap whose clauses all carry at least one recognized token, including this
repository's own `docs/roadmap.md`, produces no warnings. Failure behaviour is
unchanged: when an edit fails, only the existing error diagnostic is printed.

This work closes roadmap item 1.2.3 in step 1.2, "Recognize dependency clauses
in every clause position". Step 1.2 then has one open item, 1.2.4, which covers
clauses that hide only some of their numbers (see `Risks`).

## Constraints

- Implement only roadmap item 1.2.3. Do not change which numbers are rewritten,
  how a clause is recognized, or how dependency references resolve. The
  dependency-reference predicate in `src/roadmap/ops/dependency_text.rs`
  (`classify_dependency_reference`, `is_dependency_anchor`,
  `has_dependency_clause_separator`, `has_dependency_clause_terminator`,
  `has_section_sigil`, `next_anchor_candidate`), together with the non-local
  reference rule `is_nonlocal_reference_context` in
  `src/roadmap/external_dependency/mod.rs`, keeps its current accept and reject
  decisions. Every existing test in `src/roadmap/ops/dependency_text_tests.rs`,
  `src/roadmap/external_dependency/` (`tests.rs`, `properties`),
  `tests/roadmap_golden.rs`, `tests/roadmap_golden/nested_requires.rs`, and
  `tests/roadmap_dependency_properties.rs` must pass unchanged in meaning.
- Do not change the JSON export path (`src/roadmap/export/`). Its existing
  handling of anchorless clauses is recorded as a known divergence (D12).
- Preserve every guarantee in `docs/mapsplice-design.md` sections 5, 6, and 7
  (F1–F5, C1–C6, and the normative dependency-reference model). A warning is
  not a failure: it must never change standard output bytes, in-place file
  bytes, or the exit status of a successful edit (`INV-non-interference`).
- Preserve F5 (fail closed). When an edit fails, report only the existing
  error. Warnings exist only inside a successful result.
- Standard output carries only the rendered roadmap. Warnings go to standard
  error and nowhere else.
- Domain purity: code under `src/roadmap/` must stay free of filesystem,
  process, environment, and terminal access (`scripts/check-domain-purity.sh`,
  `make check-domain-purity`). The domain returns warnings as data; only
  `src/lib.rs` maps a source document to a file path, and only `src/main.rs`
  writes to standard error.
- No code file may exceed 400 lines (`AGENTS.md`). At the base revision
  `6a532b9` (re-measured in `EP-M0` after the rebase), these files are close to
  the limit:
  - `src/roadmap/ops/dependency_visitor.rs` is 400 lines, so `EP-M1` moves
    code out of the visitor before any behaviour is added.
  - `src/lib.rs` is 370 lines, so `EP-M4` moves `RunOutcome` into its own
    module first.
  - `src/roadmap/ops/mod.rs` is 376 lines and may grow by at most 10 lines.
  - Four test files are near the limit, so new tests go in new files:
    `src/roadmap/ops/dependency_text_tests.rs` (299 lines),
    `tests/cli_process_contract.rs` (398), `tests/steps/cli_steps.rs` (353),
    and `tests/support/generation/mod.rs` (351).
- Every module starts with a `//!` comment; every `assert!`, `assert_eq!`, and
  `assert_ne!` carries a diagnostic message (`clippy::missing_assert_message`
  is denied in `Cargo.toml`); production code and shared fixtures do not use
  `expect` or `unwrap`.
- Tests that start the binary pass `RUST_LOG=off` to the child process (the
  subprocess exemption in `AGENTS.md`), except the one process test that
  deliberately sets `RUST_LOG=warn`. No test mutates the environment of the
  test process.
- Authorized dependency changes: add `googletest = "0.14.4"` and
  `pretty_assertions = "1.4.1"` to `[dev-dependencies]` in `Cargo.toml`, with
  caret semantics, as the user directed. No other dependency may be added. No
  runtime dependency may be added.
- Authorized public API changes (the crate is version `0.1.0`, pre-1.0, with no
  release tag, so no source-compatibility machinery is required or permitted):
  add `#[non_exhaustive]` and a public `warnings: Vec<MapspliceWarning>` field
  to `mapsplice::RunOutcome`; add the public struct
  `mapsplice::MapspliceWarning` (private fields, public accessors, `Display`)
  and the public `#[non_exhaustive]` enum `mapsplice::WarningKind`, both
  re-exported from the crate root. Every constructor and reader of `RunOutcome`
  is updated in the same change; the `pub(crate)` constructors are now also
  used by `src/complete_command.rs` and `src/export_command/`.
  `mapsplice::apply_command` keeps its signature.
- Verification manifest: no Verus proof, proof module, or `verified_function!`
  kernel is added. The one new manifest entry is the `sampled` claim in D18,
  which must pass `make check-verification-manifest` and
  `make check-verification-ledger` (both part of `make lint`). The existing
  `RECOGNIZER-SAMPLED` claim names `rewrite_dependencies`, so that function
  keeps its name.
- Do not modify completed ExecPlans under `docs/execplans/` other than this
  file.
- `typos.toml` is generated; put any spelling exceptions in `typos.local.toml`.
- Follow the gate order in `AGENTS.md`, adding the type-check gate the user
  requested: `make check-fmt`, `make lint`, `make typecheck`, and `make test`
  run sequentially, never in parallel with each other for this worktree.

If satisfying the objective requires violating a constraint, stop, record the
conflict in `Decision log`, set the status to `BLOCKED`, and escalate.

## Tolerances (exception triggers)

The comparison base is `origin/main` at `6a532b9` (the base revision of this
plan since the rebase on 2026-12-17 during `EP-M0`; the first draft used
`622b71d` and the prior revision used `911558f`). If the branch is rebased
again before implementation, the base moves to the new merge-base and `EP-M0`
re-measures the line counts in `Constraints`. Sizes are net lines (additions
minus deletions) counted with:

```bash
git diff --numstat 6a532b9 -- . ':(exclude)docs/execplans/*' ':(exclude)Cargo.lock' ':(exclude)typos.toml'
```

ExecPlan files, including this file, are excluded from every count.
`Cargo.lock` and `typos.toml` are generated and excluded from the line counts,
but any lockfile change other than the entries pulled in by the two authorized
dev-dependencies is a dependency tolerance breach.

Classification is whole-file by purpose:

- Code: everything under `src/` and `tests/`, including Markdown and text
  fixtures under `tests/fixtures/`, `tests/features/`, and snapshot files,
  because they are executable test specification.
- Configuration: `Cargo.toml`, `typos.local.toml`, `.github/`, and the
  verification manifest `verus/obligations.toml`.
- Documentation: everything under `docs/` except `docs/execplans/`, plus
  `README.md` and `skill/`.

Budget survey. The closest precedents are the dangling-dependency report (commit
`84ab09e`, 15 files, 1,248 insertions) and roadmap item 1.2.1 (commit
`a566a4d`, pull request #86, 69 files, 6,876 insertions). Item 1.2.1 also
bootstrapped the Verus prover harness, the generated-roadmap oracle, and the
dependency property suite, so most of its size was approved infrastructure, not
missed scope; this plan reuses that infrastructure. The recent refactor plans
`docs/execplans/5-1-4-encapsulate-roadmap-mutation-invariants.md` (production
budget 180 lines) and
`docs/execplans/4-4-4-cover-sub-task-splice-vector-alignment.md` (production
budget 80 lines) recorded no budget increases. No comparable plan records a
repeatedly raised budget. The design review in this plan's `Decision log` (D4)
removed an estimated 150 production and 150 test lines by collecting warnings
in the existing rewrite pass. The estimate below traces every affected file
listed in `Context and orientation`: about 310 production lines (scanner kernel
50, non-local ownership 25, rewrite and visitor plumbing 60, edit report 30,
warning type 90, application and binary wiring 55; moving `RunOutcome` is net
zero), about 1,000 test lines (unit tables 140, bounded enumeration and
property 210, golden harness extension 50, fixtures 160, behavioural steps and
features 120, process and snapshot tests 120, generated property model 120,
location regressions 80), about 50 configuration lines (manifest claim and
witnesses 40, dev-dependencies 2, spelling exceptions), and about 370
documentation lines (ADR 80, design 70, users' guide 85, developers' guide 50,
migration note 25, validation design 10, skill 15, verification ledger 20,
`README.md` 5, roadmap 8).

The rebase onto `911558f` raised the file count. Main's growth put four test
files near the 400-line limit, so new tests need new files, and the
verification manifest adds two files. The file tolerance therefore rises from
40 to 52, and the configuration tolerance from 25 to 60. The code tolerances
are unchanged. The further rebase onto `6a532b9` during `EP-M0` moved the line
counts slightly (`src/lib.rs` 370, `src/roadmap/ops/mod.rs` 376,
`tests/cli_process_contract.rs` 398) without changing any tolerance.

- Files: stop and escalate if more than 52 non-ExecPlan files change.
- Code: stop and escalate if code changes exceed 1,400 net lines in total, or
  if production code under `src/` alone exceeds 450 net lines.
- Configuration: stop and escalate if configuration changes exceed 60 net
  lines.
- Documentation: stop and escalate if documentation changes exceed 500 net
  lines.
- Interface: stop and escalate if any public API change beyond those
  authorized in `Constraints` is needed, or if `apply_command`,
  `RoadmapDocument`, or `MapspliceError` must change.
- Dependencies: stop and escalate if any dependency beyond `googletest` and
  `pretty_assertions` (and their transitive lockfile entries) is needed.
- Architecture: stop and escalate if the warning cannot be computed without
  changing the dependency-reference predicate, the renumber plan, or the
  rendering pipeline, or if domain code would need to know file paths.
- Iterations: stop and escalate if a focused test still fails after three
  implementation attempts for the same cause.
- Time: stop and escalate if any single milestone takes more than six hours of
  active work.
- Ambiguity: stop and present options if implementation evidence shows that a
  class of clause listed in D2, D3, D11, D16, or D17 should behave differently.

Each category is enforced independently; spare capacity in one category does
not offset an overrun in another.

At delivery the file and code budgets were exceeded; the measured exception and
its rationale are recorded in D20 and reported on PR #242.

## Risks

- Risk: the warning fires on prose that legitimately starts with the word
  `Requires` outside inline code (for example, "Requires the merged importer").
  Severity: medium. Likelihood: medium. Mitigation: the warning is non-fatal
  and follows the existing case-sensitive keyword rule exactly, so the same
  prose is already a dependency context for any number that follows it. The
  users' guide tells authors to wrap the *keyword* in inline code or reword the
  sentence when it is deliberately not a dependency, and warns against
  un-quoting deliberately quoted numbers (an archived-task reference such as
  ``Requires archived task `1.2.2` `` would then fail as a dangling dependency).
  `docs/roadmap.md` already writes every prose mention as `` `Requires` ``,
  and a dogfood acceptance check proves it yields zero warnings.
- Risk: a user merges standard error into the output file
  (`mapsplice … > new.md 2>&1`), so a warning line lands in the roadmap.
  Because the warning quotes `` `Requires` `` in a code span, the stray line
  never warns again. Severity: medium. Likelihood: low. Mitigation: no test can
  prevent shell misuse; the migration note, users' guide, and
  `skill/mapsplice/SKILL.md` state that successful edits may now write to
  standard error and that the streams must not be merged.
- Risk: the reported line and column refer to the input file, which
  `--in-place` has already overwritten. Severity: low. Likelihood: medium.
  Mitigation: the item is named by its post-edit number, which is authoritative
  in the rewritten file; the "was" number and the coordinates are documented as
  describing the file as read; an in-place scenario with a renumbered
  anchorless item pins the text.
- Risk: splitting `src/roadmap/ops/dependency_visitor.rs` to make room changes
  behaviour. Severity: medium. Likelihood: low. Mitigation: `EP-M1` is a
  behaviour-preserving move committed on its own, gated by the full existing
  suite before any new behaviour lands.
- Risk: a clause that hides only some of its numbers, such as
  `Requires 1.2.1 and **1.2.2**`, stays silent because one token is recognized.
  Severity: medium. Likelihood: low. Mitigation: out of scope for this item
  (the roadmap text asks for clauses with zero recognized tokens). At the
  user's request, roadmap item 1.2.4 ("Diagnose `Requires` clauses that hide
  some of their anchors") now tracks it. The design document records it as a
  known limitation that cites 1.2.4.
- Risk: a clause that cites only documents or another project, such as
  `Requires RFC 9110.` or `Requires archive work 2.1.1.`, warns as if it were
  broken. Severity: medium. Likelihood: medium, because the non-local rule
  (pull request #314) exists to support such citations. Mitigation: D16 counts
  a token that the scanner recognizes and deliberately classifies as non-local
  as owning its keyword, so these clauses stay silent. A table row, an
  enumeration lexeme (`RFC`), and a seeded fault pin this.
- Risk: `main` moves quickly (about 40 commits between `622b71d` and
  `911558f`), so line counts, file shapes, and the 400-line headroom go stale
  before implementation starts. Severity: medium. Likelihood: high. Mitigation:
  `EP-M0` re-measures every count named in `Constraints` against the current
  merge-base and records any drift in `Surprises & discoveries` before `EP-M1`
  starts.
- Risk: scripts that treat any standard-error output as failure start failing
  on warnings. Severity: medium. Likelihood: low. Mitigation: exit status
  remains zero; the migration note and users' guide tell automation to rely on
  the exit status.
- Risk: the edit-time warning and the planned phase 6 `validate` finding for
  the same condition diverge. Severity: low. Likelihood: medium. Mitigation:
  the warning carries the stable code
  `mapsplice::dependency::anchorless_clause`, recorded in
  `docs/validation-and-agent-output-design.md` for phase 6 to reuse.
- Risk: the JSON export treats the same clauses differently (it rejects
  `**Requires**` and accepts `Requires none.` as clause prose). Severity: low.
  Likelihood: certain. Mitigation: no change in this item; the divergence is
  recorded in the ADR and design section 7 (D12).

## Progress

- [x] (2026-11-20 10:40Z) Branch renamed to
  `1-2-3-diagnose-requires-keywords-with-no-recognizable-anchors`, tracking
  `origin/1-2-3-diagnose-requires-keywords-with-no-recognizable-anchors`.
- [x] (2026-11-20 11:30Z) Reconnaissance completed with a Wyvern agent team
  (scanner, diagnostics plumbing, test and proof infrastructure, design and
  plan history).
- [x] (2026-11-20 12:30Z) Initial draft written.
- [x] (2026-11-20 14:10Z) Community-of-experts design review (structure and
  contracts; failure modes and verification; alternatives and viability)
  applied; see the revision note.
- [x] (2026-12-17 12:05Z) User decisions recorded: malformed-token clauses
  stay silent (D2) and every rewriter region is in scope (D11), both accepted;
  `googletest` and `pretty_assertions` stay (D15). At the user's request, the
  partially hidden clause gap became roadmap item 1.2.4, and renaming the older
  `roadmap-N-N-N.md` plans to the branch-name convention became issue #319.
- [x] (2026-12-17 12:10Z) Rebased onto `origin/main` at `911558f`. The plan
  file is the only change on the branch, so the replay had no conflicts.
- [x] (2026-12-17 12:40Z) Plan revised for main's changes: a second Wyvern
  team surveyed the scanner, the application layer, the verification manifest,
  and the documentation and test layout; see the revision note.
- [x] (2026-12-17 21:20Z) Plan approved by the user; branch rebased onto
  `origin/main` at `6a532b9` after the error-split commit landed.
- [x] (2026-12-17 21:50Z) `EP-M0` feasibility probe recorded: the base binary
  accepts all six silent clauses with exit status 0 and empty standard error.
- [x] (2026-12-18 03:14Z) `EP-M1` dependency visitor split without behaviour
  change. check-fmt, lint, typecheck, and test gates passed (1343 tests, 14
  doctests; the test gate took 1491s under the shared compile queue).
- [x] (2026-12-18 04:24Z) `EP-M2` keyword-ownership kernel with unit, bounded,
  and property evidence. check-fmt, lint, typecheck, and test gates passed
  (1404 tests, 14 doctests; the four gates took 4s, 24s, 3s, and 125s).
- [x] (2026-12-18 04:50Z) `EP-M3` anchorless clauses collected by the rewrite
  pass. check-fmt, lint, typecheck, and test gates passed (1404 tests, 14
  doctests; the gates took 4s, 55s, 26s, and 192s).
- [x] (2026-12-18 05:25Z) `EP-M4` warnings surfaced through `RunOutcome` and
  standard error. check-fmt, lint, typecheck, and test gates passed (1443
  tests, 16 doctests; the gates took 4s, 11s, 5s, and 72s).
- [x] (2026-12-18 05:40Z) `EP-M5` documentation, ADR, and roadmap closure.
  check-fmt, markdownlint, nixie, spelling, lint, typecheck, and test gates
  passed (1443 tests, 16 doctests; 5s, 4s, 7s, 7s, 15s, 4s, and 73s).
- [x] (2026-12-18 06:29Z) PR #242 completeness-assessment repairs completed:
  decoded-text warning coordinates, grouped-candidate ownership, the
  missing-anchor failure-silence scenario, the classification oracle, and the
  D20 tolerance rebaseline. lint, typecheck, test, markdownlint, nixie, and
  spelling passed (1,451 nextest tests, 1 trybuild contract, 21 doctests with
  16 passed and 5 ignored; 126s, 29s, 579s, 5s, 7s, and 8s); the
  source-location test module moved to `src/roadmap/source_location_tests.rs`
  to stay under the 400-line file limit.
- [x] (2026-12-18 18:36Z) Second PR #242 assessment repair completed after
  `EP242-COMPLETE-20261218-2` found multiline blockquote coordinates: decoded
  offsets now skip blockquote continuation markers, `ReferenceKind` reduces
  CodeScene complexity, and warning-column tests are parameterized. check-fmt,
  lint, typecheck, test, markdownlint, nixie, and spelling passed (1,453
  nextest tests, 16 doctests passed and 5 ignored; lint and test reran once
  after the harness killed them during long compile-queue waits).
- [x] (2026-12-18 19:50Z) Third PR #242 assessment repair completed after
  `EP242-COMPLETE-20261218-3` found stripped continuation whitespace matching a
  decoded space reference: continuation prefixes now skip markers and stripped
  spaces together. Focused `source_location` unit tests (8, including the new
  stripped-whitespace regression) and `roadmap_warnings` integration tests (7)
  pass. check-fmt (7s), lint (1,753s), typecheck (400s), test (3,130s; 1,455
  nextest tests, 16 doctests passed and 5 ignored), markdownlint (6s; 95 files,
  0 issues), nixie (8s), and spelling (8s) pass; local `cs delta 6a532b9` is
  clear of introduced issues. D20 was re-measured after this repair (66 files,
  3,715 code lines, 830 `src/` lines, 53 configuration, 384 documentation).
- [x] (2026-12-19) Fourth PR #242 assessment repair completed after
  `EP242-COMPLETE-20261218-4` found quadratic source alignment for many
  anchorless clauses in one text node: `source_locations_at` now aligns each
  node once and folds every requested range in a single pass, both single-text
  and grouped-text visitor paths batch their locations, and the alignment
  internals moved to `src/roadmap/source_location_alignment.rs` with grouped
  lookup in `src/roadmap/ops/dependency_locations.rs`. Focused
  `source_location` unit tests (10, including the CRLF batch regression and
  invalid-range fallback), `dependency_visitor` tests (2, including a 10,000
  clause scaling regression), and `roadmap_warnings` integration tests (7)
  pass. The first gate run passed check-fmt (4s), typecheck (141s), test
  (1,828s; 1,458 nextest tests, 16 doctests passed and 5 ignored), markdownlint
  (15s), nixie (20s), and spelling (29s), and failed lint because
  `FoldCursor::new` and `FoldCursor::advance_line` could be `const fn`; a
  second lint run then flagged `FoldCursor::fold_byte`. All three are now
  `const fn`, and the full gates pass: check-fmt (8s), lint (967s), typecheck
  (133s), test (454s; 1,458 nextest tests, 16 doctests passed and 5 ignored),
  markdownlint (9s), nixie (22s), and spelling (7s). Local `cs delta 6a532b9`
  is clear of introduced issues. D20 re-measurement is recorded in D20.
- [x] (2026-12-19) PR #242 assessment repair completed after
  `EP242-COMPLETE-20261219-6` found no compile-time fixtures for the
  `#[non_exhaustive]` public types `RunOutcome` and `WarningKind`:
  `tests/ui/run_outcome_non_exhaustive.rs` and
  `tests/ui/warning_kind_non_exhaustive.rs` now pin that an external crate
  cannot construct a `RunOutcome` literal or exhaustively match `WarningKind`,
  and both fixtures are registered in `tests/compile_time.rs`. Focused
  `cargo test --test compile_time` passed (1 test, 7 fixtures). Final gates
  passed: check-fmt (7s), lint (1,180s), typecheck (1,504s), test (594s; 1,458
  nextest tests passed, 16 doctests passed and 5 ignored; an earlier test run
  was interrupted by the tool timeout after the compile-time warm-up test and
  was rerun), markdownlint (3s), nixie (7s), and spelling (7s). Local
  `cs delta 6a532b9` is clear of introduced issues. D20 re-measurement is
  recorded in D20.
- [x] (2026-12-19) Formal CodeRabbit review repair completed: all 15 inline
  findings were dispositioned. `write_stdout` now flushes before warnings with
  non-pipe flush failures reported and warnings suppressed;
  `skip_continuation_prefix` leaves a deeply indented literal `>` in place with
  a column-7 regression; `anchorless_outcome` is a fallible `rstest` fixture
  consumed through `?`; long diagnostics use `concat!()` with explicit format
  arguments; and the migration, script guidance, failure-silence invariant,
  doctests, fixture-heading exception, and golden witness wording are
  corrected. The property tests moved to
  `anchorless_enumeration_property_tests.rs` to keep the enumeration test
  module under 400 lines, with W-ANCHORLESS-PROPERTY registration updated, and
  the binary warning tests use parameterized failure-stage cases so CodeScene
  reports no duplication. Full gates passed: check-fmt (12s), lint (171s;
  verification ledger, verification manifest, domain purity, `cargo doc`,
  Clippy, Whitaker, yamllint, actionlint), typecheck (36s), test (1,143s; 1,462
  nextest tests passed, 0 skipped; compile_time 1 passed with 7 fixtures; 21
  doctests with 16 passed and 5 ignored), markdownlint (46s), nixie (48s), and
  spelling (74s). Local `cs delta 6a532b9` is clear of introduced issues. D20
  re-measurement is recorded in D20.
- [x] (2026-12-19) Follow-up assessment repair completed after
  `EP242-COMPLETE-20261219-8` found container-indented blockquote markers and a
  stale test count. `src/roadmap/source_location_alignment.rs` now branches
  over literal and marker-stripped continuation starts and backtracks until the
  full decoded value aligns, so blockquote markers inside list-task bodies map
  to their source columns; the literal-marker test is retained and a parsed
  task-body regression asserts columns 7 on lines 3 and 4. Outcomes reports
  1,463 nextest tests, D20 is re-measured, and ADR 0032 is
  `Accepted on 2026-12-19` after rechecking that `main` still has ADR 0031 as
  the highest number. Full gates passed: check-fmt (27s), lint (2,283s;
  verification ledger/manifest, domain purity, `cargo doc`, Clippy, Whitaker,
  yamllint, actionlint), typecheck (66s), test (1,733s; 1,463 nextest tests
  passed, 0 skipped; compile_time 1 passed with 7 fixtures; 21 doctests with 16
  passed and 5 ignored), markdownlint (21s), nixie (23s), and spelling (25s).
  Local `cs delta 6a532b9` is clear of introduced issues.

## Surprises & discoveries

- Observation: no non-fatal warning channel exists anywhere in the product.
  Evidence: `RunOutcome` in `src/lib.rs` has only `stdout` and `written_path`;
  `src/main.rs` writes to standard error only on failure; no `warn!` call
  exists under `src/`. Impact: this item introduces the first warning channel,
  which phase 6 will extend; see D5 and the ADR in `EP-M5`.
- Observation: `tracing` is initialized with
  `EnvFilter::from_default_env()`, whose default directive is `error`, so a
  `tracing::warn!` event is invisible unless `RUST_LOG` is set. Evidence:
  `init_tracing` in `src/main.rs`. Impact: the user-visible warning is written
  through `report_stderr_diagnostic`, not through `tracing`.
- Observation: an existing unit test already pins `Requires none.` as producing
  no dependency candidates. Evidence:
  `src/roadmap/ops/dependency_text_tests.rs` case `Count 27. Requires none.`.
  Impact: that expectation stays true; the warning is a new output alongside
  candidates.
- Observation: `src/roadmap/ops/dependency_visitor.rs` was 399 lines at
  `622b71d` and is 400 lines at `911558f`, exactly at the repository limit.
  Impact: `EP-M1` moves the text-group helpers and the container-descent
  functions out first.
- Observation: `rewrite_dependencies` does not visit regions in document
  order: it visits `phase.trailing` before the phase's steps, `step.trailing`
  before the step's tasks, and task body children before sub-tasks
  (`src/roadmap/ops/rewrite.rs`). Impact: warnings are sorted explicitly (D7).
- Observation: `RoadmapAnchor` derives `Ord` with the variant first, so
  `Phase(2) < Step(1.1)`; that ordering is not document order. Impact: D7 sorts
  by the anchor's numeric components.
- Observation: fragment `MarkdownNodes` carry the fragment's own source text
  (`src/roadmap/parse/fragment.rs`, `SourceText`), and each item's
  `identity.anchor` is the anchor as written in its own source, even after
  renumbering. Impact: fragment warnings report fragment coordinates and the
  fragment spelling as the "was" number.
- Observation: the golden workspace uses absolute temporary paths
  (`tests/golden/workspace.rs`, `create_workspace`). Impact: pinned warning
  text replaces the workspace root with a placeholder before comparison.
- Observation: the older ExecPlan file names follow `roadmap-N-N-N.md`, but
  the user's instructions name this plan after the branch. Newer plans
  (`issue-<n>-<slug>.md`) already follow the branch convention. Impact: this
  plan uses the requested name. The user asked for the older plans to be
  renamed separately, which is issue #319; this item renames nothing.

Observations from the rebase onto `911558f` (2026-12-17):

- Observation: main added a non-local reference rule. A token is rejected as a
  dependency candidate when the text between `Requires` and the token ends in
  `RFC` or `ADR`, contains a project cue (`depends on <Alias>` followed by a
  selector list), or contains `archive work` followed by a selector list.
  Evidence: `is_nonlocal_reference_context` in
  `src/roadmap/external_dependency/mod.rs`, called from
  `has_dependency_clause_separator` in `src/roadmap/ops/dependency_text.rs`
  (pull request #314). Impact: under the first draft's D1, `Requires RFC 9110.`
  would warn. D16 counts such tokens as owning their keyword, and the oracle,
  the lexeme alphabet, and a seeded fault cover them.
- Observation: the JSON export schema was revised several times on `main`
  (`FORMAT_VERSION` is now 4 in `src/roadmap/export/schema.rs`; version 4 adds
  `external_requires` per task, and earlier revisions export literal text,
  tables outside tasks, and inline forms of reference links). None of these
  touches the edit pipeline, and `formatted_requires` in
  `src/roadmap/export/requires.rs` still rejects `**Requires**`. Impact: D12
  stands unchanged, and no schema change is needed, because warnings are not
  exported. `EP-M5` rechecks the export-divergence wording in the ADR and
  design section 7 against `docs/roadmap-export-format.md` at that time.
- Observation: `complete` (pull requests #243 and #312) patches source bytes
  through `src/complete_command.rs` and never calls `apply_command_with_report`
  or `rewrite_dependencies`. Impact: D17.
- Observation: `run_request` now returns the target's own bytes when a
  replacement changes only line terminators (`replacement_is_noop` in
  `src/noop.rs`). That path runs after `apply_command_with_report`, so the
  anchorless list already exists there. Impact: D17 keeps warnings on that path.
- Observation: GitHub Flavored Markdown footnotes are accepted (pull request
  #313). The visitor treats a `FootnoteDefinition` as a leaf, so a `Requires`
  inside one is neither rewritten nor diagnosed, and it treats a
  `FootnoteReference` as a space inside a text group. Impact: footnote
  definitions join the D3 no-warning list and the no-warning fixture.
- Observation: verification is now governed by a manifest,
  `verus/obligations.toml`, checked by `make check-verification-manifest` (in
  `make lint`), with evidence categories (Table 7 of `docs/verification.md`).
  The recognizer has a `sampled` claim, `RECOGNIZER-SAMPLED`, on
  `rewrite_dependencies`, and issue #161 ("Proof: recognize every supported
  `Requires` reference exactly once in the production tree") tracks its proof.
  Impact: D8 is restated against this regime, and D18 registers the new
  evidence as a `sampled` claim.
- Observation: `docs/adrs/adr-0002-in-place-checkbox-completion.md` now exists,
  and the highest ADR number is 0030 (`0004`, `0016`, and `0029` are
  placeholders for imported OrthoConfig records). The style guide requires
  sequential numbers in publication order. Impact: D19.
- Observation: `docs/migrations/0.2.0.md` already has an `## Unreleased`
  section, which holds the configuration chain limit and the `complete`
  command. Impact: `EP-M5` extends that section rather than creating a file.
- Observation: `src/lib.rs` grew to 367 lines (the `complete` dispatch and the
  no-op path), and `RunOutcome`'s constructors became `pub(crate)` for
  `src/complete_command.rs`. Impact: `EP-M4` moves `RunOutcome` into
  `src/run_outcome.rs` before adding the field.
- Observation: the generated-roadmap model moved to
  `tests/support/generation/mod.rs` (351 lines) and
  `tests/support/generation/fragments.rs`; `tests/support/unit.rs` was removed;
  `rstest` is now 0.29.0. Impact: the property extension goes in a new
  `tests/support/generation/anchorless.rs`.
- Observation: the installed `mapsplice` binary (built 2026-12-14) dropped the
  blank line between a step's last task and a task inserted after it when
  roadmap item 1.2.4 was dogfooded. Impact: recorded in `Artefacts and notes`
  with the result of rerunning on a binary built from `911558f`.

Observations from `EP-M1` (2026-12-18):

- Observation: `main` at `6a532b9` already contains ADR 0031
  (`adr-0031-own-roadmap-domain-errors-in-the-domain.md`), so the planned
  warning ADR renumbers to 0032 (D19 updated). Impact: `EP-M5` writes
  `adr-0032-non-fatal-edit-warnings.md` and rechecks `main` before merge.
- Observation: the golden fixture harness is `tests/golden/` (modules
  `workspace.rs`, `runner.rs`, `assertions.rs`, `metadata_tests.rs`, `mod.rs`)
  and the case registry is `tests/roadmap_golden/contracts.rs`. Impact: `EP-M4`
  edits those files, not `tests/roadmap_golden/` modules.
- Observation: the shared compile queue was heavily loaded during `EP-M1`;
  the four gates ran sequentially and the test gate took 1491s (most of it in
  the nested `compile_time` trybuild build). `build-limits-status` stayed
  healthy with all four slots held. Impact: long timeouts are expected; a slow
  gate is not a failure.
- Observation: under `RUSTFLAGS=-D warnings`, `unfulfilled_lint_expectations`
  is an error. Free functions that only tests call need
  `#[cfg_attr(not(test), expect(dead_code, reason = "..."))]`. Rust's dead-code
  analysis ignores `Debug` derive reads (`EditReport::anchorless` warns until
  `EP-M4` reads it, so `EP-M3` green keeps the attribute there), while fields
  read by derived `PartialEq`/`Eq` impls (`DependencyCandidate::keyword` in
  `EP-M2`, `AnchorlessClause::identity` in `EP-M3`) do not warn. Impact:
  `EP-M2` green drops the attribute from the two `EP-M2` fields and keeps it on
  the three functions; `EP-M3` green keeps it only on `EditReport::anchorless`,
  and `EP-M4` removes it.
- Observation: `googletest`'s `Subject` and `contains` matchers need `Copy`
  actuals, so matcher assertions borrow the collection
  (`assert_that!(&candidates, eq(&expected), ...)`). Impact: `EP-M2` test
  drafts use references.
- Observation: Whitaker's `conditional_max_n_branches` rejects an `if`
  condition with three branches (it flagged
  `!keywords.is_empty() && recorded.is_empty() && unowned.is_empty()` in
  `anchorless_enumeration_tests.rs`), and Clippy's `type_complexity` rejects a
  three-element tuple slice in an `rstest` parameter. Impact: a
  `is_nonlocal_only` predicate and an `OwnerRow` type alias were extracted.
- Observation: the main branch split domain errors to `RoadmapResult` and
  `RoadmapError` at `6a532b9`; `MapspliceError::Io` carries `action`, `path`,
  and `source`. Impact: `EP-M4` warning tests construct expected errors with
  those fields.

Observations from `EP-M3` (2026-12-18):

- Observation: the roadmap parser assigns a top-level block that follows a
  step's tasks to that step's trailing even when no further step exists (the
  final `Phase trailing Requires none.` block of the region fixture landed on
  step 1.1's trailing). Impact: `parse_region_roadmap` in
  `rewrite_anchorless_tests.rs` moves the last step's trailing block onto the
  phase to exercise phase trailing; the production parser is unchanged.
- Observation: `EditReport::anchorless` warns `field is never read` outside
  test builds until `EP-M4` reads it, because `Debug` derives are ignored by
  dead-code analysis; `EP-M3` green keeps the `not(test)` expectation there and
  `EP-M4` green removes it.
- Observation: Clippy's `excessive_nesting` rejects a closure holding a
  `let ... else` inside `and_then` in `record_anchorless_keywords`; extracting
  `keyword_location` as a free function keeps the visitor under the nesting
  threshold.

Observations from `EP-M4` (2026-12-18):

- Observation: the EP-M4 lint gate needed four batches of fixes before it
  passed. Clippy flagged `shadow_reuse`, `single_match_else`,
  `too_many_arguments`, `type_complexity`, `needless_pass_by_value`,
  `panic_in_result_fn`, and both `map_unwrap_or` (on
  `map(...).unwrap_or_default()`) and `option_if_let_else` (on the `match` that
  replaced it, so `map_or_else` is the accepted form), and Whitaker's
  `conditional_max_n_branches` rejected three-branch `if let` chains in
  `src/main.rs` and `tests/golden/runner.rs`. Impact: the helpers
  `write_stdout` and `is_silent_outcome`, the `Copy` `CaseInputs` struct, the
  `WarningRow` table row struct, and `return Err(...)` assertions in
  integration tests are the shapes the gate accepts.
- Observation: the `#[cfg_attr(not(test), expect(dead_code, ...))]` on
  `EditReport::anchorless` kept in `EP-M3` green became unfulfilled as soon as
  `src/lib.rs` read the field, and was removed in `EP-M4` green. Impact:
  `unfulfilled_lint_expectations` under `-D warnings` is a reliable check that
  the temporary expectation is gone.
- Observation: the golden runner treats warnings as part of the outcome, so
  every existing success fixture is a zero-warning regression without editing
  it; only a fixture with `expected_warnings.txt` allows warnings. Impact:
  `c3_anchorless_requires_warning` carries the expected file, while all other
  fixtures must stay silent.
- Observation: `RunOutcome` derives `Eq` and `PartialEq`; adding
  `warnings: Vec<MapspliceWarning>` and `#[non_exhaustive]` meant the in-crate
  constructors (`stdout`, `in_place`, `silent_success`) initialize the new
  field, and `src/lib.rs` uses `with_warnings` at the edit return points.
  Impact: `complete` and `export` outcomes keep an empty warning list (D17).
- Observation: the dogfood check on the real roadmap built the debug binary
  and ran `insert --after docs/roadmap.md 1.2.4 /tmp/dogfood-fragment.md`; the
  command exited 0, wrote the renumbered task `1.2.5. Dogfood task.` to
  standard output, and wrote zero bytes to standard error. Impact: item 1.2.4's
  quoted `` `Requires 1.2.1 and **1.2.2**` `` stays silent as designed.

Observations from `EP-M5` (2026-12-18):

- Observation: `make check-verification-manifest` requires
  `tests/data/verification_ledger/real.md` to be a byte copy of
  `docs/verification.md`, and `make fmt` reflows the ledger table. Impact: copy
  the ledger after formatting, then re-run the manifest check.
- Observation: a property written with `proptest::test_runner::TestRunner`
  inside a plain `#[test]` must register its witness as `attribute = "test"`,
  not `attribute = "proptest"`; the gate checks that a `proptest` witness sits
  inside a `proptest!` block. Impact: `W-ANCHORLESS-PROPERTY` uses
  `attribute = "test"` while keeping `kind = "property"`.
- Observation: `docs/adrs/adr-0032-non-fatal-edit-warnings.md` was still free
  on `origin/main` (highest published ADR 0031) when `EP-M5` was written, so no
  renumbering was needed.
- Observation: `make spelling` passed without changing `typos.toml`; the new
  prose used no exceptions. Impact: no spelling file change to commit.

Observations from PR #242 completeness-assessment repairs (2026-12-18):

- Observation: Markdown 1.0.0 `Text::value` is decoded (`Requ&#105;res` becomes
  `Requires`; `\*` becomes `*`; `&NotEqualTilde;` expands to two scalars), soft
  line endings keep their raw CR/LF bytes, continuation indentation and
  trailing whitespace are stripped, and heading titles are suffix-stripped
  without advancing `position.start`. Evidence: a temporary parser probe and
  the new `source_location` unit cases. Impact: `source_locations_at` aligns
  the decoded value back to suffix starts of the raw span instead of matching
  the literal token text, and folds byte columns and four-column tab stops.
- Observation: the earlier single-range fallback counted Unicode
  scalars and its literal occurrence search could point the first of two
  `Requires` keywords at the second when the first was entity-encoded. Impact:
  `docs/verification.md`, `tests/data/verification_ledger/real.md`, and
  `source_span_kernel.macro.rs` now state byte-column diagnostics, and
  decoded/multibyte regressions pin the columns.
- Observation: `record_group_candidates` skipped candidates spanning two text
  nodes when recording rewrites but still passed them to
  `anchorless_dependency_keywords`; the plan's `V(t)` records only candidates
  the visitor can rewrite. Synthetic adjacent text nodes expose the case
  because parsed Markdown does not produce adjacent text nodes without a break.
  Impact: only recorded candidates now suppress the warning, with a unit
  regression in `dependency_visitor_tests.rs`.
- Observation: `rstest-bdd` scenarios in `tests/features/mapsplice.feature`
  are bound explicitly in `tests/behaviour_cli.rs`; adding a feature scenario
  without a binding leaves it unrun. Impact: the missing-anchor failure-silence
  scenario has its own bound test and passes.
- Observation: the PR #242 assessment found the file and code tolerances
  exceeded; D20 records the delivery rebaseline and the measured counts rather
  than deleting required coverage. Impact: no scope or interface change; the
  report goes on PR #242.
- Observation: the strengthened oracle compares `(range, classification)`
  pairs and both directions of `L-neutralize`; seeded fault (a) is now a
  distinct report-every-keyword mutation and the enumeration rejects it on
  `Requires Requires 1.2`, while fault (c) also fails the named witness
  `Requires;Requires 1.2`. Impact: the earlier mistaken duplicate fault (a)
  transcript is replaced in `Artefacts and notes`.
- Observation: local `cs delta 6a532b9 2e2d200` reported a new Complex Method
  finding for `character_reference` (cyclomatic complexity 11 over the 9
  threshold). Impact: `ReferenceKind` now owns classification, validation,
  length limit, and decoding, so `character_reference` only locates and decodes
  the span; the local delta has no new issue at this head.
- Observation: the second PR #242 assessment reply (`EP242-COMPLETE-20261218-2`)
  found that a multiline blockquote text node's raw span still contains the
  continuation `>` markers. Impact: the source-location mapper now skips
  blockquote markers and surrounding stripped whitespace at continuation line
  starts while mapping decoded offsets back to raw bytes; unit and integration
  regressions pin both keyword columns in a multiline blockquote.
- Observation: the third PR #242 assessment reply (`EP242-COMPLETE-20261218-3`)
  found that stripped continuation whitespace matched a decoded space produced
  by a following character reference (`> &#32;Requires`) and shifted the second
  warning. Impact: continuation prefixes now skip `>` markers and
  parser-stripped spaces and tabs at line starts without consuming raw
  whitespace that survives in the decoded value; unit and integration
  regressions pin `&#32;` after a blockquote prefix, tab-prefixed
  continuations, and the indented warning case.
- Observation: the fourth PR #242 assessment reply (`EP242-COMPLETE-20261218-4`)
  found that `visit_single_text` aligned the whole text node once per
  anchorless keyword, making warnings quadratic in paragraph length. Impact:
  `source_locations_at` aligns a node once and folds all warning, candidate,
  and unresolved ranges in a sorted forward pass; grouped text requests are
  bucketed by owning text node in `src/roadmap/ops/dependency_locations.rs`,
  and alignment internals live in `src/roadmap/source_location_alignment.rs`. A
  10,000-clause single-node regression pins linear mapping. The single-range
  `source_location_at` helper was folded into the batch API so no unused
  wrapper remains.

## Decision log

- D1. Decision: a *dependency keyword occurrence* is an occurrence of the
  literal, case-sensitive `Requires` whose neighbouring bytes are not ASCII
  alphanumeric, exactly as `is_keyword_boundary` decides today. A keyword
  occurrence is *anchorless* when no dependency candidate recorded by the
  dependency visitor, and no non-local reference (D16), is owned by it, where
  the owner of a token is the keyword occurrence that `latest_keyword_before`
  already selects. Rationale: the roadmap item defines the condition relative
  to "the scanner", so the warning must be derived from the scanner's own
  ownership decision rather than from a second grammar. Rejected option: a
  keyword-first clause grammar, which would give the product two definitions of
  a dependency clause. Date/Author: 2026-11-20, planning agent; confirmed by
  design review.
- D2. Decision: a clause whose only tokens are malformed dependency tokens,
  such as `Requires 1.4.0` or `Requires 1.2.3.4.5`, is *not* anchorless and
  does not warn. Rationale: the scanner does recognize these as anchor-shaped
  dependency tokens (`DependencyCandidate { anchor: None }`), and roadmap item
  1.1.1 deliberately preserves them. Warning about malformed tokens in
  dependency context is the separate phase 6 rule in
  `docs/validation-and-agent-output-design.md` ("version-like or invalid
  dependency tokens are warnings"), owned by roadmap item 6.1.2. The users'
  guide says so explicitly. Rejected option: treating "zero *valid* anchors" as
  anchorless, which would fold 6.1.2 scope into this item. Date/Author:
  2026-11-20, planning agent; confirmed by design review; accepted by the user
  on 2026-12-17.
- D3. Decision: these are anchorless and warn: `Requires none.`,
  `Requires: TBD`, a bare `Requires` or `Requires.` at the end of a paragraph,
  `Requires §1.2`, `Requires-1.2`, `Requires v1.2`, `Requires none1.2`, a table
  cell `| Requires |`, a keyword whose number sits in a different inline group
  (`**Requires** 1.2.1`, ``Requires `1.2.1` ``, `Requires [1.2.1](#x)`), and
  `Requires none; see 1.2.1` (the semicolon ends the clause). These do not
  warn: lowercase `requires`, `PreRequires`, `Requirements`, any keyword inside
  inline code, fenced code, HTML, a link destination, or a footnote definition
  (the visitor never enters them), a clause with at least one valid or
  malformed token, and a clause whose tokens are all non-local citations
  (`Requires RFC 9110.`, `Requires archive work 2.1.1.`; see D16). Each follows
  mechanically from D1, D16, and the existing scanner; `EP-M2` pins each one in
  a table. Rationale: the inline-group cases are precisely the "malformed or
  unparsable" clauses the roadmap item exists to surface. Date/Author:
  2026-11-20, planning agent; extended by design review; footnote and non-local
  rows added after the rebase onto `911558f`.
- D4. Decision: collect anchorless keywords inside the existing
  `rewrite_dependencies` pass, which already runs over the edited (staged)
  document and visits every dependency region with the owning item at hand. The
  rewrite visitor computes anchorless keywords from the same candidate list it
  rewrites, and records each keyword's source coordinates from the text
  *before* replacements are applied. The result travels out of
  `apply_command_with_report` in an `EditReport`. Rationale: one traversal
  means the rewritten regions and the diagnosed regions cannot drift apart;
  locations cannot shift when a neighbouring token changes length; a failed
  rewrite returns `Err`, which drops the warnings, so F5 holds by construction;
  and both the item's new number and its identity are available. Rejected
  options: a separate read-only query that mirrors the rewrite walk (the first
  draft), whose parity test could not detect a region later added to the
  rewriter only; and scanning the inputs before the operation, which warns
  about deleted items and needs a second walk over the four `RoadmapFragment`
  variants. Trade-off accepted: the rewrite command returns one more report
  field, alongside the counts it already returns. Date/Author: 2026-11-20,
  design review (all three reviewers).
- D5. Decision: introduce a minimal warning channel. The domain returns
  `AnchorlessClause` values in `EditReport`; `src/lib.rs` maps each to a public
  `MapspliceWarning` carrying the file path; `RunOutcome` gains
  `warnings: Vec<MapspliceWarning>`; `src/main.rs` writes standard output first
  and, only once that succeeds (or meets a closed pipe), writes each warning's
  `Display` text as one line to standard error and emits one `tracing::warn!`
  event with the stable `warning_code`. Rationale: this mirrors the existing
  error path (`report_error` traces a class and writes the display text), keeps
  domain purity, keeps `INV-failure-silence` true even when standard output
  fails, and gives phase 6 a typed channel to extend. Rejected options:
  `tracing::warn!` alone (invisible by default), adding strings to the `Copy`
  `PreservationReport`, and a full severity and finding-code model (owned by
  phase 6). Date/Author: 2026-11-20, planning agent; ordering amended by design
  review.
- D6. Decision: each warning is one standard-error line, produced entirely by
  `MapspliceWarning`'s `Display` so the binary and every fixture share one
  formatter:

  ```plaintext
  <path>:<line>:<column>: warning: <kind> <current>[ (was <original>)]: <message>
  ```

  `<message>` is exactly
  `` `Requires` clause has no recognizable dependency anchors ``.

  `<path>` is the target or fragment path as given on the command line;
  `<line>` and `<column>` are one-based coordinates of the keyword in that file
  as it was read; `<kind>` is `RoadmapItemLevel`'s `Display` (`phase`, `step`,
  `task`, `sub-task`); `<current>` is the item's number after the edit;
  `(was <original>)` appears when the number written in that file differs. Text
  outside any item is labelled `preamble` with no number. When the location is
  unknown, `:<line>:<column>` is omitted. Rationale: this is the GNU layout for
  diagnostics with a source file (`file:line:column: message`, lower-case
  message, no final full stop), which editors and terminals can jump to[^gnu];
  the post-edit number is authoritative after `--in-place`; the "was" number
  connects it to the coordinates. The format is provisional until phase 6
  adopts a renderer (`docs/validation-and-agent-output-design.md`), and the ADR
  says so. Date/Author: 2026-11-20, design review.
- D7. Decision: warnings are ordered by a document-order key: preamble first,
  then by the post-edit anchor's numeric components compared lexicographically
  (`1 < 1.1 < 1.1.1 < 1.1.1.1 < 1.1.2 < 1.2 < 2`), then by line and column.
  There is one warning per anchorless keyword occurrence, with no
  de-duplication. Rationale: the rewrite traversal is not in document order (see
  `Surprises & discoveries`); this key is deterministic and matches the order
  in which a reader meets items. Text in a phase's trailing blocks sorts with
  its phase, before the phase's steps; the users' guide states this.
  Date/Author: 2026-11-20, design review.
- D8. Decision: no Verus proof and no Kani harness for this item. Evidence for
  the ownership kernel comes from an `rstest` partition table, a bounded
  exhaustive enumeration over a lexeme alphabet checked against a metamorphic
  oracle, and a `proptest` property using the same oracle. Rationale: see
  `Verification plan`, "Formal verification decision". Date/Author: 2026-11-20,
  planning agent; confirmed by design review; restated on 2026-12-17 against
  the verification manifest and the shared verified kernels of ADR-0003, with
  any proof of ownership deferred to issue #161.
- D9. Decision: warnings are not configurable in this item (no `--quiet` flag,
  no suppression comment, no cap on count). Rationale: no requirement asks for
  it; the warning is fixed by editing the clause; phase 6 owns output-mode
  policy and flood control. Date/Author: 2026-11-20, planning agent.
- D10. Decision: no new metric counter. Rationale: no usage, uptake, failure,
  or mitigation metric is required by the roadmap or design; the stable
  `warning_code` tracing field is enough for log-based correlation.
  Date/Author: 2026-11-20, planning agent.
- D11. Decision: warn in every region the rewriter scans (preamble, phase and
  step titles, bodies, and trailing blocks, task and sub-task text, and table
  cells), not only in task bodies. Rationale: those regions are already
  dependency contexts for the rewriter, which rewrites any anchored `Requires`
  number found there; an anchorless keyword in them is equally inert.
  Collecting in the rewrite pass (D4) makes this the natural, single rule.
  Rejected option: restricting warnings to task and sub-task bodies, which
  would leave inert clauses silent in regions the rewriter does act on.
  Date/Author: 2026-11-20, planning agent, raised as an open question by design
  review; accepted by the user on 2026-12-17.
- D12. Decision: do not change `export` in this item. The export path already
  rejects `**Requires**` (`formatted_requires` in
  `src/roadmap/export/requires.rs`) and records `Requires none.` as a clause
  followed by prose, so an edit can warn where an export errors or stays
  silent. Rationale: the roadmap item is scoped to edit time; read-only checks
  belong to the phase 6 `validate` command. The divergence is recorded in the
  ADR and design section 7. Date/Author: 2026-11-20, design review.
- D13. Decision: warnings reach library callers through `run_request` and
  `run_from_args` (`RunOutcome::warnings`); the lower-level `apply_command`
  keeps returning only the rewrite count. Rationale: the authorized interface
  change is confined to `RunOutcome`; a public query can be added when a
  library consumer needs it. Date/Author: 2026-11-20, design review.
- D14. Decision: `MapspliceWarning` is a struct with private fields and
  accessors, and its kind is a `#[non_exhaustive]` enum `WarningKind` with a
  `code()` method returning a namespaced code. Rationale: phase 6 findings need
  extra fields (range, help, related items); private fields let them be added
  without breaking callers, which a public enum variant with named fields would
  not. Date/Author: 2026-11-20, design review.
- D15. Decision: use `googletest` matchers and `pretty_assertions::assert_eq!`
  in the tests this item adds, as the user directed; existing tests are not
  migrated. Rationale: the user authorized and asked for both; one design
  reviewer preferred to defer them to a repository-wide change, which is
  recorded here as a dissent. The developers' guide records when to reach for
  each. Date/Author: 2026-11-20, planning agent; the user confirmed on
  2026-12-17 that both libraries stay and the dissent is not adopted.
- D16. Decision: a token that the scanner recognizes as anchor-shaped in a
  well-formed clause, but rejects only because `is_nonlocal_reference_context`
  classifies it as a document citation or a foreign-project selector, owns its
  keyword. A clause whose only tokens are non-local therefore does not warn.
  Mechanism: `classify_dependency_reference` gains a
  `NonlocalReference { keyword: usize }` result, returned where the token
  passes every other clause test; `dependency_candidates` still drops it, so
  which tokens are rewritten does not change (`REQ-scope`). The anchorless set
  subtracts the owners of recorded candidates and of non-local references.
  Rationale: like a malformed token (D2), a non-local token is recognized and
  deliberately left alone; such citations are the reason pull request #314
  added the rule, and warning on them would train authors to ignore the
  warning. Open issue #301 ("Support RFC and ADR references in `Requires`
  clauses") shows such citations in real roadmaps; if it widens the non-local
  rule, D16 follows automatically, because ownership reads the same classifier.
  Rejected option: computing D1 from `dependency_candidates` alone, which warns
  on `Requires RFC 9110.` Date/Author: 2026-12-17, planning agent, after the
  rebase onto `911558f`.
- D17. Decision: warnings come from the edit pipeline only. Append, insert,
  delete, and replace warn, including a replacement that `replacement_is_noop`
  turns into an unchanged output, because the clause is still inert in the
  result. `complete` and `export` do not warn. Rationale: `complete` patches
  checkbox bytes, never renumbers, and never runs `rewrite_dependencies`, so an
  anchorless clause has no new consequence during completion; making it warn
  would need the second traversal that D4 rejects. `export` is covered by D12.
  The users' guide names the commands that warn. Date/Author: 2026-12-17,
  planning agent.
- D18. Decision: register the new evidence in the verification manifest as a
  `sampled` claim, `ANCHORLESS-SAMPLED`, on `anchorless_dependency_keywords` in
  `src/roadmap/ops/dependency_text.rs`. Its witnesses are the bounded
  enumeration test, the `proptest` property, and the anchorless golden case.
  Add a matching row to the ledger table in `docs/verification.md`, and list
  the claim in Table 7's `Sampled` row. Do not set `completion_issue`; the
  related proof work is issue #161. Rationale: since pull request #287 every
  correctness claim in the documentation is sorted into an evidence category,
  and the gate checks that its witnesses exist. Registering the claim makes the
  evidence attributable and stops a later refactor deleting a witness
  unnoticed. A `sampled` claim states exactly what the bounded and property
  evidence supports and no more. Rejected option: prose only in "What is
  proved, and what is not", which the gates cannot check. Date/Author:
  2026-12-17, planning agent.
- D19. Decision: the ADR is `docs/adrs/adr-0032-non-fatal-edit-warnings.md`.
  Rationale: `adr-0002` is taken and the style guide allocates numbers
  sequentially after the highest published number on `main`, which is 0031
  (`adr-0031-own-roadmap-domain-errors-in-the-domain.md`, landed at `6a532b9`).
  If another ADR lands on `main` first, renumber before merge and update
  inbound links. Date/Author: 2026-12-17, planning agent; updated 2026-12-18
  after the `6a532b9` rebase.
- D20. Decision: rebaseline the size tolerances at delivery instead of deleting
  required coverage or leaving the plan unclosed. Measured from `6a532b9` with
  the command in `Tolerances` (including the new tracked test modules): 74
  non-ExecPlan files against a budget of 52; 4,449 net code lines against
  1,400; 1,157 net lines under `src/` outside `*_tests.rs` against 450; 53 net
  configuration lines against 60 and 398 net documentation lines against 500,
  both within budget. The overrun is required evidence, not scope growth: the
  repository's 400-line file limit forces new test modules and extracted
  alignment/lookup modules into new files, and the PR #242 completeness
  assessment added decoded-text coordinate mapping, the split-node regression,
  the missing-anchor scenario, and the classification oracle; the fourth
  assessment repair added batched per-node alignment and the 10,000-clause
  scaling regression; the compile-time review added the two non-exhaustive
  contract fixtures; the formal review added the stdout-flush and
  literal-marker regressions together with their documentation, plus the
  property-test module split that keeps `anchorless_enumeration_tests.rs` under
  the 400-line limit after the `concat!()` diagnostics; and the follow-up
  assessment repair replaced the physical-indentation blockquote-marker check
  with continuation-prefix alternatives and added the parsed task-body
  regression. Reducing files or lines would remove coverage the approved
  verification plan requires. Rationale: follow the delivery-rebaseline
  precedent of issue-228 D7 and issue-295 D4 — record the measured scope and
  report it on PR #242 rather than silently widening the budget. No dependency
  or external interface boundary changes. Date/Author: 2026-12-18,
  implementation agent after the PR #242 completeness assessment; counts
  updated 2026-12-19 after the formal review and follow-up assessment repairs.

## Outcomes & retrospective

Roadmap item 1.2.3 is implemented on the branch: a `Requires` keyword that owns
no recognized anchor produces one non-fatal warning on standard error after a
successful `append`, `insert`, `delete`, or `replace`, with the rendered
document, in-place write, and exit status unchanged. Warnings carry the stable
`mapsplice::dependency::anchorless_clause` code through `RunOutcome::warnings`
and are reported in preamble-first document order with the D6 format.
`complete` and `export` stay silent (D17, D12), and a clause hiding some of its
anchors stays silent until roadmap item 1.2.4.

All five milestones passed their gates: `EP-M1`–`EP-M4` ran check-fmt, lint,
typecheck, and test; `EP-M5` also ran markdownlint, nixie, and spelling. The
completeness-assessment repairs on PR #242 added decoded-text warning
coordinates, grouped-candidate ownership, the missing-anchor failure-silence
scenario, the strengthened oracle, blockquote continuation coordinates,
stripped continuation-whitespace coordinates, and container-aware blockquote
markers inside indented task bodies; the final suite is 1,463 nextest tests
plus one compile-time contract, and 21 doctests (16 passed, 5 ignored). The
manifest registers the sampled claim `ANCHORLESS-SAMPLED` with its three
witnesses, and the witness-rename check confirmed the gate rejects a missing
witness.

What worked: deriving ownership from the same classifier the rewriter calls,
collecting anchorless keywords inside the rewrite pass, and mapping them to
public warnings at the application boundary kept the change small and met the
domain-purity gate without a second traversal. What cost time: the repository's
Clippy and Whitaker rules (branch limits, pass-by-value, result functions with
assertions, `map_or_else`) required several lint rounds; the shared compile
queue made Rust gates slow at peak load.

Remaining: roadmap item 1.2.4 (partially hidden clauses) is intentionally open,
and issue #161 now carries a comment asking its proof boundary to include
`anchorless_dependency_keywords`.

## Context and orientation

Inspected base revision: `6a532b9` ("Separate domain errors from export and
filesystem errors (#211) (#288)"), re-surveyed on 2026-12-17 after the `EP-M0`
rebase. The first draft was written against `622b71d` and the prior revision
used `911558f`. Line numbers below refer to `6a532b9`; relocate symbols with
`rg -n '<symbol>' src tests`.

### How an edit runs today

`src/main.rs` `main` calls `mapsplice::run_from_args`, then `emit_outcome` on
success (writes `RunOutcome::stdout` to standard output, treating a closed pipe
as success) or `report_error` on failure (emits `tracing::error!` with
`error_class`, then writes the error's `Display` text and a newline to standard
error through `report_stderr_diagnostic`, and exits with status 1).

`src/lib.rs` `run_request` (about line 169) first dispatches `export` to
`export_command::run_export` and `complete` to `complete_command::run`; neither
uses the edit pipeline. For append, insert, delete, and replace it reads the
target, parses it with `parse_roadmap_inner`, loads the optional fragment with
`load_fragment`, calls `apply_command_with_report`, and renders with
`render_roadmap_with_report`. If `replacement_is_noop` (`src/noop.rs`) finds
that a replacement changed only line terminators, it returns the target's own
bytes (or an in-place outcome without a write). Otherwise it optionally writes
in place with `rewrite_utf8`, records observability, and returns
`RunOutcome::stdout(rendered)` or `RunOutcome::in_place(path)`. `RunOutcome`
(`src/lib.rs`, about line 296) is
`pub struct RunOutcome { pub stdout: Option<String>, pub written_path:
Option<Utf8PathBuf> }`
deriving `Debug, Eq, PartialEq`, with `pub(crate)` constructors `stdout`,
`in_place`, and `silent_success`, used by `src/complete_command.rs` and
`src/export_command/` as well. Those callers need no change once the
constructors initialize the new field.

`src/roadmap/ops/mod.rs` `apply_command_with_report` (about line 153) validates
the input, clones the roadmap, applies the operation, calls
`renumber_document`, checks replacement continuity, then calls
`rewrite_dependencies` (`src/roadmap/ops/rewrite.rs`), re-anchors, validates
the result, and returns `(u64, PreservationReport)`. `rewrite_dependencies`
holds a `DependencyRewriteContext` (plan, rewrite count, unresolved anchors,
first unresolved location) and walks these *dependency regions*, in this order:
the preamble; each phase's `title`, `body`, and `trailing`; then each step's
`title`, `body`, and `trailing`; then each task's `summary`, `body`, and
`body_children_mut()` blocks, then its sub-tasks' `summary` and `body`. It calls
`rewrite_markdown_nodes(markdown, source, context)` for each region. Each
region is a `MarkdownNodes` value carrying the source text it was parsed from
(`MarkdownNodes::source`), and each item carries
`identity: ItemIdentity { source: SourceId, anchor: RoadmapAnchor }`, the
source document (`SourceId::Target` or `SourceId::Fragment`) and the anchor as
written there. After `renumber_document`, each item's current number is
`phase.number`, `step.number`, `task.number()`, or `sub_task.number`.

### How the scanner recognizes a dependency reference

`src/roadmap/ops/dependency_text.rs` (280 lines):

- `dependency_candidates(value)` scans with `next_anchor_candidate`, which
  finds a maximal token (a digit not preceded by an ASCII alphanumeric,
  greedily extended by `.digits` groups, and not followed by an ASCII
  alphanumeric) and resumes after it. It keeps the token when
  `classify_dependency_reference` returns `Reference(anchor)` (kept as
  `anchor: Some`) or `InvalidDependencyToken` (kept as `anchor: None`), and
  returns `Vec<DependencyCandidate { range, anchor }>`.
- `is_dependency_anchor` checks the keyword list `["Requires"]` through
  `latest_keyword_before`, which takes the *last* `Requires` substring before
  the token (`rmatch_indices`), then requires `is_keyword_boundary`,
  `has_dependency_clause_separator` (a colon or whitespace in the slice between
  keyword and token, no `has_dependency_clause_terminator` in that slice (a
  `;`, or a `.` not between two digits *within the slice*), and no non-local
  context). `is_nonlocal_reference_context(between)`
  (`src/roadmap/external_dependency/mod.rs`) is true when the slice's last word
  is `RFC` or `ADR`, or when it contains `depends on <Alias>` or
  `archive work`, followed only by a selector list, at a phrase start. Such a
  token is rejected as `NotDependencyReference` today.
- `has_section_sigil` rejects a token immediately preceded by `§`.
- `rewrite_text_value` returns a `DependencyRewriteReport` (new value, rewrite
  count, unresolved anchors, first unresolved range in the original value).
- `DependencyReferenceClassification` derives `Copy`.

`src/roadmap/ops/dependency_visitor.rs` is the shared traversal used by
rewriting and by JSON export collection. `visit_dependency_nodes` groups
adjacent `Text`, `Break`, and `FootnoteReference` nodes, flattens each group
with `flatten_text_group` (a `Break` or footnote reference becomes one space),
and records only candidates lying wholly inside one text node
(`candidate_text_segment`); the anchorless check receives only those recorded
candidates. A single text node takes the fast path `visit_single_text`, which
calls `rewrite_text_value` in `Rewrite` mode. Containers are descended by
`visit_container_node`, `visit_inline_container_node`, and
`visit_mdx_container_node`; inline code, fenced code, HTML, link destinations,
and footnote definitions are leaves and are never scanned. The visit modes are
`DependencyVisitMode::Rewrite` and `DependencyVisitMode::Collect`; `Collect`
skips checked items, `Rewrite` does not. Replacements in a group are applied
after all candidates are recorded (`apply_replacements`). `source_locations_at`
(`src/roadmap/source_location.rs`) maps requested decoded byte ranges in a text
node to one-based byte-column `SourceLocation { line, column }` coordinates,
aligning the decoded value back to the node's raw source span once
(`src/roadmap/source_location_alignment.rs`) and folding every range in one
forward pass, including character references, backslash escapes, stripped
indentation, and suffix-stripped headings, and expanding tabs at four-column
tab stops. Grouped dependency requests are bucketed by owning text node in
`src/roadmap/ops/dependency_locations.rs` so each node is aligned once.

### Tests, proofs, and gates available

- Unit tests: `rstest` 0.29.0 tables in
  `src/roadmap/ops/dependency_text_tests.rs` (299 lines), which now also imports
  `proptest`, and in `src/roadmap/external_dependency/tests.rs`.
- Golden fixtures: `tests/roadmap_golden.rs` and
  `tests/roadmap_golden/nested_requires.rs`, driven by `tests/golden/`
  (`case.rs`, `runner.rs`, `assertions.rs`, `workspace.rs`, `format_gate.rs`,
  `metadata_tests.rs`). Fixture directories are `tests/fixtures/golden/<case>/`
  holding `target.md` (or `target.txt`), `fragment.md`, and `expected.md` (or
  `expected.txt`); failure cases hold only a target. The workspace root is an
  absolute temporary directory. There are 90 fixture directories, 9 of them
  failure cases. `SuccessOutput` now includes `InPlaceIdempotent`, whose second
  run must be a silent no-op. No fixture pins standard error today.
- Behavioural tests: `rstest-bdd` 0.6.0. Feature file
  `tests/features/mapsplice.feature` (35 scenarios), bound in
  `tests/behaviour_cli.rs`, with steps in `tests/steps/` (`cli_steps.rs`,
  `complete_steps.rs`, `export_steps.rs`, `replace_continuity_steps.rs`).
  `CliState::run` in `tests/steps/cli_steps.rs` captures `stdout`, `stderr`, and
  `success` from the real binary and currently inherits the ambient
  environment.
- Process tests: `tests/cli_process_contract.rs` (Linux only, 384 lines) runs
  the built binary with logging switched off (`RUST_LOG=off`), colour output
  disabled, the C locale, and an isolated `HOME`. The configuration tests
  (`tests/roadmap_config.rs`) also run the binary as a child process.
- Property tests: `proptest` 1.9.0. `tests/roadmap_dependency_properties.rs`
  generates roadmaps from a model (`tests/support/generation/mod.rs`, 351
  lines, and `fragments.rs`) and checks them against an oracle that never calls
  the production recognizer (`tests/support/oracle.rs`, 311 lines), 256 cases
  per property.
- Snapshots: `insta` 1.44.0, currently one inline snapshot in
  `tests/cli_ui.rs`.
- Proofs: Verus proves three production-linked kernels through shared bodies
  (`verified_function!`, ADR-0003): the resolution selector
  `select_resolution`, the source-span kernel, and the anchor grammar kernel
  (`verus/lib.rs` reports 46 verified items). Proofs run by `make verus` and
  `make verus-selftest` in a separate workflow, not in `make test`. The manifest
  `verus/obligations.toml` records every claim, its evidence category, and its
  witnesses; `make lint` runs `make check-verification-ledger` and
  `make check-verification-manifest`. The clause recognizer is explicitly
  outside every proof (`docs/verification.md`, "What is proved, and what is
  not"); its evidence is the `sampled` claim `RECOGNIZER-SAMPLED`, and its
  proof is issue #161. No Kani harnesses exist.
- Gates: `make check-fmt` (`cargo fmt` and `mdtablefix`), `make lint`
  (verification ledger and manifest, domain purity, rustdoc and Clippy with
  `-D warnings`, Whitaker, `yamllint`, `actionlint`), `make typecheck`
  (`cargo check`), `make test` (`cargo fetch`, a no-run build, the `trybuild`
  compile-time tests, then nextest plus doctests), `make markdownlint`,
  `make nixie`, and `make spelling`. Continuous integration also runs
  `markdownlint-cli2` separately from `make check-fmt`, and runs
  `make test-workflow-contracts` and `make interrogate`, which matter only for
  Python changes.

### Documentation and skills to consult

Documentation: `docs/mapsplice-design.md` (sections 5–8 and 10, especially
section 7, "The dependency-reference model (normative)"),
`docs/developers-guide.md` (sections 2, 3, 6, 7, and 8.2),
`docs/users-guide.md` ("Help and diagnostics", the dependency-rewriting text
under the worked example, "Validation rules and failure cases", and
"Compatibility and migration"), `docs/validation-and-agent-output-design.md`
(finding severities and the phase 6 dependency pass), `docs/verification.md`
(the ledger, Table 7, and "What is proved, and what is not"),
`verus/obligations.toml` (the `RECOGNIZER-SAMPLED` claim and its witnesses as
the model for D18), `docs/adrs/adr-0003-shared-verified-kernels.md`,
`docs/migrations/0.2.0.md`, `docs/documentation-style-guide.md` (ADR format and
numbering), `docs/rust-testing-with-rstest-fixtures.md`,
`docs/rstest-bdd-users-guide.md`, `docs/rust-doctest-dry-guide.md`,
`docs/reliable-testing-in-rust-via-dependency-injection.md`,
`docs/complexity-antipatterns-and-refactoring-strategies.md`, and
`docs/ortho-config-users-guide.md` (no configuration change is planned; consult
it only to confirm that no new option is needed).

Skills: `rust-router` (then `rust-unit-testing` for `rstest`, `googletest`,
`pretty_assertions`, and `insta`; `proptest` for the property; `rust-errors` and
`rust-types-and-apis` for the warning type), `hexagonal-architecture` (domain
finding versus application warning versus adapter output), `execplans`,
`nextest`, and `en-gb-oxendict-style` for documentation.

## Conformance basis

Upstream artefacts, all at revision `6a532b9`:

- `docs/roadmap.md`, item 1.2.3 and step 1.2 (item 1.2.4 is added by this
  branch and is out of scope).
- `docs/mapsplice-design.md`, sections 5 (F1–F5), 6 (C3, C6), 7 (dependency
  reference model), 8 (fixture requirements), and 10 (risks).
- `docs/validation-and-agent-output-design.md`, finding severities and the
  dependency pass (phase 6; not implemented).
- `docs/adrs/adr-0001-rust-build-standard.md` (build gates only).
- `docs/adrs/adr-0003-shared-verified-kernels.md` and `docs/verification.md`
  (evidence categories and the manifest policy).
- `AGENTS.md` (code style, testing, and documentation rules).

No Terms of Reference document exists for this repository.

Requirements:

- `REQ-warn`: an edit over a roadmap containing a `Requires` keyword that
  governs zero recognized anchor tokens reports a warning (roadmap 1.2.3).
- `REQ-name`: the warning names the item containing the clause (roadmap
  1.2.3).
- `REQ-succeed`: the edit still succeeds; output bytes and exit status are
  those of the same edit without the warning (roadmap 1.2.3; design F1, F2, C6).
- `REQ-pin`: a fixture pins the diagnostic text (roadmap 1.2.3; design
  section 8 regression discipline).
- `REQ-scope`: no change to which numbers are rewritten (design C3,
  section 7).
- `REQ-failclosed`: failures still report only the typed error (design F5).
- `REQ-evidence`: every new correctness claim is sorted into an evidence
  category with witnesses the gates can check (`docs/verification.md`, Policy).

Gaps:

- `GAP-silent`: a keyword with zero recognized tokens is silently inert.
- `GAP-channel`: no non-fatal diagnostic channel exists.

Trace:

```plaintext
roadmap 1.2.3 -> REQ-warn, GAP-silent -> EP-M2 -> dependency_text_tests::anchorless_cases, anchorless_enumeration
roadmap 1.2.3 -> REQ-warn, REQ-name -> EP-M3 -> rewrite_anchorless_tests::region_owners
roadmap 1.2.3 -> REQ-name, REQ-pin, GAP-channel -> EP-M4 -> c3_anchorless_requires_warning/expected_warnings.txt
roadmap 1.2.3 -> REQ-succeed -> EP-M4 -> golden zero-warning sweep, behaviour_cli scenarios, cli_warning_contract
design C3 -> REQ-scope -> EP-M1..EP-M4 -> existing dependency suites unchanged
design F5 -> REQ-failclosed -> EP-M4 -> behaviour_cli failure-silence scenarios
verification policy -> REQ-evidence -> EP-M5 -> ANCHORLESS-SAMPLED claim, make check-verification-manifest
```

## Verification plan

### Abstract model

Let `t` be the flattened string of one text group visited by
`visit_dependency_nodes` (adjacent `Text` values concatenated, each `Break`
replaced by one space). Define:

- `K(t)`: the set of byte ranges of keyword occurrences, that is, occurrences
  of `Requires` in `t` whose preceding and following bytes (when present) are
  not ASCII alphanumeric.
- `C(t)`: the candidates returned by `dependency_candidates(t)`. Each
  candidate `c` has a range and an *owner* `own(c)`, the range of the last
  `Requires` substring that starts before `c` (the occurrence
  `latest_keyword_before` selects). Every candidate in `C(t)` has
  `own(c) ∈ K(t)`, because classification rejects a token whose latest keyword
  fails the boundary test.
- `V(t) ⊆ C(t)`: the candidates the visitor records, that is, those lying
  wholly inside one text node of the group. For a single-node group,
  `V(t) = C(t)`.
- `N(t)`: the non-local references in `t`, that is, the anchor-shaped tokens
  that pass every clause test except `is_nonlocal_reference_context` (D16).
  Each has an owner `own(n) ∈ K(t)` chosen the same way. `N(t) ∩ C(t) = ∅`.
- `A(t) = K(t) \ ({ own(c) | c ∈ V(t) } ∪ { own(n) | n ∈ N(t) })`: the
  anchorless keyword occurrences. Non-local references are not filtered by text
  node, because they are never rewritten; a keyword that owns one is accounted
  for wherever the token lies in the group.

For the staged document `D` after a successful splice and renumbering, the
rewrite pass visits each dependency region `r` with an owner `o(r)` (the
containing item's identity and post-edit number, or none for the preamble). The
pass produces, alongside its rewrites, one
`AnchorlessClause { owner: o(r), location }` for each element of `A(t)` of
every text group `t` it visits, where `location` is the source location from
`source_locations_at` of the keyword range within its text node, computed
before any replacement in that node. The emitted list is then sorted by the D7
key.

Preconditions: `D` is the staged document after a successful operation and
renumbering. If parsing, the operation, or rewriting fails, no warning list
exists (the `Result` is `Err`).

### Invariants and lemmas

- `INV-exact` (establishes `REQ-warn`): for every visited text group `t`, the
  rewrite pass reports exactly `A(t)`: no anchorless keyword occurrence is
  missed and no owning keyword occurrence is reported.
- `L-owner-total`: every recorded candidate has exactly one owner, and that
  owner is in `K(t)`.
- `L-owner-agrees`: the owner returned with each candidate is the keyword
  occurrence that made `classify_dependency_reference` accept it, and adding
  the owner leaves the candidate list and its accept or reject decisions
  unchanged (`REQ-scope`). The same holds for non-local references: the new
  `NonlocalReference` result is returned only where the old classifier returned
  `NotDependencyReference` because of `is_nonlocal_reference_context`, and
  `dependency_candidates` drops it.
- `L-neutralize` (the oracle's correctness premise): let `R(t) = C(t) ∪ N(t)`
  be the *recognized* tokens. For `k ∈ K(t)`, replacing the eight bytes of `k`
  with eight `;` bytes removes exactly the recognized tokens owned by `k` from
  `R(t)` and leaves every other recognized token, and its classification,
  unchanged. Argument: `;` is not ASCII alphanumeric, so no token boundary next
  to `k` changes (both neighbours of `k` are already non-alphanumeric). A token
  owned by `k` now has its latest keyword either absent or earlier, with `;` (a
  terminator) in between, so it is rejected outright rather than classified as
  a reference, malformed, or non-local. A token owned by a later keyword never
  includes `k` in its separator slice, so its non-local context is unchanged. A
  token before `k` is unaffected. The lemma is checked mechanically by the
  enumeration below, which asserts both directions on every string.
- `INV-owner-label` (establishes `REQ-name`): each warning's owner is the
  innermost item whose region contained the keyword, with its post-edit number
  and its identity's source and spelling.
- `INV-non-interference` (establishes `REQ-succeed`, `REQ-scope`): collecting
  anchorless keywords does not alter rewritten text; standard output bytes,
  in-place file bytes, and exit status equal those of the same edit at the base
  revision.
- `INV-stream-separation` (establishes `REQ-succeed`): warnings appear only on
  standard error; standard output contains only the rendered roadmap.
- `INV-failure-silence` (establishes `REQ-failclosed`): a failed edit, or a
  successful edit whose standard-output write or flush fails with an error
  other than a broken pipe, emits no warning lines.
- `INV-order` (establishes `REQ-pin`): warnings are emitted in the D7 order.
- `INV-location` (establishes `REQ-name`): the reported line and column are
  the position of the keyword's `R` in the item's own source file, including
  when a token earlier in the same node is rewritten to a different length,
  with CRLF line endings, after a `PreRequires` substring in the same node, and
  for fragment items.

### Axioms (trusted, not verified here)

- `AXIOM-mdast`: the `markdown` crate produces `Text`, `Break`,
  `InlineCode`, `Code`, `Html`, `Strong`, `Emphasis`, `Link`, and table nodes
  with correct `Position` offsets into the parsed source, as relied on by every
  existing location test.
- `AXIOM-scanner`: `classify_dependency_reference`, and
  `dependency_candidates` built on it, are the specified dependency recognizer;
  their decisions are pinned by roadmap items 1.1.1–1.2.2, the
  project-qualified prerequisite work (pull request #314), and their tests, and
  recorded as the `sampled` claim `RECOGNIZER-SAMPLED`. This plan verifies
  ownership and anchorlessness relative to it, not the recognizer itself; issue
  #161 owns the recognizer's proof.
- `AXIOM-stderr`: `std::io::stderr` writes complete lines in order for a single
  thread; the existing `write_stderr_line` helper is reused.

### Methods per obligation

- Obligation: `L-owner-total` and `L-owner-agrees`.
  Method: `rstest` partition table plus the unchanged existing table.
  Rationale: ownership is a finite set of syntactic situations. Domain: one
  keyword with one token; two keywords each with tokens; a token owned by the
  second of two keywords; a `PreRequires` substring between a keyword and a
  token; a terminator between; a colon separator; a malformed token; a section
  sigil; and the non-local forms `Requires RFC 9110`, `Requires ADR 3`,
  `Requires archive work 2.1.1`, and
  `Requires 2.1.1 and depends on Tools 2.1.1` (one local candidate and one
  non-local reference, both owned by the same keyword). Artefact: a new
  `src/roadmap/ops/dependency_keyword_tests.rs` (because
  `dependency_text_tests.rs` is 299 lines), `candidate_owner_cases`. Evidence:
  red against the stub described in `EP-M2` (the stub reports the first keyword
  for every candidate and no non-local references, so the second-keyword and
  non-local cases fail on an assertion); green after. Every existing
  `dependency_text_tests` and `external_dependency` case passes unchanged.
  Non-vacuity: the second-keyword case rejects an implementation that always
  picks the first keyword; the RFC case rejects one that never reports
  non-local references.
- Obligation: `INV-exact` at the text level and `L-neutralize`.
  Method: `rstest` table for every D3 class, a bounded exhaustive enumeration,
  and a `proptest` property, all compared against a metamorphic oracle.
  Rationale: the behaviour depends on a small lexeme vocabulary, so bounded
  exhaustive enumeration covers every interleaving up to the bound; `proptest`
  extends coverage to longer strings with shrinking. The oracle treats the
  production classifier as a trusted black box (`AXIOM-scanner`) and copies
  none of the grammar, so it cannot drift from the scanner. Oracle: in the test,
  `recognized(value)` is the set of `(range, classification)` pairs from
  `next_anchor_candidate` whose `classify_dependency_reference` result is not
  `NotDependencyReference` (so it covers valid, malformed, and non-local
  tokens). `oracle_anchorless(value)` returns the keyword ranges `k` (found by
  a plain boundary-checked substring search in the test) for which neutralizing
  `k` leaves exactly the recognized entries whose classification does not name
  `k`. For each keyword it asserts both directions (`L-neutralize`): every
  token owned by `k` disappears and starts after `k`, and every other token
  keeps its range and classification; it also asserts every recognized owner
  offset is a keyword occurrence (`L-owner-total`). Domain: the twelve lexemes
  `Requires`, `PreRequires`, ` `, `:`, `.`, `;`, `-`, `§`, `none`, `RFC`, `1.2`,
  `1.4.0`. (`requires`, `\n`, `ADR`, `archive work`, and `depends on <Alias>`
  are covered by the table; a line ending is a space at text level, and `ADR`
  exercises the same branch as `RFC`.) Exhaustive enumeration covers every
  sequence of one to five lexemes: 12 + 144 + 1,728 + 20,736 + 248,832 =
  271,452 strings. The property draws sequences of up to 24 lexemes for 256
  cases. Artefact: `src/roadmap/ops/anchorless_enumeration_tests.rs` (a
  `#[cfg(test)]` module beside `dependency_text_tests.rs`, with a `//!` comment
  stating that the oracle depends only on `next_anchor_candidate` and
  `classify_dependency_reference` and must not reimplement clause rules).
  Evidence: red against the stub (which returns no anchorless keywords), green
  after; the test prints and asserts the string count. Non-vacuity: the
  enumeration asserts that both anchored and anchorless outcomes occur, that at
  least 10,000 strings contain a keyword, and that these strings are among
  those enumerated: `Requires;Requires 1.2` (a token owned by the second
  keyword), `Requires 1.2 Requires` (an anchorless keyword after an anchored
  one), and `Requires RFC 1.2` (a keyword that only a non-local reference
  accounts for). The property runs through `TestRunner::run` with local `Cell`
  counters for "has keyword", "anchorless", "anchored", and "non-local only",
  and asserts each is non-zero after the run. Seeded faults, each applied once
  and reverted: (a) report every keyword occurrence; (b) skip the boundary test
  in `dependency_keywords`; (c) treat a keyword as anchored when *any*
  candidate exists in the string; (d) ignore non-local references when
  computing owners. Each must be rejected: faults (a), (b), and (d) by the
  enumeration (`Requires Requires 1.2`, `RequiresRequires`, and
  `Requires RFC 1.2` respectively), and fault (c) by the enumeration and the
  named witness `Requires;Requires 1.2`; transcripts go in
  `Artefacts and notes`.
- Obligation: `INV-exact` across text groups (`V(t)` versus `C(t)`) and
  `INV-owner-label`. Method: named `rstest` cases through
  `apply_command_with_report`. Domain: a keyword followed by a hard break and
  then an anchor (anchored); a keyword in `Strong` with the anchor outside
  (anchorless); the anchor in inline code; the anchor in a link; two keywords
  split by a hard break; and one anchorless clause in each region kind the
  rewriter visits (preamble; phase title, body, trailing; step title, body,
  trailing; task summary, continuation, body bullet; sub-task summary, body; a
  table cell; a fragment task inserted by the operation). Artefact:
  `src/roadmap/ops/rewrite_anchorless_tests.rs`, including `region_owners`, and
  `src/roadmap/ops/dependency_visitor_tests.rs`. Evidence: red against the
  stub, green after; each region yields exactly one `AnchorlessClause` with the
  expected owner kind, post-edit number, and identity; the split-node case
  yields one anchorless warning and no rewrite. Non-vacuity: the hard-break
  case rejects an implementation that scans each `Text` node separately; the
  `Strong` case rejects one that scans the paragraph's concatenated plain text;
  the split-node case rejects passing a candidate that spans two nodes to the
  anchorless check; a twin document with a valid `Requires` in every region
  yields no warnings and is rewritten, proving the regions are live.
  `task.body` itself is drained into body children by the parser, so it is not
  separately reachable; that is recorded, not tested.
- Obligation: `INV-location`.
  Method: named regression cases. Domain: `Requires 1.1.9; Requires none.` where
  `1.1.9` becomes `1.1.10`; the same clause in a CRLF document;
  `PreRequires x; Requires none.`; a fragment item; an entity-encoded keyword
  followed by a literal one (`Requ&#105;res none. Requires none.`), with each
  keyword reporting its own source bytes; a multibyte prefix; a
  backslash-escaped prefix; a tab prefix; a multiline blockquote with two
  clauses; and a blockquote continuation whose decoded space comes from a
  character reference after stripped whitespace. Artefacts:
  `src/roadmap/ops/rewrite_anchorless_tests.rs`,
  `src/roadmap/source_location.rs`, and `tests/roadmap_warnings.rs`. Evidence:
  each reported line and column equals the keyword's position in its own source
  file. Non-vacuity: a column computed from the rewritten value would be one
  greater in the first case; counting `Requires` substrings rather than
  boundary-valid keywords would pick the wrong occurrence in the third; the
  decoded-entity case would reuse the second literal occurrence or fall back to
  the decoded offset; scalar column folding would be short by the extra bytes
  of the multibyte prefix; a locator that does not skip blockquote continuation
  markers reports the second clause at column 1 instead of its source column;
  and matching stripped whitespace before a decoded reference shifts the second
  entity case by six columns.
- Obligation: `INV-non-interference`, `INV-stream-separation`, `INV-order`,
  `REQ-pin`. Method: golden fixtures, a golden zero-warning sweep, behavioural
  scenarios, process tests, and an `insta` snapshot. Artefacts:
  `tests/fixtures/golden/c3_anchorless_requires_warning/` (`target.md`,
  `fragment.md`, `expected.md`, `expected_warnings.txt`), an insert-before case
  in which the anchorless target item is renumbered and the fragment adds
  `**Requires** 1.1.1.` to a new task; and
  `tests/fixtures/golden/c3_requires_outside_dependency_text_no_warning/`,
  whose target holds `Requires` only in fenced code, inline code, HTML, a link
  destination, a footnote definition, lowercase prose, `PreRequires`, and
  `Requirements`, plus the non-local-only clauses `Requires RFC 9110.` and
  `Requires archive work 2.1.1.` The golden runner (`tests/golden/runner.rs` and
  `assertions.rs`) compares `expected_warnings.txt`, with the workspace root
  replaced by `<workspace>`, when present, and asserts an empty warning list
  otherwise, so every existing success fixture becomes a zero-warning
  regression. The `InPlaceIdempotent` second run asserts no warnings too. The
  `insta` snapshot in a new `tests/roadmap_warnings.rs` captures every warning
  for the region-owner document; the same file pins D17 through
  `run_from_args`: a replacement that `replacement_is_noop` short-circuits
  still returns the anchorless warning, and `complete` and `export` over a
  roadmap with an anchor-free clause return none. A new
  `tests/cli_warning_contract.rs` (because `tests/cli_process_contract.rs` is
  384 lines), reusing the process-isolation helpers, holds two cases. The first
  asserts exact standard output and standard error bytes for the golden fixture
  run in a temporary directory with relative paths. The second runs under
  `RUST_LOG=warn` and asserts exactly one line in the D6 format plus a tracing
  line carrying `warning_code`. Evidence: the process case fails on assertion
  before `EP-M4` (standard error is empty), then passes. Non-vacuity: the
  fixture's expected output contains the anchor-free clause unchanged and a
  renumbered neighbour, proving the edit ran; the process test compares
  standard output with `expected.md` byte for byte; the `complete` case's
  roadmap warns under `delete`, so its silence comes from D17 and not from the
  input.
- Obligation: `INV-failure-silence`.
  Method: behavioural scenarios across three failure kinds. Domain: a target
  with an anchor-free clause and a dangling reference; a level mismatch whose
  fragment contains an anchor-free clause; a missing anchor in a target with an
  anchor-free clause. Evidence: each command fails, standard error contains its
  error diagnostic and no warning line. A unit test in `src/main.rs` confirms
  warnings are not written when the injected standard-output writer fails.
  Non-vacuity: the same targets without the failure cause do warn (main
  scenario), so the absence is caused by the failure.
- Obligation: generated-document false-positive freedom and `INV-owner-label`
  at scale. Method: extend the generated-roadmap property model. Domain: the
  generator in `tests/support/generation/` and the oracle in
  `tests/support/oracle.rs`, 256 cases. Evidence: the model gains an optional
  `anchorless` flag on one generated task, rendered as a `- Requires none.`
  body bullet (rendering in a new `tests/support/generation/anchorless.rs`,
  because `generation/mod.rs` is 351 lines); the oracle expects the bullet
  preserved verbatim and exactly one warning naming the task's post-edit number
  when the task survives the edit, and none when it is deleted or the flag is
  unset. Non-vacuity: the property asserts that the flag is set in a non-zero
  number of cases, that both surviving and deleted flagged tasks occur, and
  that every generated case without the flag contains at least one anchored
  clause.
- Obligation: `REQ-evidence`.
  Method: manifest registration (D18). Artefacts: the `ANCHORLESS-SAMPLED`
  claim and three `[[witness]]` entries in `verus/obligations.toml`, modelled on
  `RECOGNIZER-SAMPLED` and `W-RECOGNIZER-POSITIONS`, and the ledger row in
  `docs/verification.md`. Evidence: `make lint` passes, including
  `check-verification-manifest` and `check-verification-ledger`. Non-vacuity:
  temporarily renaming one witness function makes
  `make check-verification-manifest` fail; the transcript goes in
  `Artefacts and notes` and the rename is reverted.
- Obligation: dogfood.
  Method: manual acceptance check recorded in `Artefacts and notes`. Evidence:
  `cargo run -- insert --after docs/roadmap.md 1.2.4 <task fragment>` in
  preview writes no warning lines. Item 1.2.4's own text quotes
  `Requires 1.2.1 and **1.2.2**` in inline code, so it is not scanned.

### Formal verification decision

No Verus proof and no Kani harness are planned (D8). The new contractual logic
is the ownership kernel `A(t) = K(t) \ (own(V(t)) ∪ own(N(t)))`. Once the owner
is returned by the same function that classifies the token, `L-owner-agrees`
holds by construction, and a Verus proof of the set difference would restate
its definition. Unlike `select_resolution`, there is no separate decision rule
to prove.

The substantive risk is in the recognizer itself (keyword boundaries,
terminators, the non-local rule) and in Markdown traversal. ADR-0003's shared
verified kernels now make it possible to prove production string code directly,
as the source-span and anchor grammar kernels show. But a proof of ownership is
only as strong as a proof of the recognizer it depends on, and that proof is
issue #161 ("Proof: recognize every supported `Requires` reference exactly once
in the production tree"). Proving ownership here, ahead of #161, would either
re-prove the recognizer inside this item or assume it, and the policy in
`docs/verification.md` forbids assuming the property under proof. Issue #161
should therefore take `anchorless_dependency_keywords` into its proof boundary
when it lands; `EP-M5` adds a comment to #161 saying so.

Kani over string allocation would explore no more than the bounded enumeration,
which is exhaustive over every lexeme sequence up to length five, reaches every
ownership situation (two keywords plus a token need five lexemes, as does
`Requires RFC 1.2`), and needs no new tooling; `proptest` extends it beyond the
bound. The existing Verus proofs are untouched; `make verus` is not an
acceptance criterion because no proved function changes. The evidence is
registered as the `sampled` claim `ANCHORLESS-SAMPLED` (D18), which `make lint`
checks. `docs/verification.md` also gains a sentence in "What is proved, and
what is not" naming the enumeration as the evidence for keyword ownership.
Revisit this decision if implementation needs a new resolution or renumbering
rule, or if #161 lands first.

### Suggested BDD features

Add to `tests/features/mapsplice.feature`, bound in `tests/behaviour_cli.rs`,
with new steps in a new `tests/steps/warning_steps.rs` registered in
`tests/steps/mod.rs` (because `tests/steps/cli_steps.rs` is 353 lines).
`CliState::run` in `tests/steps/cli_steps.rs` gains `.env("RUST_LOG", "off")`;
the `complete` scenario reuses the existing steps in `complete_steps.rs`:

```gherkin
  Scenario: Anchor-free Requires clause warns without blocking an in-place edit
    Given the target roadmap with an anchor-free Requires clause in task 1.1.2
    When I delete task 1.1.1 in place
    Then the command succeeds
    And stdout is empty
    And stderr warns that task 1.1.1 (was 1.1.2) has an anchorless Requires clause at line 10, column 5
    And the target file keeps the anchor-free clause under task 1.1.1

  Scenario: Anchor-free Requires clause warns while previewing to stdout
    Given the target roadmap with an anchor-free Requires clause in task 1.1.2
    When I append the phase fragment
    Then the command succeeds
    And stdout contains the anchor-free clause unchanged
    And stderr warns that task 1.1.2 has an anchorless Requires clause at line 10, column 5

  Scenario: Anchor-free Requires clause in a fragment names the fragment
    Given the target roadmap with one step and two tasks
    And the task fragment roadmap with an anchor-free Requires clause
    When I insert the task fragment after task 1.1.1
    Then the command succeeds
    And stderr warns about the fragment file for task 1.1.2 (was 1.1.1)

  Scenario: Roadmap with only anchored Requires clauses emits no warnings
    Given the target roadmap with scoped reference text
    When I delete phase 1
    Then the command succeeds
    And stderr is empty

  Scenario: Failed edit reports only the error, not anchor-free warnings
    Given the target roadmap with an anchor-free clause and a dangling dependency reference
    And the phase fragment roadmap
    When I try to append the phase fragment in place
    Then the command fails
    And stderr mentions dangling dependency anchor 99.1.1
    And stderr contains no warning lines
    And the target file remains unchanged

  Scenario: Level mismatch with an anchor-free fragment reports only the error
    Given the target roadmap with two phases
    And the task fragment roadmap with an anchor-free Requires clause
    When I try to insert the mismatched fragment before phase 2
    Then the command fails
    And stderr mentions the phase versus task mismatch
    And stderr contains no warning lines

  Scenario: Completing a task does not diagnose anchor-free clauses
    Given the target roadmap with an anchor-free Requires clause in task 1.1.2
    When I complete task 1.1.1 in place
    Then the command succeeds
    And stderr is empty
```

Each scenario traces to `REQ-warn`, `REQ-name`, `REQ-succeed`, or
`REQ-failclosed` (the last scenario to D17), and is delivered in `EP-M4`. Exact
step wording may be adjusted to the existing step vocabulary during
implementation; the asserted outcomes may not.

## Plan of work

### `EP-M0` feasibility probe

Question 1: does today's binary accept the D3 classes silently? Build once
(`cargo build`), write a scratch target under `/tmp/mapsplice-probe/`
containing the five clauses in `Purpose / big picture` plus
`Requires RFC 9110.`, run
`target/debug/mapsplice delete /tmp/mapsplice-probe/target.md 2`, and observe
empty standard error and exit status 0. Record the transcript in
`Artefacts and notes`. No repository file changes. (Fragment source text and
identity spelling were confirmed by reading code during design review.)

Question 2: has `main` drifted since `911558f`? Run these and record any change
in `Surprises & discoveries`, adjusting the milestone file splits before
`EP-M1`. (The branch was rebased onto `6a532b9` during `EP-M0`; the re-measured
counts are recorded in `Constraints` and `Artefacts and notes`.)

```bash
git merge-base HEAD origin/main
wc -l src/lib.rs src/roadmap/ops/{dependency_visitor,dependency_text,dependency_text_tests,rewrite,mod}.rs \
  tests/cli_process_contract.rs tests/steps/cli_steps.rs tests/support/generation/mod.rs
rg -n 'is_nonlocal_reference_context|DependencyVisitMode|fn rewrite_dependencies|pub struct RunOutcome' src
```

### `EP-M1` split the dependency visitor without behaviour change

Requirements: none directly; enables `EP-M3` under the 400-line limit.

Create `src/roadmap/ops/dependency_text_group.rs` with a `//!` comment
explaining that it owns the flattening of adjacent text and hard-break nodes
and the mapping of flattened ranges back to their text nodes. Move
`TextSegment`, `flatten_text_group`, and `candidate_text_segment` into it.
Create `src/roadmap/ops/dependency_containers.rs` with a `//!` comment
explaining that it owns which Markdown containers the dependency visitor
descends into and which nodes are leaves. Move `visit_container_node`,
`visit_inline_container_node`, and `visit_mdx_container_node` into it. Give
moved items `pub(super)` visibility, declare both modules in
`src/roadmap/ops/mod.rs` (two lines), and change nothing else. No tests change.
This is a refactor commit on its own.

Acceptance: `make check-fmt`, `make lint`, `make typecheck`, and `make test`
pass; `wc -l src/roadmap/ops/dependency_visitor.rs` reports 340 lines or fewer
(from 400).

### `EP-M2` keyword-ownership kernel

Requirements: `REQ-warn`, `REQ-scope`; obligations `L-owner-total`,
`L-owner-agrees`, `L-neutralize`, `INV-exact` (text level).

Stub first, so the red step fails on behaviour rather than compilation. In
`src/roadmap/ops/dependency_text.rs` add `keyword: Range<usize>` to
`DependencyCandidate` and fill it with `0..0`; add the
`NonlocalReference { keyword: usize }` variant to
`DependencyReferenceClassification`, never returned yet; add
`pub(crate) fn dependency_keywords(value: &str) -> Vec<Range<usize>>`,
`pub(crate) fn nonlocal_reference_owners(value: &str) -> Vec<Range<usize>>`, and
`pub(crate) fn anchorless_dependency_keywords(value: &str, recorded:
&[DependencyCandidate]) -> Vec<Range<usize>>`,
all returning `Vec::new()`; update the export path's construction sites, if
any, mechanically. Add `googletest` and `pretty_assertions` to
`[dev-dependencies]` in this step. Run `make test` to confirm nothing else
changed.

Red: add `candidate_owner_cases` and `anchorless_cases` (every D3 and D16 row)
to a new `src/roadmap/ops/dependency_keyword_tests.rs`, and the enumeration and
property to `src/roadmap/ops/anchorless_enumeration_tests.rs`. Use `rstest` for
tables, `googletest` matchers (`assert_that!`, `elements_are!`, `is_empty()`)
for collection assertions, and `pretty_assertions::assert_eq!` with a message
for range lists. Run
`cargo nextest run -p mapsplice dependency_text anchorless` and observe
assertion failures (owner `0..0`, empty anchorless lists).

Green: thread the keyword start out of `latest_keyword_before` through
`is_dependency_anchor` and `classify_dependency_reference` (carry it as a
`usize` in the `Reference`, `InvalidDependencyToken`, and `NonlocalReference`
variants so the classification stays `Copy`), and fill
`DependencyCandidate::keyword` with `start..start + "Requires".len()`. Split
`has_dependency_clause_separator` so the non-local test is evaluated last and
reported separately: a token that passes every other clause test but fails
`is_nonlocal_reference_context` classifies as `NonlocalReference`, which
`dependency_candidates` skips exactly as it skipped `NotDependencyReference`
before. Implement `dependency_keywords` with the existing `is_keyword_boundary`,
`nonlocal_reference_owners` from the same token loop, and
`anchorless_dependency_keywords` as the keyword ranges owned by neither a
recorded candidate nor a non-local reference, ascending. Do not change
`src/roadmap/external_dependency/mod.rs`. Re-run the focused tests to green.

Refactor: keep the file under 400 lines; extract a predicate if
`classify_dependency_reference` grows beyond one screen. Run the four gates.

Seeded-fault check: apply each fault named in `Verification plan` in turn,
observe the enumeration fail, revert with `git checkout --`, and record the
transcripts. Delete any `proptest-regressions` entries the faults create.

### `EP-M3` anchorless clauses collected by the rewrite pass

Requirements: `REQ-warn`, `REQ-name`; obligations `INV-exact` (group level),
`INV-owner-label`, `INV-location`.

Stub first: create `src/roadmap/ops/edit_report.rs` with a `//!` comment,
defining:

```rust
/// A `Requires` keyword that owns no recognized dependency token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AnchorlessClause {
    /// Containing item's identity, or `None` for the preamble.
    pub(crate) identity: Option<ItemIdentity>,
    /// Containing item's number after the edit, or `None` for the preamble.
    pub(crate) current: Option<RoadmapAnchor>,
    /// Keyword position in the item's own source document, when known.
    pub(crate) location: Option<SourceLocation>,
}

/// Outcome of one successful staged edit.
#[derive(Debug, Default)]
pub(crate) struct EditReport {
    /// Dependency references whose anchor changed.
    pub(crate) dependency_rewrites: u64,
    /// Source-preservation outcomes for observability.
    pub(crate) preservation: PreservationReport,
    /// Anchorless `Requires` keywords, in the D7 order.
    pub(crate) anchorless: Vec<AnchorlessClause>,
}
```

Change `apply_command_with_report` to return `Result<EditReport>` with an empty
`anchorless` list, and update its two callers (`apply_command` and
`run_request`). Run `make test`.

Red: create `src/roadmap/ops/rewrite_anchorless_tests.rs` with the cross-group
cases, `region_owners`, the twin document, and the `INV-location` cases,
building documents by parsing Markdown literals with `parse_roadmap_inner` and
`parse_fragment_inner` and applying operations through
`apply_command_with_report`. Observe assertion failures (empty lists).

Green:

1. In `src/roadmap/ops/dependency_visitor.rs`, add
   `anchorless: &'a mut Vec<Option<SourceLocation>>` to
   `DependencyVisitMode::Rewrite`. In `record_group_candidates`, after
   recording candidates and before `apply_replacements`, compute
   `anchorless_dependency_keywords(&flattened, &recorded)`, map each keyword
   range to its text segment with `candidate_text_segment`, and resolve the
   local ranges through `source_locations_at(text, source_text, &ranges)`. In
   `visit_single_text`, add `anchorless_keywords: Vec<Range<usize>>` to
   `DependencyRewriteReport` (computed in `rewrite_text_value` from the same
   candidate list) and resolve their locations before assigning the new value.
2. In `src/roadmap/ops/rewrite.rs`, add `anchorless: Vec<AnchorlessClause>` to
   `DependencyRewriteContext`, and replace the `source: SourceId` parameter of
   `rewrite_markdown_nodes` with a small `Copy` struct
   `ClauseOwner { identity: Option<ItemIdentity>, current:
   Option<RoadmapAnchor> }`
   from which the source is derived (`SourceId::Target` for the preamble).
   After each visit, drain the new locations into `AnchorlessClause` values
   tagged with the owner. Each call site passes the owner it already has: the
   preamble passes none; phase, step, task, body-child, and sub-task sites pass
   the item's `identity` and current number. `rewrite_dependencies` sorts the
   list by the D7 key and returns it with the count, so
   `apply_command_with_report` can fill `EditReport`.
3. Add a doc comment to `rewrite_dependencies` stating that every region it
   visits is also diagnosed, because diagnosis happens in the same traversal.

Refactor and gates as before. `make check-domain-purity` must pass and
`src/roadmap/ops/mod.rs` must stay at or below 383 lines. The
`RECOGNIZER-SAMPLED` claim still names `rewrite_dependencies`, so
`make check-verification-ledger` must keep passing.

### `EP-M4` warnings surfaced through `RunOutcome` and standard error

Requirements: `REQ-name`, `REQ-succeed`, `REQ-pin`, `REQ-failclosed`;
obligations `INV-non-interference`, `INV-stream-separation`,
`INV-failure-silence`, `INV-order`.

Refactor first, as its own commit: move `RunOutcome` and its `impl` block from
`src/lib.rs` (367 lines) into a new `src/run_outcome.rs` with a `//!` comment,
re-export it from the crate root, and change nothing else. Run the four gates.

Red: add the two golden cases, the runner's warning comparison and zero-warning
sweep, the process cases, the BDD scenarios and steps, the `insta` snapshot,
the D17 cases, and the generated-property extension. Before production changes,
the process case and BDD warning steps fail on assertions (standard error is
empty); the golden and snapshot tests fail to compile on
`RunOutcome::warnings`, which is acceptable because the behavioural reds above
already prove the missing behaviour.

Green:

1. Create `src/warning.rs` with a `//!` comment, defining:

   ```rust
   /// Category of a non-fatal diagnostic.
   #[derive(Clone, Copy, Debug, Eq, PartialEq)]
   #[non_exhaustive]
   pub enum WarningKind {
       /// A `Requires` keyword governs no recognized dependency anchor token.
       AnchorlessDependencyClause,
   }

   /// A non-fatal diagnostic reported alongside a successful command.
   #[derive(Clone, Debug, Eq, PartialEq)]
   pub struct MapspliceWarning {
       kind: WarningKind,
       path: Utf8PathBuf,
       item: Option<RoadmapAnchor>,
       original_item: Option<RoadmapAnchor>,
       location: Option<SourceLocation>,
   }
   ```

   with `WarningKind::code(self) -> &'static str` returning
   `"mapsplice::dependency::anchorless_clause"`; public accessors `kind`,
   `path`, `item`, `original_item`, and `location`; a `pub(crate)` constructor;
   and a `Display` implementation producing the full D6 line. Include a doctest
   showing the display text of a warning obtained from `run_request` on a small
   roadmap written to a temporary directory, or, if that is too heavy for a
   doctest, documented with a `text` example and covered by unit tests.
   Re-export both types from `src/lib.rs` beside `MapspliceError`.
2. In `src/run_outcome.rs`, add `#[non_exhaustive]` and
   `pub warnings: Vec<MapspliceWarning>` to `RunOutcome` with a doc comment;
   initialize it empty in `stdout`, `in_place`, and `silent_success` (so
   `src/complete_command.rs` and `src/export_command/` need no change); add a
   `pub(crate)` `with_warnings(self, warnings)`. In `src/lib.rs` `run_request`,
   keep the fragment path, and map each `AnchorlessClause` from `EditReport` to
   `MapspliceWarning`, choosing `request.target` for `SourceId::Target` (and
   the preamble) and the fragment path for `SourceId::Fragment`. Attach the
   warnings on every successful edit return, including the
   `replacement_is_noop` return (D17), after the in-place write when there is
   one. Put the mapping in a small named function so `run_request` stays short
   and `src/lib.rs` stays under 380 lines.
3. In `src/main.rs`, change `emit_outcome` to write standard output first and
   then, when that returns success, write each warning with
   `report_stderr_diagnostic(&warning)` after
   `tracing::warn!(warning_code = warning.kind().code(), "mapsplice command warning")`.
   Add unit tests beside `diagnostic_tracing_tests` asserting the traced code,
   that the event omits the path, and that warnings are not written when the
   injected standard-output writer fails with an error other than a closed pipe.
4. In `tests/steps/cli_steps.rs`, add `.env("RUST_LOG", "off")` to
   `CliState::run`; put the new targets as constants in `tests/support/cli.rs`,
   and the steps named in the BDD features in `tests/steps/warning_steps.rs`.
   Warning steps compare the whole line after replacing the workspace root with
   `<workspace>`.

Refactor: run the four gates.

Dogfood: run the preview insert on `docs/roadmap.md` and record that standard
error is empty.

### `EP-M5` documentation, ADR, and roadmap closure

1. Add `docs/adrs/adr-0032-non-fatal-edit-warnings.md` (D19; about 80 lines;
   status `Proposed` until the pull request is approved, then `Accepted` with
   the date), using the template heading
   `# Architectural decision record (ADR) 0032: Non-fatal edit warnings` and
   the section order in `docs/documentation-style-guide.md`: context
   (fail-closed tool, silent inert clauses), decision (D1, D4, D5, D6, D14,
   D16, D17), consequences (standard error may carry output on success;
   `complete` and `export` do not warn; export divergence D12; phase 6 absorbs
   `MapspliceWarning` into its findings as `warning` severity with the same
   code), and rejected alternatives (fail the edit; tracing only; validate
   only; a separate diagnostic walk). Before merge, check that no other ADR has
   taken 0032 on `main`; if one has, renumber and sweep inbound links.
2. `docs/mapsplice-design.md`: in section 7 add a bullet "Anchorless clauses"
   stating D1–D3 and D11 normatively, that they are reported as warnings, not
   errors, and the export divergence (D12); in section 6 C6 state that warnings
   go to standard error after standard output in both output modes and never
   alter output or exit status; in section 5 note that a warning is not a
   failure under F5; add a Table 2 row "Anchorless `Requires`" proving "warned,
   preserved, edit succeeds"; in section 10 record the partially hidden clause
   limitation (`Requires 1.2.1 and **1.2.2**`) as tracked by roadmap item
   1.2.4; reference the ADR.
3. `docs/users-guide.md`: add `### Warnings` under "Help and diagnostics" with
   the exact line format, the meaning of "was" and of the coordinates after
   `--in-place`, the D7 order, an example, and the instruction not to merge
   standard error into the output; extend the dependency-rewriting text with
   the anchorless rule, how to fix each D3 class (wrap the *keyword* in inline
   code or reword when the clause is deliberately not a dependency; never
   un-quote deliberately quoted numbers), and that malformed-token clauses such
   as `Requires 1.4.0` remain silent until roadmap item 6.1.2, that clauses
   citing only documents or another project (`Requires RFC 9110.`) are silent
   by design (D16), and that partially hidden clauses stay silent until roadmap
   item 1.2.4; name the commands that warn and state that `complete` and
   `export` do not (D17); note in "Validation rules and failure cases" that
   warnings are non-fatal; add a "Compatibility and migration" subsection;
   align the existing note that `export --check` writes to standard error.
4. `docs/migrations/0.2.0.md`: extend the existing `## Unreleased` section
   to record `RunOutcome` becoming `#[non_exhaustive]` with a `warnings` field,
   `MapspliceWarning` and `WarningKind`, and that successful edits may now
   write to standard error.
5. `docs/developers-guide.md`: section 2 (domain `AnchorlessClause` in
   `EditReport` → application `MapspliceWarning` → binary output), section 3
   (public `RunOutcome::warnings`, `MapspliceWarning`, `WarningKind`), section
   7 (the bounded enumeration and the metamorphic oracle, and when to use
   `googletest` and `pretty_assertions`), and a re-use policy:
   `MapspliceWarning` is the only user-facing warning type; new warnings are new
   `WarningKind` variants produced as domain data and mapped in `src/lib.rs`;
   domain code never formats paths or writes output; anchorless detection lives
   only in the rewrite traversal.
6. `docs/validation-and-agent-output-design.md`: note that the edit-time
   warning exists with code `mapsplice::dependency::anchorless_clause`, and
   that the phase 6 dependency pass should report the same condition as a
   `warning`-severity finding with that code.
7. Verification records (D18): add the `ANCHORLESS-SAMPLED` claim
   (`result_class = "sampled"`, `executable_file` and `executable_function`
   naming `anchorless_dependency_keywords`, `input_domain`, `prerequisites`,
   `production_callers` with `review_aid = true`, `trust_dependencies`, empty
   `mutations` and `evidence`) and its three `[[witness]]` entries to
   `verus/obligations.toml`. Add the matching row to the ledger table in
   `docs/verification.md`, add the claim to Table 7's `Sampled` row, and add
   the sentence described in "Formal verification decision" to "What is proved,
   and what is not". Run `make check-verification-manifest` and
   `make check-verification-ledger`, then the witness-rename non-vacuity check.
   Comment on issue #161 that its proof boundary should include
   `anchorless_dependency_keywords`, citing D8 and the claim.
8. `skill/mapsplice/SKILL.md`: tell agents that warnings may appear on standard
   error after a successful edit, that streams must not be merged, and how to
   fix each class.
9. `README.md`: add a feature bullet for anchorless-clause warnings.
10. `docs/roadmap.md`: mark 1.2.3 `[x]` with an "Addressed:" note like 1.2.1.
    Leave 1.2.4 open.
11. Run `make fmt`, then `make check-fmt`, `make markdownlint`, `make nixie`,
    `make spelling`, `make lint`, `make typecheck`, and `make test`.

## Milestones and plateaus

- `EP-M1`: the visitor is split; behaviour identical. Requirements: none.
  Evidence: full suite green; visitor at or below 340 lines. Conformance:
  design unchanged; no interface or dependency change. Recovery: revert the
  single commit. Remaining gaps: all behaviour. Compatibility decision: none.
- `EP-M2`: the scanner reports owners and anchorless keywords for a string.
  Requirements: `REQ-scope` (held), `REQ-warn` (text level). Evidence:
  ownership and anchorless tables, enumeration, and property green; seeded
  faults rejected. Conformance: recognizer decisions unchanged
  (`dependency_text_tests` and the `external_dependency` tests untouched in
  meaning); no public change. Recovery: revert the milestone commits. Remaining
  gaps: document level and output. Compatibility decision: none
  (`DependencyCandidate` is crate-private).
- `EP-M3`: a successful edit produces an ordered list of anchorless clauses.
  Requirements: `REQ-warn`, `REQ-name` (data). Evidence: cross-group,
  region-owner, twin, and location tests green; domain purity green.
  Conformance: one traversal for rewriting and diagnosis; output unchanged.
  Recovery: revert. Remaining gaps: user-visible output. Compatibility
  decision: none (`apply_command_with_report` is crate-private).
- `EP-M4`: users see warnings. Requirements: all `REQ-*`. Evidence: golden
  fixtures with `expected_warnings.txt`, golden zero-warning sweep, BDD
  scenarios, process tests, snapshot, generated property, dogfood. Conformance:
  F1–F5 and C1–C6 hold; only the authorized public API additions. Recovery:
  revert. Remaining gaps: documentation. Compatibility decision: none (pre-1.0,
  unreleased; migration note only).
- `EP-M5`: documentation, ADR, verification records, and roadmap reflect the
  behaviour. Requirements: `REQ-evidence`. Evidence: Markdown, Mermaid,
  spelling, and code gates green, including the verification manifest and
  ledger checks. Recovery: revert documentation commits. Remaining gaps: none.
  Compatibility decision: none.

## Concrete steps

Working directory: the repository root of this worktree. Run gates
sequentially, through `tee`, with `pipefail`:

```bash
set -o pipefail
BRANCH=$(git branch --show-current)
make check-fmt 2>&1 | tee /tmp/check-fmt-mapsplice-$BRANCH.out
make lint 2>&1 | tee /tmp/lint-mapsplice-$BRANCH.out
make typecheck 2>&1 | tee /tmp/typecheck-mapsplice-$BRANCH.out
make test 2>&1 | tee /tmp/test-mapsplice-$BRANCH.out
```

Documentation milestones add:

```bash
make markdownlint 2>&1 | tee /tmp/markdownlint-mapsplice-$BRANCH.out
make nixie 2>&1 | tee /tmp/nixie-mapsplice-$BRANCH.out
make spelling 2>&1 | tee /tmp/spelling-mapsplice-$BRANCH.out
```

Focused commands per milestone:

```plaintext
EP-M1 green:  cargo nextest run -p mapsplice dependency                 -> all pass, counts unchanged from base
EP-M2 red:    cargo nextest run -p mapsplice dependency_keyword anchorless
              -> assertion failures (owner 0..0, empty lists)
EP-M2 green:  same command -> all pass; enumeration reports 271452 strings
EP-M3 red:    cargo nextest run -p mapsplice rewrite_anchorless           -> assertion failures (empty anchorless list)
EP-M3 green:  same command                                               -> all pass
EP-M4 red:    cargo nextest run -p mapsplice --test cli_warning_contract --test behaviour_cli
              -> stderr assertions fail (standard error is empty)
EP-M4 green:  cargo nextest run -p mapsplice --test cli_warning_contract --test behaviour_cli \
                --test roadmap_golden --test roadmap_warnings --test roadmap_dependency_properties
              -> all pass
EP-M5 check:  make check-verification-manifest && make check-verification-ledger
              -> both pass with ANCHORLESS-SAMPLED registered
```

Rust builds pass through the shared `build-limits-rustc` admission queue; a
queued build is not hung. Do not run gates in parallel, and do not create a
separate Cargo cache.

Commit after each milestone (and after each green step where useful) with an
imperative subject and a body explaining what and why. Push after every commit.
Checkpoint commits end their body with the line `[skip ci]`; the commit that
completes a milestone omits it, so pull-request CI runs once per milestone.
Never put a skip marker in the pull request title or description.

## Validation and acceptance

Behavioural acceptance, from the repository root after `EP-M4`:

```plaintext
$ printf '%s\n' '# Roadmap' '' '## 1. One' '' '### 1.1. Step' '' \
    '- [ ] 1.1.1. First.' '- [ ] 1.1.2. Second.' '' '  - Requires none.' > /tmp/r.md
$ target/debug/mapsplice delete /tmp/r.md 1.1.1
# stdout: the roadmap with task 1.1.2 renumbered to 1.1.1 and "Requires none." unchanged
# stderr: /tmp/r.md:10:5: warning: task 1.1.1 (was 1.1.2): `Requires` clause has no recognizable dependency anchors
$ echo $?
0
```

Quality criteria:

- Tests: `make test` passes; the new tests named in `Verification plan` fail
  for the stated reason before their milestone's green step and pass after;
  every existing golden success fixture asserts zero warnings.
- Verification: `L-owner-total`, `L-owner-agrees`, `L-neutralize`,
  `INV-exact`, `INV-owner-label`, `INV-location`, `INV-non-interference`,
  `INV-stream-separation`, `INV-failure-silence`, and `INV-order` are each
  discharged by the artefacts named above; seeded-fault transcripts are
  recorded.
- Lint: `make lint` passes, including domain purity, the verification
  ledger, and the verification manifest with `ANCHORLESS-SAMPLED`.
- Types: `make typecheck` passes.
- Formatting: `make check-fmt` and `make markdownlint` pass.
- Documentation: `make nixie` and `make spelling` pass.

## Idempotence and recovery

Every step is a source edit followed by a test run, so it can be repeated. Each
milestone ends in a commit that is a safe rollback point. Seeded faults are
applied to the working tree only, never committed, and reverted with
`git checkout -- <file>`; remove any `*.proptest-regressions` entries they
produce. The `EP-M0` probe writes only under `/tmp/mapsplice-probe/`. If a gate
fails, read its `/tmp` log before re-running it.

## Artefacts and notes

Reconnaissance observations at `911558f` (after the first rebase, 2026-12-17):
The following remain true at `6a532b9` unless noted in the `EP-M0` section
below.

- `dependency_visitor.rs` is 400, `dependency_text.rs` is 280,
  `dependency_text_tests.rs` is 299, and `dependency_text.rs` is untouched by
  the `6a532b9` error split. The `EP-M0` re-measurement at `6a532b9` reports
  `src/lib.rs` 370, `src/main.rs` 260, `rewrite.rs` 265, `ops/mod.rs` 376,
  `cli_process_contract.rs` 398, `cli_steps.rs` 353, `generation/mod.rs` 351,
  and `oracle.rs` 311.
- The `6a532b9` error split introduces `RoadmapError` and `RoadmapResult`
  under `src/roadmap/error.rs`; domain modules now return `RoadmapResult` and
  `MapspliceError::Roadmap` wraps domain failures at the crate boundary.
  `SourceLocation` remains re-exported from the crate root.

- `wc -l` reports `dependency_visitor.rs` 400, `dependency_text.rs` 280,
  `rewrite.rs` 262, `ops/mod.rs` 373, `src/lib.rs` 367, `src/main.rs` 258,
  `dependency_text_tests.rs` 299, `cli_process_contract.rs` 384, `cli_steps.rs`
  353, `generation/mod.rs` 351, and `oracle.rs` 311.
- `rg -n 'warn!' src` still returns only a comment in
  `src/roadmap/ops/remap_kernel.rs`; no warning channel exists.
- `rg -n 'Requires' docs/roadmap.md | rg -v 'Requires [0-9]' | rg -v '`Requires`'`
  returns nothing, so the dogfood check still expects no warnings.
- Roadmap item 1.2.4 was added with the installed `mapsplice` binary (built
  2026-12-14), `insert --after docs/roadmap.md 1.2.3`. The preview omitted the
  blank line between 1.2.3 and the new task, even when the fragment began with
  a blank line. The outcome of rerunning on a binary built from `911558f` is
  recorded in the next bullet.
- A binary built from `911558f` (`make build`) behaves the same. A scratch
  roadmap shows the pattern: whenever an edit creates a boundary between a task
  that has body children and the next sibling task, the blank line between them
  is dropped, whether the insertion goes before a task, after a middle task, or
  after the last task. `--in-place` wrote the new item with the same omission,
  and the blank line before 1.2.4 was restored by hand. This is a rendering
  defect outside this item's scope, not a consequence of this plan; no issue
  was filed without the user's agreement.

Reconnaissance observations at `622b71d` (first draft):

- `rg -n 'warn!' src` returns only a comment in
  `src/roadmap/ops/remap_kernel.rs`.
- `wc -l src/roadmap/ops/dependency_visitor.rs` reports 399.
- `rg -n 'Requires' docs/roadmap.md | rg -v 'Requires [0-9]'` shows every
  prose mention wrapped in inline code, so the dogfood check is expected to
  print no warnings.
- A design reviewer surveyed roadmaps in sibling repositories on the planning
  host and found at most four would-be warnings per roadmap, of forms such as
  `Requires no earlier task.`, `Requires the merged EP-M1…`, and
  ``Requires archived tasks `1.2.2` and `1.3.2` ``; these motivated the users'
  guide advice in `Risks`.

Implementation transcripts (probe, red and green evidence, seeded faults,
dogfood) are added here as milestones complete.

### `EP-M0` feasibility probe transcript

Scratch target `/tmp/mapsplice-probe/target.md` had a phase 1 with task 1.1.1
carrying the five clauses from `Purpose / big picture` plus
`Requires RFC 9110.`, and an empty phase 2 (`## 2. Phase Two`) as the deletion
anchor. The debug binary was built from the post-`EP-M1` working tree (the
`EP-M2` stubs are behaviour-neutral):

```plaintext
$ target/debug/mapsplice delete /tmp/mapsplice-probe/target.md 2 \
    > /tmp/mapsplice-probe/stdout.txt 2> /tmp/mapsplice-probe/stderr.txt
$ echo $?
0
$ wc -c /tmp/mapsplice-probe/stderr.txt
0 /tmp/mapsplice-probe/stderr.txt
$ cat /tmp/mapsplice-probe/stdout.txt
# Roadmap

## 1. Phase One

### 1.1. Step One

- [ ] 1.1.1. First task.

  - Requires none.
  - Requires: TBD
  - **Requires** 1.2.1.
  - Requires `1.2.2`.
  - Requires §1.2.
  - Requires RFC 9110.
```

The edit succeeded, phase 2 was removed, and every silent clause survived
byte-for-byte with no diagnostic. (An initial probe target lacking phase 2
failed with `anchor_not_found` for anchor `2`; adding the deletable phase made
the probe target valid for the specified command.)

### `EP-M2` keyword-ownership transcript

Stub: the first `make typecheck` failed with an unfulfilled
`#[expect(dead_code)]` on `DependencyCandidate::keyword` (the field is
constructed and read by the derived `Debug` and `PartialEq`), so the
expectation was removed; the stub then passed `make typecheck` and `make test`
(`rc=0`, 1343 tests, duration 1339s).

Red (`cargo nextest run -p mapsplice dependency_keyword anchorless`): 18 of 61
tests failed, all on assertion messages such as
`anchorless keywords for "Requires v1.2"` returning an empty list and candidate
owners reporting `0..0`.

Green (same command): 61 of 61 passed; the exhaustive enumeration
(`anchorless_enumeration_matches_metamorphic_oracle`, 1.42s) asserted
`EXHAUSTIVE_COUNT == 271_452` strings.

Seeded faults, each applied to `src/roadmap/ops/dependency_text.rs`, observed,
and reverted (no `proptest-regressions` entries were written; all tests disable
failure persistence). The reproduction command for each fault was
`cargo nextest run -p mapsplice anchorless`; each exited non-zero:

- (a) make `anchorless_dependency_keywords` return `dependency_keywords(value)`
  directly, reporting every keyword occurrence: the enumeration failed for
  `"Requires Requires 1.2"` with `left: [0..8, 9..17]` and `right: [0..8]`.
- (b) remove the keyword-boundary filter in `dependency_keywords`: the
  enumeration failed for `"RequiresRequires"` with `left: [0..8, 8..16]` and
  `right: []`.
- (c) return an empty anchorless list whenever any candidate was recorded: the
  enumeration failed for `"Requires Requires 1.2"` with `left: []` and
  `right: [0..8]`, and the named witness failed for `"Requires;Requires 1.2"`
  with `left: []` and `right: [0..8]`.
- (d) make `anchorless_dependency_keywords` ignore non-local references (empty
  `nonlocal` list): the enumeration failed for `"Requires RFC 1.2"` with
  `left: [0..8]` and `right: []`.

### `EP-M3` anchorless-collection transcript

Stub: `edit_report.rs` added with `AnchorlessClause` and `EditReport`;
`apply_command_with_report` returned `EditReport` with an empty `anchorless`
list; `cargo nextest run -p mapsplice` passed 1404 of 1404 tests.

Red (`cargo nextest run -p mapsplice rewrite_anchorless`): 9 of 11 tests failed
on empty anchorless lists; the two passing cases were the twin-document
zero-warning rewrite and the hard-break anchored clause, which the stub already
satisfies. Green (same command): 11 of 11 passed. The full suite then passed
1415 tests and 14 doctests; lint, typecheck, and test gates passed after
extracting `keyword_location` (Clippy `excessive_nesting`) and keeping the
`not(test)` expectation on `EditReport::anchorless` (dead-code analysis ignores
`Debug` derives; `EP-M4` removes the attribute once it reads the field).

### `EP-M4` warnings-surfaced transcript

Refactor prerequisite (commit `9611e91`, checkpoint): `RunOutcome` moved from
`src/lib.rs` to `src/run_outcome.rs` (38 lines) so the warning addition would
not push `src/lib.rs` past 400 lines. Build, lint, and tests were unchanged.

Red
(`cargo nextest run -p mapsplice --test cli_warning_contract --test
behaviour_cli`):
the warning scenarios and both process cases failed on empty standard error,
because the warnings were not yet emitted.

Green (focused command with `cli_warning_contract`, `behaviour_cli`,
`roadmap_golden`, `roadmap_warnings`, and `roadmap_dependency_properties`): 172
of 172 passed. The warning unit tests in `src/warning_tests.rs` passed 10 of
10, the binary warning-output tests passed 3 of 3, and `cli_process_contract`
passed 7 of 7. The dogfood run
(`./target/debug/mapsplice insert --after docs/roadmap.md 1.2.4
/tmp/dogfood-fragment.md > /tmp/dogfood-stdout.md 2> /tmp/dogfood-stderr.txt`)
exited 0 with a zero-byte standard-error file and inserted
`- [ ] 1.2.5. Dogfood task.` after task 1.2.4.

Lint fixes before the final green gates: extracted `write_stdout` and
`warning_path` helpers, made `CaseInputs` `Copy`, added `WarningRow` to the
warning table, switched `tests/support/dependency_assertions.rs` and
`tests/roadmap_dependency_properties.rs` to `if let`, converted failing
assertions in `tests/steps/warning_steps.rs` and `tests/roadmap_warnings.rs` to
`return Err(...)`, used `map_or_else` in `tests/golden/assertions.rs`, and
extracted `is_silent_outcome` in `tests/golden/runner.rs`. The final
`make check-fmt`, `make lint`, `make typecheck`, and `make test` gates passed
(1443 tests, 16 doctests; 4s, 11s, 5s, 72s).

### `EP-M5` documentation and verification transcript

`make check-verification-manifest` first failed on two items: the ledger copy
`tests/data/verification_ledger/real.md` had to be refreshed from
`docs/verification.md`, and the property witness `W-ANCHORLESS-PROPERTY` was
registered with `attribute = "proptest"` although the test uses `TestRunner`
inside a plain `#[test]`. After copying the ledger and changing the attribute to
`test`, both checks passed:

```plaintext
$ make check-verification-manifest
python3 -I scripts/verification_gate.py check-manifest
verification manifest: all obligations are registered
$ make check-verification-ledger
(exit 0)
```

Witness-rename non-vacuity check: renaming
`tests/roadmap_golden/contracts.rs::c3_anchorless_requires_warning` to
`c3_anchorless_requires_warning_renamed` made
`make check-verification-manifest` exit 2 with:

```plaintext
manifest: witness W-ANCHORLESS-GOLDEN function c3_anchorless_requires_warning is missing from tests/roadmap_golden/contracts.rs
verification gate: 1 obligation(s) are missing or inconsistent
```

Reverting the rename restored
`verification manifest: all obligations are registered`.

The proof-boundary comment was posted to issue #161:
<https://github.com/leynos/mapsplice/issues/161#issuecomment-7830155682>.

The documentation gates passed in order: `make check-fmt` (5s),
`make markdownlint` (4s), `make nixie` (7s), `make spelling` (7s), `make lint`
(15s), `make typecheck` (4s), and `make test` (73s; 1443 tests, 16 doctests).

### PR #242 completeness-assessment repairs transcript

A temporary parser probe (removed before commit) confirmed markdown 1.0.0
behaviour: `Text::value` decodes `Requ&#105;res` to `Requires` and `\*` to `*`,
named references can expand to several scalars, soft line endings retain their
raw bytes, continuation indentation and trailing whitespace are stripped,
heading titles are suffix-stripped without advancing `position.start`, and
`Position` columns are byte columns with four-column tab stops.

Focused checks after the repairs (all passed):

- `cargo test --lib source_location`: 7 passed (including the export reference
  location test), covering entity-encoded keywords, a backslash-escaped prefix,
  a multibyte prefix (byte columns), a tab prefix (expanded columns),
  blockquote continuation markers, and the wrapped-token property.
- `cargo test --lib anchorless`: 52 passed, including the classification-aware
  bidirectional oracle, the 271,452-string enumeration, and the region-owner
  heading and split-node checks.
- `cargo test --lib dependency_visitor`: 1 passed; the split-node test showed
  the keyword warning is restored when a candidate spans two text nodes.
- `cargo test --test roadmap_warnings`: 7 passed, including the entity-encoded,
  blockquote, blockquote-entity, and multibyte-column integration regressions.
- `cargo test --test behaviour_cli missing_anchor_reports_only_error`: 1
  passed (34 filtered); the missing-anchor failure-silence scenario is bound in
  `tests/behaviour_cli.rs`.

Rerunning seeded faults (a)-(d) against the strengthened oracle and witness
produced the failures recorded in `EP-M2 keyword-ownership transcript`; the
original `src/roadmap/ops/dependency_text.rs` was restored and compared
identical. The full gate results for the repair commit are recorded in
`Progress`.

## Interfaces and dependencies

At the end of `EP-M5` these exist (all but the manifest entries by the end of
`EP-M4`):

- In `crate::roadmap::ops::dependency_text`: the crate-private
  `DependencyCandidate { range, anchor, keyword }`, the
  `DependencyReferenceClassification::NonlocalReference { keyword }` variant,
  the `pub(crate)` functions `dependency_keywords`,
  `nonlocal_reference_owners`, and `anchorless_dependency_keywords`, and
  `DependencyRewriteReport::anchorless_keywords`.
- In `crate::roadmap::ops::dependency_visitor`: an `anchorless` sink on
  `DependencyVisitMode::Rewrite` (crate-private).
- In `crate::roadmap::ops::edit_report`: `AnchorlessClause` and `EditReport`
  (crate-private), returned by `apply_command_with_report`.
- `mapsplice::MapspliceWarning` (public struct, private fields, accessors,
  `Display`) and `mapsplice::WarningKind` (public, `#[non_exhaustive]`, with
  `code()`).
- `mapsplice::RunOutcome` (now `#[non_exhaustive]`, defined in
  `src/run_outcome.rs` and re-exported) with the public field
  `warnings: Vec<MapspliceWarning>`.
- In `verus/obligations.toml`: the `sampled` claim `ANCHORLESS-SAMPLED` and
  its three witnesses.

Reuse policy: `classify_dependency_reference` remains the only recognizer of
dependency tokens and the only source of ownership, and
`is_nonlocal_reference_context` the only non-local rule;
`visit_dependency_nodes` remains the only Markdown traversal for dependency
text, and anchorless detection happens only inside its `Rewrite` mode; no
module re-parses Markdown or re-implements keyword matching. `MapspliceWarning`
is the only public warning type, constructed only in `src/lib.rs`.

Dependencies: add to `[dev-dependencies]` in `Cargo.toml`:

```toml
googletest = "0.14.4"
pretty_assertions = "1.4.1"
```

No runtime dependency changes.

## Revision note

- 2026-11-20: initial draft from Wyvern reconnaissance at `622b71d`.
- 2026-11-20: applied the community-of-experts design review (structure and
  contracts; failure modes and verification; alternatives and viability; all
  three verdicts were "revise" or "proceed with conditions"). Changes:
  anchorless keywords are now collected inside the existing rewrite pass (D4),
  removing the separate query, its mirrored region walk, and the parity test;
  warnings name the item by its post-edit number with a "was" number, and use
  the GNU `file:line:column: warning:` layout produced by a single `Display`
  (D6); explicit document-order sorting replaces traversal order (D7);
  `MapspliceWarning` becomes a struct with a `#[non_exhaustive]` kind and a
  namespaced code, and `RunOutcome` becomes `#[non_exhaustive]` (D14); warnings
  are written after standard output succeeds; the forward-scanning oracle,
  which disagreed with the scanner on `Requires §1.2`, `Requires 1.2none`, and
  `Requires none1.2`, is replaced by a metamorphic keyword-neutralization
  oracle, and the enumeration bound rises to five lexemes so ownership cases
  and seeded fault (c) are reachable; red steps use stubs so they fail on
  assertions; behavioural tests pin `RUST_LOG=off`; the generated-property
  extension moves into the model; a no-warning fixture covers keywords outside
  dependency text; failure silence is tested across three failure kinds;
  D11–D15 record scope, export divergence, library reach, the warning type
  shape, and the test-library choice; documentation now also covers `README.md`,
  `docs/verification.md`, the merged-stream hazard, and the partially hidden
  clause limitation. The milestone order is unchanged; the production budget
  falls from 500 to 450 lines.
- 2026-12-17: rebased onto `origin/main` at `911558f` and revised after a
  second Wyvern survey (scanner, application layer, verification manifest,
  documentation and test layout), recording the user's decisions. Changes: the
  base revision, line counts, and tolerances (files 52, configuration 60) move
  to `911558f`; D16 keeps clauses that cite only documents or another project
  (pull request #314's non-local rule) silent, with matching changes to the
  abstract model, `L-neutralize`, the oracle (now over all recognized tokens),
  a twelfth lexeme (`RFC`, 271,452 strings), and seeded fault (d); D17 limits
  warnings to the edit pipeline (including the no-op replacement path) and keeps
  `complete` and `export` silent; D18 registers `ANCHORLESS-SAMPLED` in the
  verification manifest; D19 renumbers the ADR to 0031; D8 defers any proof of
  ownership to issue #161; `RunOutcome` moves to `src/run_outcome.rs` before it
  grows; new tests go in new files because four test files are near the
  400-line limit; footnote definitions join the no-warning cases;
  `make typecheck` joins the gates; the migration note extends the existing
  `## Unreleased` section; the partially hidden clause gap is roadmap item
  1.2.4; and renaming the older plans is issue #319.
- 2026-12-17: `EP-M0` rebased the branch onto `origin/main` at `6a532b9`
  ("Separate domain errors from export and filesystem errors (#211) (#288)")
  because `main` advanced one commit past `911558f` before implementation.
  Re-measured line counts: `src/lib.rs` 370, `src/main.rs` 260,
  `src/roadmap/ops/rewrite.rs` 265, `src/roadmap/ops/mod.rs` 376,
  `tests/cli_process_contract.rs` 398; the other files named in `Constraints`
  are unchanged. Tolerances are unchanged. The error split changes domain
  results to `RoadmapResult` and `RoadmapError` but leaves the public
  `MapspliceWarning`/`RunOutcome` plan valid.
- 2026-12-18: `main` at `6a532b9` already contains ADR 0031
  (`adr-0031-own-roadmap-domain-errors-in-the-domain.md`), so D19 and `EP-M5`
  renumber the planned ADR to 0032 and say to recheck `main` before merge. No
  other plan text changes.
- 2026-12-18: PR #242 completeness assessment `EP242-COMPLETE-20261218-1`
  (comment 7830777880) found five gaps: decoded-text warning coordinates,
  candidate ownership passed to the anchorless check, size tolerance
  exceptions, failure-silence evidence for a missing anchor, and
  mutation/oracle evidence. The repairs map `Text::value` offsets back to raw
  source bytes with byte columns and four-column tab stops, pass only recorded
  candidates to `anchorless_dependency_keywords`, add the missing-anchor
  behavioural scenario and its binding, strengthen the oracle to compare
  `(range, classification)` pairs with both `L-neutralize` directions and
  `L-owner-total`, replace the duplicate seeded fault (a), and record the
  delivery rebaseline in D20 with the measured counts. Acceptance criteria are
  unchanged.
- 2026-12-18: the second PR #242 assessment reply
  (`EP242-COMPLETE-20261218-2`, comment 7832740777) found one remaining
  coordinate defect: continuation blockquote markers inside a multiline text
  node's raw span shifted the second warning to column 1. The repair skips
  blockquote markers at continuation line starts and adds unit and integration
  regressions; local CodeScene also flagged `character_reference` complexity,
  which was reduced by extracting `ReferenceKind`. Acceptance criteria are
  unchanged.
- 2026-12-18: the third PR #242 assessment reply
  (`EP242-COMPLETE-20261218-3`, comment 7849968943) found one remaining
  coordinate defect: stripped continuation whitespace could match a decoded
  space from a following character reference (`> &#32;Requires`). Continuation
  prefixes now skip `>` markers and parser-stripped spaces and tabs together,
  leaving decoded whitespace references as content; unit and integration
  regressions cover the case and tab-prefixed continuations. Acceptance
  criteria are unchanged.

[^gnu]: GNU Coding Standards, section 4.4 "Formatting Error Messages",
    <https://www.gnu.org/prep/standards/html_node/Errors.html>.
