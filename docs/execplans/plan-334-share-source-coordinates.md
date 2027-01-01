# Share checked source coordinates (#334)

Status: APPROVED

## Purpose / big picture

A reader locating a heading needs the original byte position even after mixed
line endings. Establish the checked single and batch coordinate primitive
needed by [9.1.1](../roadmap.md) without moving existing diagnostics or
changing authored bytes.

## Conformance basis

At Mapsplice `144c0b46`, [#334](https://github.com/leynos/mapsplice/issues/334)
and its [programme](https://github.com/leynos/mapsplice/issues/333) require one
physical line policy with explicit caller conventions. This is the first
planning layer. Issue 335 can proceed independently. Coordinate with issue 163
on spans, issue 261 and issue 317 on preservation and issue 302 on completion.
Do not repeat completed fixes. The existing verified line-start kernel remains
authoritative.

## Context and orientation

Under `src/roadmap/`, compare `source_span_kernel.macro.rs` with repeated
backward searches in `ops/complete_suffix.rs`, `definition_source/mod.rs`,
`parse/classification.rs`, `source_location.rs` and
`source_location_alignment.rs`. Distinguish the first ending used for new
content from the actual ending of a retained line. A separate local
implementation worktree exists. Reconcile its published revision and gates
before any work. Preserve unpublished edits and adopt qualifying changes.

## Constraints

Wait for explicit approval. No new public API, dependency, parser, selector,
rewrite policy or status reader. Never normalize source before locating it.

## Tolerances (exception triggers)

The issue 301 plan allowed 900 net code lines. Its scope did not include this
span proof. No comparable coordinate-proof budget revision was identified.
Propose 1,900 net code lines (400 implementation, 650 tests, 700 proof and 150
reserve), 100 configuration lines (70 manifest and 30 reserve) and 300
documentation lines (240 design and ledger plus 60 reserve). Count staged
additions minus deletions per whole file against the implementation base.
Tests, fixtures, proofs and scripts count as code. Include generated files.
Exclude all ExecPlans. No category offsets. Keep code files within 400 lines.
Before exceeding a limit or altering a diagnostic, stop, record alternatives
and trade-offs and seek owner approval.

## Risks

A shared CRLF rule can silently shift one caller. Keep the two observation
points explicit. A correct batch can still rescan every prefix. Count bytes
advanced with a test probe for repeated and increasing offsets.

## Progress

- [x] (2026-12-31 15:00Z) Compared existing conventions and proof risks.
- [x] Obtain explicit owner approval.
- [ ] EP-M1. Establish the checked primitive.
- [ ] EP-M2. Migrate equivalent callers and verify preservation.

## Surprises & discoveries

Classification counts tab bytes singly. Dependency locations expand tabs to
four-column stops. Both count multibyte text in bytes. Completion also needs a
distinct scalar count.

## Decision log

- 2026-12-31. Separate physical terminator width from the point at which a
  caller advances the line. Reuse checked line starts only where equivalent.
- 2027-01-01. Owner approved this plan and its tolerance budget and directed
  implementation to begin. The approved implementation base is `1157805`
  (branch `plan-334-share-source-coordinates`, PR #352).

## Verification plan

Model an immutable UTF-8 byte sequence partitioned by maximal CRLF pairs, lone
CR and LF. Include the empty trailing line. Requests are nondecreasing original
byte boundaries from zero through EOF. Reject invalid boundaries, decreasing
requests and overflow without a successful prefix. Distinguish absent positions
from zero. Preserve existing fallback semantics at legacy adapters. Define
one-based row and column by folding the relevant prefix with the selected byte
or tab convention. Count Unicode scalars separately.

For `é\t\r\n` at offsets 3, 4 and 5, pin classification to (1,4), (1,5), (2,1)
and dependency coordinates to (1,5), (2,1), (2,1). Compare available positions
from pinned Markdown 1.0.0 GFM parsing. Resolve discrepancies with fixtures
before migration. Trust parser offsets and scalar decoding only where checked
against source. Do not infer a parser position between bytes when the parser
supplies none.

Prove by remaining bytes and requests that the cursor equals the independent
prefix fold after each advance. Account for a split pair using pending CR or
checked lookahead. Show a completed pair advances exactly once, starts stay
within the consumed prefix, offsets and coordinate pairs never go backwards,
duplicates agree, and checked row, column and tab increments cannot wrap. Prove
batch equivalence including empty input and EOF. Challenge CR suppression and
tab width independently. Demonstrate reachable split and overflow states at the
kernel boundary. Keep decoding alignment, formatting and I/O in executable
tests.

## Plan of work

### EP-M1 Establish the checked primitive

Extend the shared span kernel with one terminator classifier and checked
advance. Expose a private total sorted-position operation and route a real
location caller through it. Reuse `checked_line_start` where sound. Preserve
decoded-to-raw mapping and fallback for escapes, entities and stripped
indentation. Extend the existing Verus span proof through the actual batch
loop. Record the owner and access boundary for 9.1.1.

Run `cargo test --locked --lib source_span_kernel` and
`cargo test --locked --lib source_location`. Add proptest cases over mixed
endings, empty lines, tabs, escapes, multibyte text, final unterminated lines,
duplicate offsets and invalid interior bytes. Compare single and batch with a
test-only full line partition and independent column calculation. Require
linear advancement in bytes plus requests. A doubled CRLF increment and a tab
treated as one dependency column must fail separately. Pass the common and
proof gates. This primitive suffices for 9.1.1 before wider migration.

### EP-M2 Preserve callers and remove duplication

Replace equivalent completion wrap and title searches, prefix diagnostics and
dependency location scans. Audit definition slices and suffix selection for
exact ending retention. Delete superseded paths. Keep only the test oracle
independent. Repeat EP-M1 commands and gates.

Run `cargo test --locked --test roadmap_parse` and
`cargo test --locked --test roadmap_golden`. Check malformed numbering
locations, `f5_malformed_grammar_failure` and
`f5_missing_anchor_in_place_failure` for distinct errors and unchanged targets.
Check `c3_anchorless_requires_warning` for warning position and exact edit
bytes. Add `rstest-bdd` cases to `tests/features/mapsplice.feature` through the
existing CLI bindings for hanging indents after multibyte titles and mixed
footnote endings. Require `make test` to execute both named scenarios and
compare original untouched slices, output and diagnostics. Changing scalar
width to byte length must break the indentation case. Document differences and
reconcile issue 334 evidence before declaring completion.

## Acceptance and recovery

Use CodeGraph MCP, Rust router, hexagonal architecture, Rust verification and
Verus. Follow the
[developers' guide](../developers-guide.md), [design](../mapsplice-design.md), [fixtures](../rust-testing-with-rstest-fixtures.md)
and [BDD conventions](../rstest-bdd-users-guide.md). Keep infrastructure out
of the domain. Use existing `rstest` tables, `googletest` variant matchers and
`pretty_assertions` for ordered values. Preserve existing snapshots.

Record the approved implementation base with `base=$(git rev-parse HEAD)`.
Resolve concurrent work first. Run `make install-build-tools` then
`make check-build-tools` before compiling. Use Scrutineer, shared Cargo cache
and clean Git environment. From the repository root run this Bash sequence
before changes and after each milestone, changing stage each time. Log focused
and proof commands the same way.

```bash
set -euo pipefail
stage=baseline
suffix="$(get-project)-$(git branch --show-current | tr / -)"
record_gate() {
    local action=$1
    shift
    "$@" 2>&1 | tee "/tmp/$stage-$action-$suffix.out"
}
for gate in fmt check-fmt lint typecheck test markdownlint nixie spelling; do
    record_gate "$gate" make "$gate"
done
git diff --check
git diff --cached --check
git diff --cached --numstat "$base" -- . ':(exclude)docs/execplans/**'
```

Record a semantic red test before each change, implement and refactor. Require
non-empty focused runs and green Rust and table formatting, manifest, ledger,
domain purity, Rustdoc, Clippy, Whitaker, workflow lint, all-target checking,
warmed workspace tests, doctests and Markdown checks.

On a proof host run `make verus-install` once if needed. Require
`record_gate proof make verus` and `record_gate control make verus-selftest`
for each changed kernel and final acceptance. Require actual inclusion, zero
errors and attributable rejection of `smoke_must_fail` with successful
self-test exit. For each kernel mutation require failure of the relevant test
and proof for the intended reason. Restore each mutation and repeat clean
gates. Skips, timeouts and compiler errors do not count. Check CI coverage.
Separate issue 332 effects.

Follow [ADR 0003](../adrs/adr-0003-shared-verified-kernels.md) for identical
executable bodies in ordinary and verified builds. Audit both expansions. Prove
refinement for any separate model. No admissions, assumptions or external proof
bodies. Prefer proptest for broad parser integration and Verus for induction.
Kani adds no necessary bounded claim.

Record pins, revision, witnesses, controls, production call paths, trusted
boundaries and gaps in the [ledger](../verification.md) and
`verus/obligations.toml` per issue 156 and issue 157. Leave unsupported claims
open with obstacle, compensating evidence and follow-up. Include results and
links for issue 333 in the implementation PR. Document ownership, retired paths
and reuse in the design and developers' guide. Link an ADR for substantive
changes. User-facing changes require approval and a users' guide update.

Commit and push each gated milestone. Retain minimized seeds and logs. Revert
published changes in reverse order without rewriting history. Update progress
and decisions at each checkpoint. No owner-only commands. Only the owner may
approve implementation or change scope or budgets.

## Outcomes & retrospective

Draft only. No implementation or verification result is claimed.

## Revision note

Initial prerequisite plan for 9.1.1. Review this contract independently of
wider roadmap migration.
