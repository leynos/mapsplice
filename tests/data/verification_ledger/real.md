# Verification ledger

`mapsplice` uses Verus to prove narrow kernels that the renumbering,
dependency-rewrite and source-preservation paths call in production. This
ledger records every claimed proof result and every obligation that is not yet
proved, with its executable function, input domain, external contracts, and
result class. A kernel may not be represented by a separate `proofs/`
implementation unless a refinement proof connects it to the production function.

## Claim ledger

| Claim ID                      | Executable function              | Claim                                                                                                                                                                                              | Input domain                                                                                        | Unverified external contracts                                                                                           | Result class               |
| ----------------------------- | -------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| `SEL-IDENTITY`                | `select_resolution`              | Identity preservation: a target-text reference never resolves through the cross-source fallback                                                                                                    | `Option<T>` and `Option<T>` for any `T: Copy`, plus a `bool` source flag; no allocation, no lookup  | None: the function has no external calls                                                                                | Proved (local correctness) |
| `SEL-LOCAL-PRECEDENCE`        | `select_resolution`              | Local-mapping precedence: a target-text reference with its own mapping keeps it                                                                                                                    | As above                                                                                            | None                                                                                                                    | Proved (local correctness) |
| `SEL-FRAGMENT-FALLBACK`       | `select_resolution`              | Non-vacuity: fragment text does consult the cross-source fallback                                                                                                                                  | As above, with the local option absent and the cross-source option present                          | None                                                                                                                    | Proved (local correctness) |
| `SPAN-LINE-START`             | `line_start_offset`              | Line start: the scan returns exactly the offset after the last CR or LF before the offset                                                                                                          | Any `&str` and a byte offset at or below its byte length                                            | `str::as_bytes`, `str::len`                                                                                             | Proved (local correctness) |
| `SPAN-LINE-START-REJECTION`   | `checked_line_start`             | Line-start rejection: an out-of-range or non-boundary offset yields `None`                                                                                                                         | Any `&str` and any `usize`                                                                          | `str::is_char_boundary`                                                                                                 | Proved (local correctness) |
| `SPAN-VALIDATION`             | `checked_line_span`              | Span validation: the first failing check is the one reported, in the documented order                                                                                                              | Any `&str` and any pair of `usize` offsets                                                          | `str::is_char_boundary`                                                                                                 | Proved (local correctness) |
| `SPAN-BOUNDS`                 | `checked_line_span`              | Span bounds and boundaries: a successful span is ordered, in range and boundary-aligned                                                                                                            | As above                                                                                            | `str::is_char_boundary`                                                                                                 | Proved (local correctness) |
| `SPAN-EXTRACTION`             | `extract_line_span`              | Extraction: the copied text is exactly the source subrange of the line-widened span                                                                                                                | Any `&str` and a validated span                                                                     | `str::split_at`, `str::to_owned`                                                                                        | Proved (local correctness) |
| `SPAN-TASK-ITEMS`             | `task_item_spans`                | Task-item spans: each item resolves to the next checked line start or the list end                                                                                                                 | Any slice of optional item starts, an optional list end and a source                                | `str::split_at`, `str::to_owned`, slice `len`/`get`, `Vec::with_capacity`, `Vec::push`                                  | Proved (local correctness) |
| `COORD-TERMINATOR`            | `classify_terminator`            | Terminator classification: one byte with its CR/LF lookahead context is classified as content, lone CR, lone LF, CRLF lead or CRLF tail, matching the recursive specification                      | Any byte and its two adjacent-byte booleans                                                         | None                                                                                                                    | Proved (local correctness) |
| `COORD-ADVANCE`               | `advance_coordinate`             | Checked byte advance: one byte advances a one-based line and column exactly as the specification prescribes under the chosen line and column-width conventions, rejecting column zero and overflow | Any one-based line and column, one byte with its adjacent-byte booleans, and two convention enums   | `usize` checked arithmetic and `%`/`-`                                                                                  | Proved (local correctness) |
| `COORD-SORTED-REQUESTS`       | `offsets_are_sorted_boundaries`  | Sorted-request guard: a batch is accepted exactly when every request is a nondecreasing UTF-8 character boundary within the source                                                                 | Any UTF-8 source and any sequence of requested byte offsets                                         | `str::as_bytes`, `str::is_char_boundary`, slice `len`/`get`                                                             | Proved (local correctness) |
| `COORD-SORTED-POSITIONS`      | `sorted_positions`               | Sorted-position fold: one pass produces the recursive prefix fold at every nondecreasing character-boundary request and stops at the last request                                                  | Any UTF-8 source, one-based start, a nondecreasing boundary offset sequence and the two conventions | `str::as_bytes`, `str::is_char_boundary`, slice `len`/`get`, `Vec::push`, checked `usize` arithmetic                    | Proved (local correctness) |
| `ANCHOR-GRAMMAR-SOUND`        | `parse_anchor_range`             | Anchor grammar soundness: `parse_anchor_range` refines the recursive specification, accepting one to four canonical decimal components with zero only as the phase                                 | Any `&str` and any byte range; out-of-range ranges are rejected                                     | `str::as_bytes`, `str::len`, `u32` checked arithmetic                                                                   | Proved (local correctness) |
| `ANCHOR-GRAMMAR-COMPLETE`     | `parse_anchor_range`             | Anchor grammar completeness: the executable accepts exactly the ranges the recursive grammar accepts                                                                                               | As above                                                                                            | As above                                                                                                                | Proved (local correctness) |
| `RENDER-BOUNDS`               | `render_component`               | Decimal rendering bounds: the renderer reports a one-to-ten byte slice of a ten-byte buffer                                                                                                        | Any positive `u32` and a ten-byte buffer                                                            | `u32` division and remainder                                                                                            | Proved (local correctness) |
| `RENDER-VALUE`                | `render_component`               | Decimal rendering value: the rendered digits evaluate to the supplied value                                                                                                                        | As above                                                                                            | Standard decimal spelling; witnessed by a property test over generated `u32` values and explicit digit-count boundaries | Sampled                    |
| `LIST-CLASSIFICATION-SAMPLED` | `classify_event`                 | List classification: a checkbox item is structural exactly when its source head carries a canonical anchor prefix                                                                                  | A validated list-item event and source text                                                         | The mdast-to-event relation; `split_numbered_prefix_source`                                                             | Sampled (conditional)      |
| `LIST-HOMOGENEITY-SAMPLED`    | `classify_step_list`             | List homogeneity: a step-level or fragment-root list is wholly structural or wholly ordinary                                                                                                       | A parsed list and its source                                                                        | As above; the adapter relation                                                                                          | Sampled (conditional)      |
| `CHILD-PARTITION-SAMPLED`     | `child_slots`                    | Child partition conservation: every nested item has exactly one owner in source order                                                                                                              | Any slice of structural flags                                                                       | None                                                                                                                    | Sampled                    |
| `SEL-CONST-CONTEXT`           | `select_resolution`              | Type-enforced usability: the kernel evaluates in a constant context                                                                                                                                | The three input classes exercised by the const block                                                | None                                                                                                                    | Type-enforced              |
| `INPLACE-FAIL-CLOSED`         | `apply_command`                  | Checked output: a rejected in-place edit leaves the target byte-identical                                                                                                                          | Any edit whose dependency rewrite reports an unresolved anchor                                      | Filesystem and output-stream semantics, outside the proof                                                               | Checked output             |
| `RECOGNIZER-SAMPLED`          | `rewrite_dependencies`           | Sampled: the dependency-clause recognizer covers the documented positions                                                                                                                          | Nested bullets, continuations, inline clauses, fenced examples, sigils and version-like numbers     | The markdown parser's positions                                                                                         | Sampled                    |
| `ORACLE-SAMPLED-166`          | `task_item_spans`                | Sampled: independent oracles and generated edits agree with the production pipeline                                                                                                                | Generated roadmaps and edits from the property suites                                               | The markdown parser and the filesystem                                                                                  | Sampled                    |
| `ANCHORLESS-SAMPLED`          | `anchorless_dependency_keywords` | Sampled: a `Requires` keyword with no owned anchor is reported as an anchorless clause                                                                                                             | Dependency text groups and their separated inline-group segments                                    | The markdown parser's text extraction and inline-group boundaries                                                       | Sampled                    |

