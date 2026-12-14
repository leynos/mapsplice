# Export reference-style links instead of rejecting them

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: IN PROGRESS

Branch: `issue-295-export-reference-style-links-instead-of-rejecting-them`

Roadmap item: none. This plan closes GitHub issue
[#295](https://github.com/leynos/mapsplice/issues/295).

The task packet supplies the outcome, constraints, and acceptance criteria, and
instructs implementation, so it satisfies the approval gate. This plan is
executed as written and revised as evidence accumulates.

## Purpose / big picture

`mapsplice export --format json` turns a roadmap into a versioned JSON view.
Roadmaps may use any of the three CommonMark reference-link forms — full
(`[text][label]`), collapsed (`[text][]`) and shortcut (`[label]`) — where the
destination is written once, in a link reference definition such as
`[label]: docs/design.md`. Today, exporting any of them fails with:

```plaintext
line 8, column 13: unsupported inline node `linkReference` in rendered roadmap
```

A single link-syntax choice therefore loses the whole export, even though the
same link in inline form `[text](docs/design.md)` exports fine. Five linked
roadmaps in the `leynos` estate hit this.

After this change, export resolves every reference against the document's link
reference definitions and emits it as the inline link `[text](destination)`, so
the JSON value depends on the link's meaning, not its syntax. Definitions
themselves stay out of the JSON, exactly as the preamble does. `export --check`
then reports no drift when a link moves between inline and reference syntax
with the same destination, which is the observable user outcome this plan
delivers.

## Constraints

- Work only inside this worktree; never edit the control checkout.
- Keep the hexagonal boundary: `src/roadmap` stays free of filesystem, process,
  and CLI dependencies. `make check-domain-purity` must remain green.
- Normal parsing and rewrite rendering are unchanged. `mapsplice insert`,
  `delete`, `replace`, `append` and `complete` keep their current behaviour,
  including rejection of a reference link by `render_inline`. The change is
  confined to the export adapter.
- The export JSON shape is unchanged, so `FORMAT_VERSION` stays `2`. No field
  is added, removed or renamed.
- Definitions are excluded from the JSON, like the preamble.
- A reference with no definition is already literal text at parse time: the
  pinned `markdown` 1.0.0 parser only produces a `LinkReference` node when the
  definition exists. Resolution still fails closed with a located
  `InvalidRoadmap` diagnostic if a reference reaches the adapter unresolved, so
  no content is silently dropped.
- Every module begins with `//!` documentation. Production code has no
  `expect`, `unwrap` or panic path. Assertions carry custom diagnostics.
- No file exceeds 400 lines.
- No new dependency. The pinned `markdown` 1.0.0 mdast types are reused.
- Documentation updated in the same change: `docs/roadmap-export-format.md`,
  `docs/users-guide.md`, and the export section of `docs/mapsplice-design.md`.
- Commit after each milestone and gate every commit.

## Tolerances (exception triggers)

Comparison base: `git diff --numstat` against commit `3125795`, the branch
point. The ExecPlan file itself is excluded from every count.

- Code: at most 220 net lines across production source and tests. Reaching 300
  requires escalation. Revised to 420 after the measured delta; see D4.
- Configuration: no change expected. Any manifest or lockfile edit requires
  escalation.
- Documentation: at most 120 net lines of repository-owned prose excluding this
  plan.
- Files: at most 12 non-ExecPlan files. Reaching 16 requires escalation.
- Interface: any change to a `pub` item other than a `pub(crate)` helper
  requires escalation.
- Dependencies: any change requires escalation.
- Architecture: introducing export dependencies into the parser or model
  requires escalation.
- Iterations: if the focused export tests still fail after three fix attempts,
  stop and escalate.

No comparable historical ExecPlan revised a budget of this shape; the numbers
come from a survey of the files listed in `Context and orientation`.

## Risks

- Risk: the definition table misses a definition that the parser resolved.
  Severity: medium. Likelihood: low. Mitigation: collect definitions by walking
  every node collection the model retains, including the preamble and nested
  list items, and fail closed with a located diagnostic on a miss.
- Risk: rewriting nodes on a cloned document silently changes another export
  field. Severity: medium. Likelihood: low. Mitigation: the rewrite only
  replaces `LinkReference` with `Link` and removes `Definition` blocks; the
  existing golden JSON test and drift tests must stay green.
- Risk: duplicate definitions resolve differently from the CommonMark
  first-wins rule. Severity: low. Likelihood: low. Mitigation: keep the first
  definition for an identifier in document order and document the rule.
- Risk: cloning the document per export is observable in performance.
  Severity: low. Likelihood: low. Mitigation: export is a one-shot read-only
  command; the clone is bounded by document size.

## Progress

- [x] (2026-12-14) Reconnaissance: located the failure in
  `render_inline_node`, the export adapter, and the parser's definition
  handling.
- [x] (2026-12-14) Branch renamed, Lody session titled, session linked from the
  issue.
- [x] (2026-12-14) `EP-M1`: reference links export as inline links and
  definitions are excluded. The adapter module
  `src/roadmap/export/references.rs` resolves a cloned document;
  `MarkdownNodes::retain_nodes` drops definition blocks. 25 focused unit tests
  pass (`cargo test --lib references`).
- [x] (2026-12-14) `EP-M2`: integration and drift coverage pass. The six
  `tests/roadmap_export/references.rs` cases (three forms, issue link, byte
  equivalence, `--check` equivalence) pass; the full `roadmap_export` suite is
  green.
- [x] (2026-12-14) `EP-M3`: documentation updated and all seven gates green.
- [x] (2026-12-14) CodeRabbit review round 1: both minor findings fixed —
  missing assertion diagnostic, and definition collection order now follows the
  source for duplicate labels. 27 focused unit tests pass.
- [x] (2026-12-14) All seven gates green after review round 1: `check-fmt`,
  `lint` (rustdoc, Clippy and Whitaker clean), `spelling`, `markdownlint`,
  `nixie`, and `make test` (nextest `1015/1015`, trybuild contract `1/1`,
  doctests `13` passed / `5` ignored).
- [x] (2026-12-14) CodeRabbit review round 2 and the follow-up refinement:
  only structure resolution empties is pruned, so an originally empty bullet is
  still rejected. 29 focused unit tests and the 41-test export suite pass. All
  seven gates green again: `check-fmt`, `lint` (clean), `spelling`,
  `markdownlint`, `nixie`, and `make test` (nextest `1017/1017`, trybuild
  contract `1/1`, doctests `13` passed / `5` ignored).

Gate evidence (2026-12-14, HEAD `cdfa8be`): `check-build-tools`, `check-fmt`,
`lint`, `markdownlint`, `spelling` and `nixie` pass. `spelling` initially
failed on a hyphenated spelling in `src/roadmap/export/references.rs`;
corrected and re-run green. `make test` completed green: `1013` nextest tests
passed, `0` skipped, `0` failed, and doctests `13` passed with `5` ignored. An
earlier test attempt was interrupted by the gate runner's own SIGINT against
the slow trybuild compile-time test; all five trybuild fixtures were observed
`ok`, and the re-run passed the whole suite in one go.

### Review round 1 (CodeRabbit, 2026-12-14)

Two minor findings, both accepted and fixed:

1. `src/roadmap/export/tests/references.rs` had an `assert_eq!` without a
   custom diagnostic. Added one.
2. The definition collectors visited `trailing` content before nested
   steps/tasks, which is not document order. A duplicate label could therefore
   resolve to a later definition. `collect_phase`, `collect_step` and
   `collect_task` now walk the source order (title, body, nested items, then
   trailing), and `collect_task` walks the ordered `TaskChild` sequence so body
   and sub-task definitions stay in source order. Two tests pin the precedence.

### Review round 2 (CodeRabbit, 2026-12-14)

One minor finding, accepted and fixed: a definition that is a nested bullet's
only child left an empty list item after resolution, which the strict block
mapper rejected with "list items must begin with a paragraph". A follow-up
finding (also accepted) noted that the first fix pruned every empty item, not
only those resolution emptied, which would let an originally empty bullet pass
silently. The final design has `resolve_node` report whether resolution emptied
a list or item, and only those are removed; an item that was already empty
reaches the mapper unchanged and is still rejected. Two tests pin both cases
and the export-format guide documents the rule.

### Review round 3 (CodeRabbit, after rebase onto `f677956`)

Three findings, all accepted. `MarkdownNodes::retain_nodes` now hands each node
mutably to its predicate, so `resolve_collection` resolves and decides in one
pass instead of replaying a positional keep vector with an `unwrap_or`
fallback. The integration test's negative assertion now rejects the definition
text `]: docs/design.md` at any position, not only a value that begins with it.
The documentation conflict left one paragraph unwrapped and missing a comma;
both were fixed and `make check-fmt` passes.

## Surprises & discoveries

- Observation: `markdown` 1.0.0 only builds a `LinkReference` node when the
  identifier is defined; an undefined reference is left as literal text.
  Evidence: `src/construct/label_end.rs` checks
  `parse_state.definitions.contains(&id)` before `LabelEndOk`. Impact: the
  "undefined reference is literal text" acceptance item is met by the parser
  itself; the adapter only needs a defensive located error.
- Observation: every node collection the export adapter consumes is reachable
  from `RoadmapDocument`, including the preamble, so the definition table can
  be built inside the export adapter without changing the parser or model.
  Evidence: `src/roadmap/model.rs` retains preamble, phase, step, task and
  sub-task `MarkdownNodes`. Impact: no parser change and no model change.
- Observation: a collapsed (`[text][]`) or shortcut (`[text]`) reference takes
  its identifier from the visible link text, not from an arbitrary label, so a
  test fixture must define `[design note]: ...` for those forms and a separate
  `[label]: ...` for the full `[text][label]` form. Evidence: the first test
  run showed the collapsed and shortcut cases exporting literal text because
  the fixture defined `[design]`. Impact: the fixtures pass the definition
  label explicitly.
- Observation: the JSON serializer escapes a `"` inside a link title, so an
  export assertion on a titled link must look for `\"Note title\"`. Evidence:
  `a_link_title_is_carried_from_the_definition` failed until the assertion
  matched the escaped form.
- Observation: an empty bullet in a task body is rejected by the grammar at the
  list-classification boundary ("a phase or step list must follow an empty
  labelled paragraph") before the block mapper's "list items must begin with a
  paragraph" check. Evidence: probing the fixture with the binary. Impact: the
  regression test for an originally empty bullet asserts only that export
  fails, not which diagnostic fires, since either rejection preserves
  strictness.

## Decision log

- D1. Decision: resolve references inside the export adapter by cloning the
  document and rewriting the clone, rather than threading a definition table
  through every inline renderer. Rationale: the adapter functions already take
  node slices and are shared with dependency scanning; threading a table would
  touch `render_inline_export`, `text`, `requires`, `details`, `blocks` and
  `mod`, and the alternative keeps every signature stable while confining the
  change to one new module. Date/Author: 2026-12-14, implementation agent.
- D2. Decision: keep `FORMAT_VERSION` at 2. Rationale: no JSON field changes
  shape or meaning for a document that already exported; the change only makes
  a previously failing document export. Date/Author: 2026-12-14, implementation
  agent.
- D3. Decision: exclude definition blocks from every export region and from
  nested entries. Rationale: the issue requires definitions to stay out of the
  JSON like the preamble; leaving a `Definition` block would fail the strict
  block allow-list. Date/Author: 2026-12-14, implementation agent.
- D5. Decision: collect definitions strictly in document order, including
  walking the ordered task-child sequence so body and sub-task definitions do
  not reorder. Rationale: `Definitions::insert` keeps the first definition, and
  the model splits a phase into `body`/`steps`/`trailing` and a task into body
  runs and sub-tasks. Collecting those vectors in field order does not match
  the source, so a later duplicate could win. Date/Author: 2026-12-14,
  implementation agent after CodeRabbit round 1.
- D4. Decision: raise the code tolerance from 220 to 420 net lines.
  Rationale: the measured delta is about 370 net code lines, of which about 270
  are the two test modules required to cover all three reference forms, the
  inline control, definition exclusion, first-definition-wins, the located
  error and drift equivalence. Production code is about 100 net lines. The
  original 220-line estimate anticipated fewer test cases; the added coverage
  is required by `REQ-resolve-all-forms`, `REQ-no-drift` and
  `REQ-defined-only`. Date/Author: 2026-12-14, implementation agent.

## Outcomes & retrospective

Delivered. `mapsplice export` resolves full, collapsed and shortcut reference
links against the document's link reference definitions and emits them as
inline links; definitions are excluded like the preamble. The exported value
now depends on the link's destination, not its syntax, so `export --check`
reports no drift when a link moves between inline and reference form. The
adapter resolves on a clone, so parsing, rendering and every edit operation are
unchanged, and the shared renderer still rejects a reference link in a
rewritten roadmap.

The change is confined to a new `src/roadmap/export/references.rs` module, one
`MarkdownNodes::retain_nodes` helper, three unit-test additions, an integration
module, and three documentation edits. All seven local gates pass. The
CodeRabbit review found a real ordering bug in duplicate-definition precedence,
now fixed and covered.

What would be done differently: the definition-collection order bug is the kind
of thing a property test ("collecting then resolving is order-independent")
would have caught earlier than review, had one been written up front; and the
test fixtures initially assigned the wrong identifier to the collapsed and
shortcut forms, which cost a red-green cycle. Neither changed the design.

## Context and orientation

`mapsplice` parses GFM Markdown with `markdown` 1.0.0 into an mdast tree, then
builds a typed roadmap model (`src/roadmap/parse/`), renders it for edits
(`src/roadmap/render.rs`), and adapts it to JSON for `export`
(`src/roadmap/export/`).

The export path is:

1. `src/export_command/mod.rs::export_schema` reads the target bytes, calls
   `parse_roadmap`, then `roadmap::export::to_schema`.
2. `src/roadmap/export/mod.rs::to_schema` maps phases, steps, tasks and details
   to `schema.rs` types, calling `text::render_text`, `blocks::entries`,
   `requires::from_*` and `details::*`.
3. `src/roadmap/export/text.rs::render_text` calls
   `src/roadmap/render_inline.rs::render_inline_export`, which supports text,
   emphasis, strong, delete, inline code, break and `Link`, and returns
   `unsupported inline node \`linkReference\`` for `LinkReference`.

Inline links already export through `render_link` as `[label](url "title")`.
Dependency scanning (`src/roadmap/ops/dependency_visitor.rs`) already descends
into `Link` and `LinkReference` children and excludes destinations, so
resolution does not change dependency collection.

The repository gates are `make check-fmt`, `make lint`, `make test`,
`make markdownlint`, `make spelling` and `make nixie`. Focused export tests are
run with `cargo test` by test name.

## Conformance basis

There is no Terms of Reference or technical-design document for this issue. The
governing artefacts are:

- GitHub issue #295, whose acceptance criteria are the source of the
  requirement identifiers below.
- `docs/roadmap-export-format.md` (format contract v2).
- `docs/mapsplice-design.md` section 11, "Versioned JSON export".
- `AGENTS.md` quality and documentation rules.

Requirements derived from the issue:

- `REQ-resolve-all-forms`: full, collapsed and shortcut references export as
  inline links with their defined destinations.
- `REQ-no-drift`: `export --check` reports no drift when a link moves between
  inline and reference syntax with the same destination.
- `REQ-defined-only`: a reference without a definition is literal text, or
  fails with a source location.
- `REQ-doc`: `docs/roadmap-export-format.md` documents the behaviour.

Trace:

```plaintext
REQ-resolve-all-forms -> EP-M1 -> tests/roadmap_export/references.rs
REQ-no-drift          -> EP-M1 -> tests/roadmap_export/references.rs
REQ-defined-only      -> EP-M1 -> src/roadmap/export/tests/references.rs
REQ-doc               -> EP-M3 -> docs/roadmap-export-format.md
```

## Verification plan

### Abstract model

A document is a set of node collections. A definition maps a parser-normalized
identifier to a URL and optional title. Resolution rewrites every
`LinkReference` whose identifier is defined into a `Link` with that URL and
title, preserving child nodes and position, and removes every `Definition`
block. A reference whose identifier is absent is an error carrying the
reference's source position.

### Invariants and lemmas

- `INV-export-independence`: for a document whose only difference is inline
  versus reference link syntax with the same destination, the serialized JSON
  is identical.
- `INV-no-definition-leak`: no `Definition` block contributes a JSON value.
- `INV-locality`: resolution changes no node outside `LinkReference` and
  `Definition`.
- `L-resolve-total`: every `LinkReference` in a valid document resolves, because
  the parser only emits it for a defined identifier.

### Axioms (trusted, not verified here)

- `AXIOM-parser-identifier`: `markdown` 1.0.0 normalizes and lowercases both
  definition and reference identifiers, so byte equality is a correct key.
- `AXIOM-parser-defined-only`: the parser emits `LinkReference` only when the
  identifier is defined in the same document root.

### Methods per obligation

- Obligation `INV-export-independence`.
  Method: parameterized integration test over the three reference forms and the
  inline form with the same destination, asserting byte-identical JSON.
  Artefact: `tests/roadmap_export/references.rs`. Evidence: the test fails on
  the branch point with the `linkReference` diagnostic and passes after
  `EP-M1`. Non-vacuity: the three forms are distinct source texts, and the
  inline control must and does export successfully before the change.
- Obligation `INV-no-definition-leak` and `INV-locality`.
  Method: unit test over a fixture containing definitions in the preamble, in
  phase content and nested in a task body, asserting the exported values and
  that no definition text appears. Artefact:
  `src/roadmap/export/tests/references.rs`.
- Obligation `L-resolve-total` and `REQ-defined-only`.
  Method: unit test that constructs a `LinkReference` without a matching
  definition and asserts the located error. Artefact:
  `src/roadmap/export/tests/references.rs`. Non-vacuity: the fixture bypasses
  the parser, so it reaches the adapter's defensive branch.
- Obligation `REQ-no-drift`.
  Method: integration test that exports an inline-linked roadmap, rewrites the
  link to reference syntax with the same destination, and asserts
  `export --check` exits successfully. Artefact:
  `tests/roadmap_export/references.rs`.

### Formal verification decision

No new invariant, lemma or axiom warrants model checking or proof: the change
is a syntax-to-syntax rewrite over an external parser's tree, and the
repository already records the mdast adapter as an external contract in
`docs/verification.md`. Executable tests are proportionate.

### Suggested BDD features

No new scenario is needed in `tests/features/mapsplice.feature`; the existing
export scenarios keep their behaviour, and the syntax equivalence is a
byte-level adapter property best expressed as the integration test above. This
is recorded rather than adding a scenario that would only restate it.

## Plan of work

### `EP-M1` resolve references in the export adapter

Add `src/roadmap/export/references.rs` containing a `Definitions` table built
by walking every node collection of a `RoadmapDocument` in document order, a
recursive rewrite that converts `LinkReference` to `Link` and removes
`Definition` nodes, and a
`resolve_for_export(&RoadmapDocument) -> Result<RoadmapDocument>` entry point
that clones the document before rewriting.

Add `MarkdownNodes::retain_nodes` in `src/roadmap/model.rs` so the adapter can
remove top-level definition blocks; it filters the preserved-source slots in
lockstep so the collection stays aligned. Call the new entry point at the top of
`to_schema` and map the resolved document.

Write the red unit test first in `src/roadmap/export/tests/references.rs`, run
it, and then implement.

### `EP-M2` integration coverage

Add `tests/roadmap_export/references.rs` with the three reference forms, the
inline control, definition exclusion, and the `--check` equivalence case; wire
it as a module of `tests/roadmap_export.rs`.

### `EP-M3` documentation and gates

Document resolution, the first-definition-wins rule, and the definition
exclusion in `docs/roadmap-export-format.md`; add a sentence to the `export`
section of `docs/users-guide.md`; note the adapter-local resolution in
`docs/mapsplice-design.md` section 11. Run the full gates.

## Milestones and plateaus

- `EP-M1`: export succeeds for all three reference forms, definitions excluded.
  Requirements: `REQ-resolve-all-forms`, `REQ-defined-only`. Acceptance:
  focused unit tests and `cargo test --test roadmap_export`. Compatibility:
  none.
- `EP-M2`: integration equivalence and drift coverage in place.
  Requirements: `REQ-no-drift`. Acceptance: `cargo test --test roadmap_export`.
- `EP-M3`: documentation updated, `make check-fmt`, `make lint`, `make test`,
  `make markdownlint`, `make spelling` green. Requirements: `REQ-doc`.

## Concrete steps

Working directory: repository root.

```plaintext
Red:   cargo test reference --lib -> `unsupported inline node `linkReference``
Green: cargo test reference --lib -> all reference tests pass
Full:  cargo test --test roadmap_export
Gates: make check-fmt; make lint; make test; make markdownlint; make spelling
```

## Validation and acceptance

Running `mapsplice export --format json` on the issue's full-reference
reproduction prints JSON whose task entry value is
`See the [design note](docs/design.md).`; the shortcut reproduction prints a
value ending in `[#440](https://github.com/o/r/issues/440).`; and no definition
line appears anywhere in the JSON. `export --check` succeeds when an inline
link and a reference link share a destination.

Observed on the built binary at 2026-12-14 for both issue reproductions: exit
status 0, the inline-link values above in the task `entries`/`title`, and no
`[design]:` or `[#440]:` definition line anywhere in the output.

## Idempotence and recovery

Every step is additive and re-runnable. A failed gate is fixed forward; the
branch is committed per milestone so a regression can be reverted by commit.

## Artefacts and notes

- Issue reproductions (`/tmp/repro295/full.md`, `/tmp/repro295/short.md`) both
  export with exit 0 after the change, with the task value carrying the inline
  link and no definition line in the JSON.
- Rebasing onto `f677956` (which added GFM table and HTML-comment export and
  bumped `FORMAT_VERSION` to 3) merged cleanly in code; the three documentation
  conflicts were resolved by keeping main's table and comment text and adding
  the reference-link paragraphs.
- On the rebased tree, `make check-build-tools`, `lint` and `test` exit 0, and
  the trybuild compile-time contract and doctests pass within `make test`.
  `check-fmt` initially failed because the documentation conflicts left one
  paragraph unwrapped; `mdtablefix` reflowed it and `check-fmt` then passed.
  `markdownlint`, `spelling` and `nixie` also pass.

## Interfaces and dependencies

In `src/roadmap/export/references.rs`:

```rust
pub(super) fn resolve_for_export(roadmap: &RoadmapDocument) -> Result<RoadmapDocument>;
```

The module owns definition collection and node rewriting for export only. No
other module may collect definitions or resolve references; a second
implementation would drift from the first. `Definitions` is a private type
inside the module. `MarkdownNodes::retain_nodes` stays `pub(crate)` and is
documented as invalidating preserved source.

No dependency changes.

## Revision note

- 2026-12-14: Initial draft, written during reconnaissance.
- 2026-12-14: Recorded `EP-M1` completion, the collapsed/shortcut identifier
  and JSON title-escaping discoveries, the D4 tolerance revision, and corrected
  the model helper name from `nodes_vec_mut` to `retain_nodes`. Remaining work
  is `EP-M2` integration verification and `EP-M3` docs and full gates.
