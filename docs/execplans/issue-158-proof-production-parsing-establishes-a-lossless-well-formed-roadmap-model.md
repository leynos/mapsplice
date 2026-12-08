# Proof: production parsing establishes a lossless, well-formed roadmap model

This ExecPlan is a living document. Keep `Progress`, `Surprises & discoveries`,
`Decision log`, and `Outcomes & retrospective` up to date as work proceeds.

Status: ACTIVE

## Purpose

Issue [#158](https://github.com/leynos/mapsplice/issues/158) requires the
production parsing path, not a proof-only model of it, to establish that a
successfully constructed roadmap is well formed, lossless, and fail-closed. The
work adds shared executable kernels that both the compiled product and Verus
prove, then routes `parse_roadmap`, `parse_fragment`, anchor parsing, task/list
classification, child partitioning and admission checks through those kernels.

A reader can observe success by running `make test` (anchor, parser, CLI and
golden suites), `make verus` (the shared kernels verify), and
`make verus-selftest` (the false proof is rejected). The mixed
body-bullet/addendum shape from
[#149](https://github.com/leynos/mapsplice/issues/149) must remain a regression
witness.

## Context and orientation

The production boundary named by the issue is:

- `src/roadmap/parse/mod.rs` — `parse_roadmap`, `parse_task_list`,
  `split_numbered_prefix`, paragraph extraction.
- `src/roadmap/anchor.rs` — `parse_anchor`, `parse_component`, typed number
  constructors.
- `src/roadmap/model.rs` — `RoadmapDocument`, `TaskEntry`, `TaskChild`,
  `MarkdownNodes`, `ItemIdentity`.
- `src/roadmap/parse/task_item.rs`, `nested_task_list.rs`, `task_children.rs`,
  `sub_task_body.rs`, `fragment.rs`, `document.rs`, `checklist.rs` — the
  recognition and partitioning decisions.
- `src/roadmap/ops/rewrite.rs`, `renumber_plan.rs`, `model_renumber_plan.rs` —
  renumbering, duplicate mapping, identity lifetime.

The existing sharing convention is
`docs/adrs/adr-0003-shared-verified-kernels.md`: a `.macro.rs` file emits one
whole function per build mode through `verified_function!`. `src/` includes it
and expands `exec`; `verus/lib.rs` includes the same file and expands
`verified`. See `src/roadmap/source_span_kernel.macro.rs` for the pattern and
`verus/source_span_proofs.rs` for the proof style.

Prerequisites, checked before implementation:

- #156 is closed. `src/roadmap/source_span_types.macro.rs` declares domain-owned
  `ByteSpan`/`SpanError`; `src/roadmap/source_span_kernel.macro.rs` holds the
  shared CR/LF scan with verified loops and caller preconditions;
  `source_preservation.rs` calls only its total entry points; the failing
  shared-body mutation is documented in `docs/verification.md` and enforced by
  `scripts/check-source-span-mutation.sh`.
- #157 is still open. Its baseline machinery is present: the ledger symbol
  check (`scripts/check-verification-ledger.sh`), the false-proof self-test
  (`verus/smoke.rs`), the mutation control, and the harness contract tests in
  `tests/verus_harness/`. The fuller obligation manifest and missing-claim
  checks are extended here where this issue needs them, per Task 5 of the issue
  plan; #157 itself remains the owner of the general gate programme.

The external Markdown parser is `markdown = 1.0.0`. Only its documented API is
trusted: `to_mdast`, `ParseOptions::gfm`, `mdast` node variants, `Position`
offsets, `checked` state and `Text::value`. The release's own offset and
decoding semantics are pinned by `tests/markdown_contract.rs` rather than
assumed.

## Constraints

- The shipped product and the prover consume one executable implementation.
  Proof annotations are emitted only by the `verified` macro arm.
- No `assume`, admitted lemma or `external_body` may assert a property this
  issue claims. The external parser and the mdast-to-event adapter may remain
  explicit trust boundaries, recorded as such.
- Domain code stays free of filesystem, process, environment and telemetry
  dependencies (`make check-domain-purity`).
- Every file stays below 400 lines; Markdown prose wraps at 80 columns.
- Production remains independent of `verus/`; the proof reaches into `src/`.
- Every commit passes the repository gates before it is made.

## Tolerances (exception triggers)

- If a shared kernel cannot be expressed with the existing
  `verified_function!` slots, stop and record the extension in the Decision log
  before changing the macro.
- If a proof obligation requires more than roughly three new proof lemmas, stop
  and reassess whether the kernel boundary is wrong.
- If a behaviour change is not covered by an existing documented contract, stop
  and update the users' guide and design document first.
- ExecPlan files do not count towards any size budget.

## Risks

- **Proof cost of string arithmetic.** The anchor kernel must prove digit
  accumulation cannot overflow and that parse-of-print recovers the same
  values. Mitigation: keep the executable a byte scan over `&[u8]`, state a
  recursive spec over `Seq<u8>`, and prove the loop invariant against it.
- **mdast coupling.** Recognition and partitioning consume mdast. Mitigation:
  introduce a domain-owned `BlockEvent` sequence that the real adapter
  constructs, and keep the adapter relation explicitly conditional/open in the
  ledger.
- **#149 regression.** The mixed body/addendum shape is currently covered by
  parser tests. Mitigation: add the golden fixture before changing the
  classifier and keep it green.
- **Identity lifetime.** Renumbering currently overwrites duplicate mappings
  silently. Mitigation: make `record_mapping` fallible, rebase identities after
  a successful commit, and test repeated in-memory edits.
- **Public API change.** Removing the redundant `TaskEntry.body` changes the
  public surface. Mitigation: use `body_children_mut()`/`children()`
  internally, update docs, and check the UI contract tests.

## Conformance basis

Issue #158 and its parent
[#155](https://github.com/leynos/mapsplice/issues/155); prerequisites #156
(closed) and #157 (gate programme). Normative grammar: `docs/users-guide.md`.
Fidelity guarantees F1–F5 and contracts C1–C6: `docs/mapsplice-design.md`.
Sharing decision: `docs/adrs/adr-0003-shared-verified-kernels.md`. Evidence
policy: `docs/verification.md`.

## Verification plan

Obligations, witnesses and methods:

- `LEM-ANCHOR-PARSE-PRINT` — anchor kernel (Verus, unconditional over bytes);
  witnesses for every level, noncanonical spellings, overflow and empty
  components; mutation in the shared body must fail the intended `ensures`.
- `LEM-PARSE-ESTABLISHES-WF` — admission kernel plus adapter relation
  (conditional on the mdast-to-event relation); witnesses for parentage,
  uniqueness and source namespaces; duplicate-identity mutation.
- `LEM-CHILD-PARTITION-CONSERVES` — partition kernel (unconditional over the
  event sequence); witnesses for empty/body-only/sub-task-only/mixed and
  several-list shapes; dropped-child mutation.
- `LEM-PARSE-PRESERVES-PAYLOAD` — classifier kernel plus partition reward
  (unconditional over source bytes and events); Unicode, escaped/entity-encoded
  literal prefixes, code and prose witnesses.
- `LEM-PARSE-FAILS-CLOSED` — classifier/admission completeness against the
  grammar, plus tests for mixed step-level lists and malformed items.

Each claim is registered in the ledger with its executable definition,
production callers, proof entry point, input domain, trust dependencies,
witnesses, negative controls and result class. Runtime tests remain; proofs
complement, not replace, them.

## Milestones

1. **M1 — grammar, external boundary and proof scaffolding.** Users' guide and
   design wording; `tests/markdown_contract.rs`; `markdown = "=1.0.0"`;
   `verus/roadmap_specs.rs` with `WellFormed*`/grammar specs.
2. **M2 — anchor kernel.** Shared byte parser/renderer/prefix split; production
   routing; `LEM-ANCHOR-PARSE-PRINT`.
3. **M3 — block events, classification and partition.** Real adapter events;
   per-item classification; ordered partition; `#149` golden fixture; remove
   `TaskEntry.body`; conservation and payload lemmas.
4. **M4 — admission and identity.** Parent/ordinal/uniqueness kernel;
   `record_mapping` returns `Result`; validation at parse/command/pre-commit
   boundaries; identity rebasing; repeated-edit test.
5. **M5 — evidence.** Witnesses, mutation controls, ledger rows, docs.

## Progress

- [x] 2026-12-08: Branch renamed and pushed; Lody session linked on issue.
- [x] 2026-12-08: Prerequisites #156/#157 inspected; baseline verifier green
  (24 verified, 0 errors).
- [x] 2026-12-08: M1 — grammar sections in the users' guide and design,
  `tests/markdown_contract.rs`, `markdown = "=1.0.0"`.
- [x] 2026-12-08: M2 parse half — `anchor_kernel` shared by product and proof;
  `parse_anchor_range` proved against the recursive grammar (46 verified).
- [ ] M2 print half — the renderer's value relation is an Open ledger row,
  witnessed by `kernel_rendering_matches_the_standard_library`.
- [x] 2026-12-08: M3 — `BlockEvent` adapter, per-item classification,
  fail-closed homogeneous lists, ordered child partition with conservation
  witnesses, and `TaskEntry.body` removed.
- [x] 2026-12-08: M4 — model validation at parse/command/pre-commit/render,
  duplicate identity rejection in `record_mapping`, repeated-edit test. The
  identity rebase already existed in `model_reanchor.rs`.
- [x] 2026-12-08: M5 partial — classification, partition, admission and model
  rows registered as Conditional/Open; two anchor body mutations run and
  recorded (leading-zero and overflow-wrap, both rejected at the grammar
  invariant).
- [x] 2026-12-08: Draft PR https://github.com/leynos/mapsplice/pull/286
  opened; CI in progress.
- [ ] Final gates, CodeRabbit and merge.
- [x] 2026-12-08: M3 — `BlockEvent` adapter, per-item classification,
  fail-closed homogeneous lists, ordered child partition with conservation
  witnesses, and `TaskEntry.body` removed.
- [x] 2026-12-08: M4 — model validation at parse/command/pre-commit/render,
  duplicate identity rejection in `record_mapping`, repeated-edit test. The
  identity rebase already existed in `model_reanchor.rs`.
- [x] 2026-12-08: M5 partial — classification, partition, admission and model
  rows registered as Conditional/Open; two anchor body mutations run and
  recorded (leading-zero and overflow-wrap, both rejected at the grammar
  invariant).
- [x] 2026-12-08: Draft PR https://github.com/leynos/mapsplice/pull/286
  opened; CI in progress.
- [ ] Final gates, CodeRabbit and merge.

## Surprises & discoveries

- The pinned Verus release reports 24 verified items on the baseline, and the
  only diagnostic is a trigger note on the existing source-span invariant.
- `TaskEntry` already carries an ordered `children` vector alongside `body`;
  `body` is drained into `TaskChild::Body` during parsing, so the duplicate
  field is redundant but still public.
- The pinned Verus interpreter panics on an array view derived from a mutable
  reference after a whole-array assignment. The renderer therefore proves only
  its structural bounds; its decimal-value relation is witnessed by a property
  test and recorded as Open rather than forced through the failing path.
- Identity rebasing after a committed edit was already implemented by
  `reanchor_identities`; this issue adds the pre-commit validation and the
  duplicate-mapping rejection that protect it.
- `c4_addendum_body_bullet_renumber` already pins the `#149` mixed
  body/addendum shape end to end, so the new classifier is guarded by an
  existing golden fixture rather than a duplicate one.
- Markdown 1.0.0 reports byte offsets and byte columns. A multibyte character
  shifts every later offset, and escaped or entity-encoded prefixes decode in
  `Text::value` while the source span keeps the escape bytes. Source-byte
  recognition is therefore necessary, not cosmetic.

## Decision log

- 2026-12-08: Proceed with #157 open. Its baseline gates exist and this issue
  extends them; stopping would block the requested work without removing a
  missing capability. Recorded in Conformance basis.
- 2026-12-08: Keep the external `markdown` parser as an explicit trust boundary
  with contract tests; do not claim an unbounded proof of it.
- 2026-12-08: Keep the renderer in production and prove its structural bounds;
  record the decimal-value relation as Open with a property-test witness. The
  parser half of LEM-ANCHOR-PARSE-PRINT is unconditional; the print half stays
  conditional until the value relation is proved.

## Outcomes & retrospective

The production anchor decision now runs through a shared kernel whose parser
half is proved against a recursive grammar. Source-byte recognition, per-item
classification, fail-closed homogeneous lists, ordered child partitioning,
model-boundary validation and duplicate-identity rejection are implemented and
covered by unit, golden, property and integration tests. The renderer's
decimal-value relation and the mdast adapter relation remain explicit
Conditional/Open ledger rows, so the print half of LEM-ANCHOR-PARSE-PRINT is
not claimed as proved.

## Revision note

- 2026-12-08: Initial plan from the issue's coding plan; prerequisites recorded.