_Table 1: The verification claim ledger._

Proved rows are discharged by the executable function's own `ensures` clause in
the verified expansion, supported by the named lemmas in `verus/lib.rs`,
`verus/source_span_proofs.rs`, `verus/source_coordinate_proofs.rs` or
`verus/anchor_proofs.rs`, all of which run under `make verus`. The manifest
records each proved claim's theorem names, and the manifest gate requires them
to exist inside a `verus!` block in the proof closure. `Sampled` rows rely on
named tests, properties, or generators over a sampled input space, and
`Sampled (conditional)` rows hold only relative to the named adapter relation
or witness. Open obligations live only in the manifest, so they carry no ledger
row here. An open obligation may leave the open set only through the evidence
its category names: a reviewed theorem for `Proved`, a compile-time check for
`Type-enforced`, a named runtime guard for `Checked output`, or a named witness
set for `Sampled`. The titles above name the obligation; the specification
comment in the proof states its premise. `make verus-selftest` runs
`verus/smoke.rs`, whose assertion is deliberately unprovable, and fails unless
Verus rejects it — so a run in which the verifier never started cannot pass as
a successful one. `scripts/check-verification-ledger.sh`, wired into
`make lint`, fails when a claim names a function that no longer exists in
`src/`; `scripts/verification_gate.py check-manifest` also fails when a
non-open claim has no row here or a row names no manifest claim.

The proofs run under Verus `0.2026.09.06.8dea4a2`, the release pinned in
`tools/verus/VERSION`, and `make verus` reports sixty-four verified items with
no errors: the selector's existing obligations, the source-span and
source-coordinate kernels' functions, specifications and supporting lemmas, and
the anchor grammar kernel. The selector's four verified under the previous
release, `2025.04.19.1b16620`, so that bump changed no result; the source-span
and anchor rows are newer. The completeness lemma proves that the defensive
widened-boundary guard can never reject a legitimate span, so the error
specification describes both soundness and completeness. The selector's four
verified under the previous release, `0.2025.04.19.1b16620`, so that bump
changed no result; the source-span rows are new.

Deleted-target rejection is a further obligation that has no row here, because
it has no theorem that can fail; the policy at the end of this document records
why and where it is covered instead.

## What is proved, and what is not

The selector kernel `select_resolution` decides **which of two already-computed
answers a dependency reference resolves through**. That is the whole of its
responsibility, and it is where issue #85's identity-preservation rule lives:
before the fix, a consumer could be silently re-pointed at an unrelated item
that had inherited its prerequisite's number.

The source-span kernel decides **where a preserved span starts and what bytes
it contains**. `original_position_source`, `task_item_sources` and the former
`line_start` adapter in `src/roadmap/source_preservation.rs` now call only its
total entry points, so the executable the product runs is the one under proof.

The source-coordinate kernel decides **how one physical byte changes a
one-based line and column**, and folds a sorted batch of requested offsets in
one pass. `src/roadmap/source_coordinate_kernel.macro.rs` owns the terminator
classifier, the tab width and the checked byte advance.
`src/roadmap/source_coordinate_batch_request_kernel.macro.rs` validates the
request batch, and
`src/roadmap/source_coordinate_batch_positions_kernel.macro.rs` folds it. The
two observation conventions are explicit enum arguments: `LineAdvance::AtLf`
with `ColumnWidth::Bytes` matches `markdown::Location` for malformed-prefix
diagnostics, while `LineAdvance::AtCr` with `ColumnWidth::TabStops` preserves
the legacy dependency-location columns. The property suite over generated mixed
sources compares every character boundary with the pinned parser and an
independent tab-expanded partition.

The derived theorems live in `verus/source_coordinate_derived_proofs.rs`:
`lemma_step_ordered` shows one successful byte step never moves a coordinate
pair backwards, `lemma_fold_ordered` lifts that to every successful prefix fold
so later offsets are never before earlier ones, and `lemma_crlf_once` proves a
completed CRLF pair advances the line exactly once and resets the column to one
under either observation convention. The batch success contract also requires
that a successful fold does not satisfy `spec_positions_reject`, so a
successful result implies sorted in-range character-boundary requests and no
overflow.

**The clause recognizer is not verified.** This is the honest boundary and the
larger surface. Deciding whether a given stretch of Markdown _is_ a `Requires`
clause — the nested-bullet, continuation, and inline positions, the
anchor-token grammar, the section-sigil and clause-terminator exclusions — is
performed by `src/roadmap/ops/dependency_text.rs` and the mdast walk in
`src/roadmap/ops/rewrite.rs`. Neither is inside any proof boundary. Nothing in
this ledger should be read as evidence that the recognizer is correct. The
defect tracked as <https://github.com/leynos/mapsplice/issues/85> was in the
recognizer, and the recognizer is covered by the CLI regressions, golden
fixtures, and property suite in `tests/` instead. Naming it as a link rather
than as a bare number keeps it from being read as a heading wherever the
paragraph happens to wrap.

Keyword ownership — which `Requires` keyword owns which anchor token, and
therefore which keywords are anchorless — is also outside the proof boundary.
Its evidence is the bounded enumeration over every lexeme sequence up to five
(271,452 strings) and the `proptest` property in
`src/roadmap/ops/anchorless_enumeration_tests.rs`, both checked against an
independent metamorphic oracle and registered as `ANCHORLESS-SAMPLED` in the
manifest.

**The mdast adapter is not verified.** The kernel takes byte offsets; the
Markdown parser supplies [`Position`] values. Locating a decoded `Text::value`
offset back in the raw source, and reporting its byte column, happens in
`src/roadmap/source_location.rs`; the parser's own offset consistency is an
external contract. Neither is proved here.

The list classifier consumes domain-owned `BlockEvent`s built by
`src/roadmap/parse/block_events.rs`. That adapter validates event order,
bounds, UTF-8 alignment and head containment at run time, but the relation
between a node and its event — that the head span really names the opening
plain-text node and that the checkbox state is the parser's — remains
adapter-owned and conditional. The classification and partition rows above
therefore state sampled, conditional results, not kernel theorems.

### Adapter obligations

These relations are owned outside the proof. They are recorded separately from
defects already demonstrated by a test, so a later change can tell a missing
proof from a missing test.

- **Parser byte-offset consistency.** Every `Position` offset the adapter reads
  is assumed to index the same source the kernel receives. The parser's
  guarantee is external; the kernel proves only what follows from the offset
  and the source bytes.
- **Synthetic body-list positions.** `push_body_list_run` in
  `src/roadmap/parse/nested_task_list.rs` builds a `Position` spanning the
  first to last item of a nested body list before the list reaches
  preservation. The relation between that synthesized span and the original
  source is parser- and adapter-owned.
- **Neighbour fallback.** `task_item_spans` owns the decision to use the next
  item's checked line start or fall back to `list_end` when the next position
  is absent or invalid. The adapter must supply `list.position.end.offset` as
  that fallback; it is not derived by the kernel.
- **Whole-list cache.** `StepSection::task_list_source` is populated in
  `src/roadmap/parse/step_accumulator.rs` through `original_position_source`,
  not through `task_item_sources`, and it has no target-only guard. Agreement
  with the per-item route is an adapter property, not a kernel theorem.
- **Sub-task extraction.** `src/roadmap/parse/task_item.rs` extracts sub-task
  body sources through `original_position_source` without the neighbour
  relation. The kernel proves the extraction, not the sub-task boundary.
- **CR-aware extraction and `str::lines()`.** The kernel treats a bare CR as a
  line terminator. `formatter_fallback_reason` in
  `src/roadmap/render_preservation.rs` scans `str::lines()`, which treats LF
  and CRLF as line endings but not a bare CR. The two policies are not proved
  equivalent; the CR-only append regression pins the end-to-end behaviour.
- **Decoded-text coordinates.** `src/roadmap/source_location.rs` maps a byte
  offset inside the decoded `Text::value` back across character references,
  backslash escapes, removed whitespace, and blockquote continuation markers,
  then calls the coordinate kernel for the chosen conventions. The kernel
  starts from a caller-supplied line and column on the decoded value or the
  aligned raw node slice, so alignment and the choice of starting point are
  adapter-owned; the parser's positions and the decoded-to-raw relation are not
  proved here. Offset boundary rejection follows the span contract: an
  out-of-range offset or one inside a multi-byte scalar has no location.
- **Completion scalar width.** `src/roadmap/ops/complete_suffix.rs` counts
  Unicode scalar values for wrap width and hanging indent while locating the
  line start through `checked_line_start`. The kernel proves byte-column
  advances, not scalar counts; the property tests compare completion output
  with explicit multibyte fixtures.
- **First ending and retained endings.** `first_ending` in
  `src/roadmap/source_location.rs` selects the first physical ending (CRLF,
  lone CR or LF) for new content and delegates the terminator classification to
  the shared kernel, while `src/roadmap/definition_source/` uses the checked
  line start and per-line ending at each splice boundary to retain an existing
  line's bytes. The kernel does not choose which endpoint of a pair a retention
  boundary uses; mixed-ending fixtures pin that distinction.
- **Numbered-detail recognition in body Markdown.**
  `src/roadmap/numbered_detail.rs` still reads the decoded `Text::value` for
  checkbox details inside task and sub-task bodies, while structural
  classification now reads source bytes. An escaped or entity-encoded prefix in
  a body detail can therefore be ordinary to the classifier but numbered to the
  exporter or the sub-task-body guard. Aligning that recognizer is remaining
  adapter work; it is recorded here rather than claimed as proved.
- **Classification event relation.** `src/roadmap/parse/block_events.rs`
  constructs the events the classifier reads. Runtime validation checks order,
  bounds, UTF-8 alignment and head containment, but the node-to-event relation
  itself is adapter-owned.

Extracting the recognizer into a provable kernel is now partially done for
anchors: `src/roadmap/anchor_kernel.macro.rs` owns the byte grammar and
`parse_anchor_range` proves it against a recursive specification. The broader
mdast recognizer still consumes nodes through several helpers whose contracts
would each need stating. Recording the gap is preferable to implying a coverage
that does not exist.

**Type-face width is a real distinction, not a comment.** Markdown 1.0.0 reports
`Position` offsets and columns in bytes; `src/roadmap/source_location.rs`
reports byte columns for diagnostics by mapping decoded `Text::value` offsets
back to the raw source. The anchor kernel reads only byte ranges, and the
contract test `tests/markdown_contract.rs` pins the parser's byte offsets,
decoding, grouping and CRLF behaviour.

In-place replacement adds a premise rather than a second kernel.
`RenumberPlan::resolve` folds an operation-granted continuity alias into the
source-local answer, and `target_text_keeps_its_source_local_mapping` gives the
retention: whenever that alias exists, a surviving target reference to the
addressed identity keeps it. Whether the alias exists at all is outside every
proof boundary — it depends on the fragment holding exactly one item, on that
item carrying the addressed anchor, and on unique descendant pairing — and the
kernel cannot observe any of those. The golden cases, CLI regressions, and
property oracle exercise the premise, including its counterexamples: a changed
anchor and a multi-item fragment both retire the identity. The manifest records
the premise as an open obligation under #160 and #162 rather than as proved.

## Anchor kernel linkage and negative controls

`src/roadmap/anchor_kernel.macro.rs` is expanded by
`src/roadmap/anchor_kernel.rs` for the product and by `verus/anchor_proofs.rs`
for the proof. `parse_anchor` and every typed constructor path call
`parse_anchor_components`; `Display` writes phase zero directly and calls
`render_component` for positive components; and `split_numbered_prefix` calls
`split_numbered_prefix_source` through `source_prefix_span`, so escaped and
entity-encoded prefixes are recognized from source bytes rather than a decoded
value.

The parser's contract is a recursive specification over `Seq<u8>`:
`spec_remaining` accepts one to four canonical decimal components, allowing
zero only in the phase position, rejects an empty, leading-zero or
zero-descendant component and refuses a fifth component or an accumulating
value above `u32::MAX`. `parse_anchor_range` refines that recursive
specification, whose parameters track partial component state alongside the
executable loop; its `ensures` matches `spec_parse_anchor`, so the soundness
and completeness directions are one obligation. The specification parallels the
executable condition and does not establish equivalence with an independently
stated declarative grammar; that equivalence remains open, and review relates
the recursive specification to the informal grammar by inspection.

The renderer proves only that it returns a one-to-ten byte slice of a ten-byte
buffer. Its decimal-value relation is witnessed by the property test
`kernel_rendering_matches_the_standard_library`, which compares the production
renderer with the standard decimal spelling for generated `u32` values. That
row is Sampled rather than proved: the print half of LEM-ANCHOR-PARSE-PRINT is
conditional on the witness. The parser half is unconditional.

  | Injected anchor body defect                                 | Observed rejection                                                                           |
  | ----------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
  | A leading `0` is accepted outside the phase-zero exception  | Failed the loop invariant that equates the executable with the grammar; 63 verified, 1 error |
  | An overflowing decimal component wraps instead of failing   | Failed the same grammar invariant; 63 verified, 1 error                                      |
  | Prefix recognition reads the decoded text, not source bytes | `tests/roadmap_parse.rs` escaped/entity witnesses                                            |

  _Table 5: Anchor-kernel body defects and the evidence that rejects them. Both
  Verus controls restored the kernel afterwards and the clean proof returned to
  64 verified, 0 errors. The grammar invariant is the loop obligation that
  implies `parse_anchor_range`'s postcondition, so a mutation that makes an
  inadmissible byte range parse is rejected before the postcondition is
  reached._

## How the kernels connect to production

`verus/lib.rs` proves the macro-defined bodies in
`src/roadmap/ops/select_resolution.macro.rs`, the shared source-span macro
files beside it, and the shared source-coordinate macro files
(`source_coordinate_types.macro.rs`, `source_coordinate_kernel.macro.rs`,
`source_coordinate_batch_request_kernel.macro.rs` and
`source_coordinate_batch_positions_kernel.macro.rs`).
`src/roadmap/ops/remap_kernel.rs` and `src/roadmap/source_span_kernel.rs`
include the same files and expand the `exec` mode, and `verus/lib.rs` expands
the `verified` mode. The verified text and the compiled text are therefore one
artefact per kernel, not two implementations that can drift.

The shared bodies live beside the domain modules that expand them, and the
proofs are what cross the tree to reach them. The dependency therefore runs
from verification infrastructure to the domain kernel: production carries no
proof path, no `CARGO_MANIFEST_DIR` lookup, and no knowledge of `verus/`. A
kernel placed under the proof tree would invert that direction — the domain
would name verification infrastructure to compile itself — which is why the
files sit in `src/roadmap/` and `verus/lib.rs` writes `../src/`.

Sharing the text is deliberate rather than incidental. Verus treats a
plain-Rust module included with `#[path]` as opaque — it cannot be called from
a proof at all — so a proof that reaches production code must bring the body in
as text. `verus/lib.rs` documents the convention.

That text is a `macro_rules!` definition rather than a bare body fragment, and
the indirection is load-bearing twice over. Whitaker's `bumpy_road_function`
lint cannot see through `include!`: spliced tokens report
`span.from_expansion() == false` while still carrying the _included_ file's
line numbers, so the lint compares them against the enclosing function's range
in a different coordinate system and aborts the compiler with an internal
error. That abort is not a warning to be silenced — it fails `make lint`
outright, for the whole crate, on any `include!` inside a function body. And a
loop that needs an `invariant` cannot share only its body: the ordinary parser
rejects the annotation before Verus ever sees it. Emitting the whole function
from one macro gives the tokens the expansion context the lint skips, and lets
the `verified` arm add the contract and loop annotations to the same executable
slots the `exec` arm emits. `docs/adrs/adr-0003-shared-verified-kernels.md`
records the decision and its measurements.

The trade is recorded in `src/roadmap/ops/select_resolution.macro.rs` and
`src/roadmap/verified_function.macro.rs`: the kernel bodies are opaque to
`bumpy_road_function` in both crates. Nothing is lost for the selector — one
`if` inside one match arm — and the source-span kernel keeps each function
small, but a future kernel with genuinely nested conditionals would go
unflagged by that lint.

### Coordinate kernel controls

The coordinate kernel has two negative controls, both declared in
`verus/obligations.toml` and run by `make verus-mutation-all`. Making the
classification convention advance the line at both bytes of a CRLF pair fails
the `advance_coordinate` postcondition at its ensures clause while the
unmutated run reports `64 verified, 0 errors` and the control reports
`63 verified, 1 errors`; the pinned CRLF unit case fails on the same defect.
Returning a single-column tab width fails the `tab_width` postcondition at its
ensures clause with the same counts; the dependency tab unit case and the
property comparison with the independent tab partition fail. The unit-test
build also counts visited source bytes through a `record_byte_visit!` hook that
production and proof builds expand to nothing, so the repeated and increasing
request cases assert a true single pass independent of the fold's self-reported
`bytes_advanced` cursor. The controls therefore separate the doubled CRLF
increment from the single-column tab; they confirm the shared kernel rejects
those defects and do not by themselves prevent a caller from reintroducing a
retired local scan.

`RenumberPlan::resolve_reference` delegates the whole decision, including the
fragment check. It deliberately does **not** pre-filter the cross-source value
for target text: doing so would enforce the rule in the caller instead and
leave the kernel's fragment guard unreachable in production, making the proofs
statements about dead code. Likewise, `original_position_source` and
`task_item_sources` delegate validation and copying rather than pre-widening
offsets themselves, so the kernel's rejection branches are reachable from the
product.

## Outcome classification

`make verus` and `make verus-selftest` run through
`scripts/verification_gate.py classify`. Exit status and the runner's banner
alone cannot distinguish a genuine rejection from a syntax error, a missing
install, a timeout, or an unrelated obligation, so the classifier reduces every
run to exactly one outcome.

  | Outcome                 | Meaning                                                                                                                                                                                                     |
  | ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | `verified`              | Exit 0, a summary, zero errors, and a positive verified count equal to the module's recorded baseline.                                                                                                      |
  | `expected_rejection`    | Non-zero exit, the runner's banner and summary, no compiler or parser diagnostic, the recorded error count, a conserved item total, and the recorded obligation at a location inside the recorded function. |
  | `unexpected_acceptance` | A run expected to reject verified cleanly.                                                                                                                                                                  |
  | `unexpected_rejection`  | A run reached Verus but did not meet the accepted contract, including a count, location, or obligation mismatch.                                                                                            |
  | `compiler_error`        | A rustc or Verus compiler or parser diagnostic; this takes precedence over the banner.                                                                                                                      |
  | `unsupported_feature`   | Verus reports an unsupported language or library feature.                                                                                                                                                   |
  | `empty_proof_set`       | The summary accounts for no verified item or error.                                                                                                                                                         |
  | `startup_failure`       | The runner failed or exited without a Verus summary.                                                                                                                                                        |
  | `timeout`               | The subprocess exceeded its configured timeout.                                                                                                                                                             |

  _Table 6: The nine classified outcomes._

The diagnostic text is an observed interface, not a supported one. The fixtures
under `tests/data/verus_output/` are captured from the pinned release and carry
a `provenance.toml` record of the command, exit status, observed markers, and
the mutation diffs. After a Verus pin bump, recapture them with the same
procedure; a classifier change is a review item, not a fixture edit. When the
live proof baseline moves without a pin change, the contract tests pair the
captured output with the recorded module totals in
`tests/data/verus_output/captured_modules.toml` rather than editing the
fixtures. A stub that serves a fixture is launched through its interpreter, so
a file still open for writing cannot fail with `ETXTBSY`.

## Policy

- No `assume`, admitted lemma, or `external_body` may assert the property under
  proof. None of the three kernels needs one: the selector calls nothing, the
  source-span kernel reaches only vstd-specified `str`, slice and `Vec`
  operations, and the anchor kernel reaches only vstd-specified `str`, slice
  and checked-arithmetic operations.
- Every claim is sorted into one evidence category, and the category is the
  honest label that the manifest, the ledger, and this document repeat.

  | Category       | Meaning                                                                                                               | Current claims                                                                                                                                                         |
  | -------------- | --------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | Proved         | An executable-body refinement or local-correctness theorem whose `ensures` ties the shared body to its specification. | The nine `SEL-*`/`SPAN-*` rows and the three anchor grammar rows                                                                                                       |
  | Type-enforced  | A fact the compiler establishes from a type or a `const` evaluation, not a theorem about an algorithm.                | `SEL-CONST-CONTEXT`                                                                                                                                                    |
  | Checked output | A runtime guard whose effect is checked by named tests rather than proved.                                            | `INPLACE-FAIL-CLOSED`                                                                                                                                                  |
  | Sampled        | Evidence from named fixtures, properties, or generators over a sampled input space.                                   | `RENDER-VALUE`, `RECOGNIZER-SAMPLED`, `ORACLE-SAMPLED-166`, `ANCHORLESS-SAMPLED`, `LIST-CLASSIFICATION-SAMPLED`, `LIST-HOMOGENEITY-SAMPLED`, `CHILD-PARTITION-SAMPLED` |
  | Open           | An obligation with no reviewed proof.                                                                                 | Manifest-only open obligations; they carry no ledger row                                                                                                               |

  _Table 7: Evidence categories and their current claims._

  A theorem that holds only on an empty or impossible domain does not discharge
  a behavioural issue. The manifest records each proved claim's input domain
  and prerequisites, and the witnesses exercise the non-empty branches.
  Congruence of a pure function and facts forced by a type remain useful facts;
  they are not counted as proofs of unrelated algorithms.

- Byte offsets and Unicode scalar indices are distinct concerns. `ByteSpan`
  measures UTF-8 byte offsets; markdown 1.0.0 reports byte columns, and
  `src/roadmap/source_location.rs` reports byte columns for diagnostics. The
  kernel never treats `str::len()` as a display or scalar width, and no claim
  here conflates the two.
- Filesystem and I/O assumptions are outside every proof boundary. Both kernels
  are pure, so the proofs say nothing about reading a roadmap, writing output,
  or the in-place write path. Those are covered by the golden and CLI tests.
- Existing property tests remain in place. Verus proofs complement them and do
  not replace them.
- A proof's obligations are only meaningful if they can fail. Each remaining
  selector and anchor theorem was checked by injecting a defect and confirming
  the proof is rejected. The controls are now manifest mutations run by
  `scripts/verification_gate.py mutate`: the selector fragment-guard drop, the
  lost local precedence, the anchor leading-zero acceptance, and the
  source-span CR and return mutations. Each exports the tracked revision,
  leaves the specification unchanged, and requires an attributed rejection plus
  the named production witnesses. A theorem that survives every injected defect
  is removed rather than listed, which is why the ledger has twenty-one rows,
  of which twelve are proved and not more.

  Two kinds of defect were injected into the selector, and the distinction
  matters. A **specification defect** changes `select_resolution_spec`, the
  definition the `ensures` clause compares against; it tests whether an
  obligation can distinguish one decision rule from another. A **body defect**
  changes only the shared macro body in
  `src/roadmap/ops/select_resolution.macro.rs`, leaving the specification
  untouched; it tests whether verification reaches the text the product
  actually compiles, which is the whole point of the splice convention above.

  | Injected specification defect                    | Theorem that rejects it                            |
  | ------------------------------------------------ | -------------------------------------------------- |
  | Target text falls back to the cross-source value | `target_text_never_uses_the_cross_source_fallback` |
  | Fragment guard inverted                          | `target_text_never_uses_the_cross_source_fallback` |
  | Local mapping loses precedence                   | `target_text_keeps_its_source_local_mapping`       |
  | Local branch returns the cross-source value      | `target_text_keeps_its_source_local_mapping`       |
  | Fragment text ignores the cross-source fallback  | `fragment_text_uses_the_cross_source_fallback`     |
  | Both branches resolve to nothing                 | `fragment_text_uses_the_cross_source_fallback`     |

  _Table 2: Injected specification defects and the obligations that reject
  them._

  One selector body defect was injected: the macro dropping its fragment guard
  while the specification stayed correct. Verus rejected it at the
  `select_resolution` `ensures` clause — 4 verified, 1 error — which is the
  evidence that the proof is about the shared body and not merely about the
  specification. A body defect this file could not catch would mean the splice
  had silently stopped reaching production.

- The source-span kernel carries a scripted negative control because its body
  is larger than a two-line selector. `make verus-mutation` copies the tracked
  tree, mutates one executable slot in the copied kernel and leaves the
  specification intact. Two mutations are used:

  | Mutation                                 | Rejecting obligation                          |
  | ---------------------------------------- | --------------------------------------------- |
  | CR test removed from the loop condition  | `invariant not satisfied at end of loop body` |
  | Returned index moved past the line start | `postcondition not satisfied`                 |

  _Table 3: Injected source-span body defects and their rejecting obligations._

  Both are attributed to `line_start_offset` by source line. A loop-based scan
  cannot produce a postcondition failure from the first mutation: any invariant
  strong enough to prove the postcondition also describes the skipped region,
  so the defect is caught at the end of the loop body first. The second
  mutation is therefore the postcondition control. The runtime mapping follows
  the same split: the CR mutation is observed by the CR-only unit and append
  regressions, and the return mutation by the extraction regression. The
  control requires each selected regression to pass on the unmutated copy and
  to fail with its own test name after its mutation, so the shipped product is
  shown to be sensitive to the same defect the proof rejects.

- The obligations are not all the same shape, and the ledger should not imply
  they are. Three selector theorems state properties of
  `select_resolution_spec` and are discharged over the specification alone; the
  executable function is tied to that specification by its own `ensures`
  clause, which is what the body defect above exercises. The source-span rows
  instead tie each executable function to a specification through its own
  postcondition, so the mutation control is what demonstrates the tie rather
  than a separate specification-only theorem.

- No theorem here inspects allocation failure, so the ledger does not claim
  it. `str::to_owned` and `Vec` may abort through `handle_alloc_error`; the
  proofs establish the mathematical byte equality of the copied text, not that
  the allocator cannot fail. A fallback route that converted a `Vec<u8>` with
  `String::from_utf8` would add a second unverified contract, because vstd
  provides no specification for `String::from_utf8`. The selected route avoids
  that conversion.

- The applicable vstd contracts for the source-span rows are
  `str::as_bytes`, `str::len`, `str::is_char_boundary`, `str::split_at`,
  `str::to_owned`, slice `len` and `get` (with its indexing axiom),
  `Vec::with_capacity` and `Vec::push` (whose append-view contract carries the
  task-item invariant across each iteration), each an `assume_specification`
  item or axiom in vstd. They are trusted library contracts, not results proved
  here; the ledger names them so the trust boundary is visible.

- Two selector rows have been removed rather than listed, both for the same
  reason.

  The earlier "Source-span preservation: resolution depends on nothing but its
  three inputs" concluded equality of results from pairwise-equal arguments,
  which Verus discharges from the signature alone for any total function, so no
  kernel defect could falsify it. It was a property of the caller rather than
  of the selector, and it is superseded by the source-span kernel rows above,
  which do own source-preservation behaviour and can fail.

  "Deleted-target rejection" was removed when the defect battery showed its
  theorem, which assumed both options absent, survived all six specification
  defects while its neighbours each rejected at least one. With neither option
  holding a value there is nothing to fabricate, so the conclusion is forced by
  the type rather than by the kernel. The rejection itself is still guaranteed:
  `target_text_never_uses_the_cross_source_fallback` covers its kernel form,
  and the `unresolved` collection in `src/roadmap/ops/rewrite.rs` turns a
  `None` into `RoadmapError::DanglingDependency`, which the CLI regressions and
  property suite assert directly.

  Retaining either row would have made the ledger's own falsifiability rule
  false, which is the failure this entry exists to prevent.

- The formulation table is retained as history and extended with the results
  measured on the current pins. It records what was tried, so a later reader
  can extend the list rather than repeat it.

  | Tested formulation                                         | Outcome on `0.2025.04.19.1b16620`            | Outcome on `0.2026.09.06.8dea4a2`          |
  | ---------------------------------------------------------- | -------------------------------------------- | ------------------------------------------ |
  | `str::get(..offset)`, as production wrote it               | `core::str::impl&%0::get` is not supported   | `core::str::impl&%0::get` is not supported |
  | `bytes.get(..offset)` on `&[u8]`                           | `core::ops::range::RangeTo` is not supported | 2 verified, 0 errors                       |
  | Line scan over `Seq<u8>`, `while` with invariant           | 3 verified, 0 errors                         | verifies                                   |
  | The same loop with the invariant removed                   | postcondition not satisfied                  | postcondition not satisfied                |
  | Iterator-only restatement, needing no invariant            | closure pattern unsupported                  | not re-measured                            |
  | Annotation tokens passed into a shared `while` header      | expected `{`, found `invariant`              | expected `{`, found `invariant`            |
  | Annotation supplied by a second macro around a shared body | expected `{`, found `invariant`              | expected `{`, found `invariant`            |
  | Whole-function macro with mode tokens, loop invariant      | not tried                                    | 24 verified, 0 errors                      |

  _Table 4: Span-kernel formulations tested, by pinned release._

  The last two rows of the old pin are worth stating precisely, because they
  ruled out the most promising route at the time. Sharing executable text with
  `src/` requires the shared text to parse as ordinary Rust, since `src/`
  compiles it, while the scan needs an `invariant` clause to verify. Passing
  the annotation as macro tokens fails because the parser rejects `invariant`
  inside a macro expansion before expansion is attempted. The reconciliation is
  to share the whole function rather than a body fragment: the annotations then
  sit in the verified arm's expansion, which Verus parses as its own syntax,
  while the exec arm emits only ordinary Rust. That is the adopted
  architecture, and it is a finding about the tested arrangements rather than a
  proof of impossibility for any other.

  What is preserved under the adopted architecture is the property issue #85
  asks for. The span copy is covered by the golden fixtures, the in-place
  byte-identity assertions, and the kernel's own unit and property tests,
  including the case #85 makes load-bearing: a rejected in-place deletion
  leaves the target byte-identical. Those tests remain; the proof is added
  beside them rather than counted in place of them.

- The linkage properties split into tooling checks, review items, and trusted
  components. No static check is a call-graph proof.

  | Property                                                                               | Checked by                        | Kind              |
  | -------------------------------------------------------------------------------------- | --------------------------------- | ----------------- |
  | The claim, proof module, witness, and mutation are registered                          | `check-manifest`                  | Tooling           |
  | The proof and the product include the same shared body and expand it in their own mode | `check-manifest`                  | Tooling           |
  | The production module is registered without `cfg` gating                               | `check-manifest`                  | Tooling           |
  | Named theorems exist as `proof fn` inside a `verus!` block                             | `check-manifest`                  | Tooling           |
  | The Make target routes the module through the classifier                               | `make -n` with a recording runner | Tooling           |
  | Witness files, functions, attributes, and registration exist                           | `check-manifest`                  | Tooling           |
  | Every local trust construct is inventoried with `asserts_obligation = false`           | `check-manifest`                  | Tooling           |
  | Ledger claim IDs equal the non-open manifest claims                                    | `check-manifest`                  | Tooling           |
  | A run reached Verus for the recorded obligation and counts                             | `classify`                        | Tooling           |
  | A mutation is rejected for the recorded obligation and the production witnesses fail   | `mutate`                          | Tooling           |
  | The clean and rejected runs share one source revision                                  | JSON evidence (`source_revision`) | Tooling           |
  | Argument preparation at each production caller                                         | Review                            | Review aid        |
  | Trust semantics and the completeness of the external inventory                         | Review                            | Review aid        |
  | Ghost erasure: the two macro arms emit the same executable slots                       | Review                            | Review aid        |
  | Witness relevance to the theorem's input domain                                        | Review                            | Review aid        |
  | Whether an open item has met its acceptance criteria                                   | Review                            | Review aid        |
  | vstd contracts, including `Option::is_some` and its transitive activation              | Trusted                           | Trusted component |
  | Verus, Z3/SMT, and rustc semantics                                                     | Trusted                           | Trusted component |
  | `rust-prover-tools` resolution and invocation                                          | Trusted                           | Trusted component |
  | mdast parser positions, the filesystem, and output streams                             | Trusted                           | Trusted component |

  _Table 8: Tooling checks, review items, and trusted components._

  The caller table is a static review aid: a name match is not a call-graph
  proof, and the manifest says so. Production reachability is evidenced by the
  integration witnesses and by the mutation controls; both are test evidence,
  not formal proofs. The mutation controls are the only check that shows a
  production-body edit changes a verified outcome and the shipped behaviour
  together.

- Every claim row must name a function that exists in `src/`. The ledger
  checker matches a line-initial declaration, which is why each kernel
  declaration is written on its own line inside the macro invocation. The check
  is textual, so it cannot tell whether the named function is the one the
  proofs are about; the manifest's include and expansion checks and the splice
  convention above — one body file, textually shared — narrow that gap, and the
  mutation controls are the evidence that closes it. The ledger's claim IDs
  must equal the manifest's non-open claims, so a claim cannot disappear from
  one record while surviving in the other.

[`Position`]: https://docs.rs/markdown/1.0.0/markdown/unist/struct.Position.html

## Proposed ExecPlan status obligations

[Phase 9](execplan-status-design.md) introduces no proved claim yet. Both
obligations below are pending. Register open obligations in the manifest alone.
Add claim-table rows only once each non-open result has the evidence its
category requires, including linkage to the production executable.

- `MDQ-SCOPE` should refine the production cursor and visibility decisions
  against a finite ordered tree of indexed paths. Given faithful child slices
  and heading depths, prove by remaining siblings and subtree size that
  admitted traversal emits each eligible path once in preorder, stops at the
  section boundary and never enters a pruned subtree. Budget refusal cannot
  produce success. Mutate the boundary comparison and descend into a quotation
  to demonstrate detection.
- `EP-COUNT` should refine the production join and checked fold against
  finite ID relations. Given classified records, establish uniqueness before
  aggregation, rejection of contradictions and equality to the cardinality of
  required IDs intersected with checked IDs. Prove the prefix invariant that
  completed never exceeds required and arithmetic cannot wrap on admitted
  input. Count an optional ID, accept a duplicate and flip a check in separate
  negative controls.

Use the same executable bodies for Verus and ordinary builds. Trace the public
status call through those bodies and exercise the CLI with each mutation. Trust
Markdown parsing, accessor fidelity, token classification, positions and
serialization only at explicit adapter boundaries covered by fixtures. Reuse
issue #155 for production linkage, #161 for dependency recognition and #167 for
validation and export work. None proves the ExecPlan grammar or the parser. Any
future selector proof needs its own
[correspondence boundary](mdast-query-grammar.md).
