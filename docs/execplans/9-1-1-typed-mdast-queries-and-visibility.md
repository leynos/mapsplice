# Establish typed mdast queries and visibility (9.1.1)

Status: DRAFT

## Purpose / big picture

A reader must distinguish a real progress item from an identical example inside
a quotation or nested list. Give the next Mapsplice reader a private, read-only
query over the Markdown abstract syntax tree (mdast). Demonstrate the
distinction in library tests on parsed Markdown and compare every ordered match
with an independent path oracle. This step produces no status report.

## Conformance basis

At Mapsplice `144c0b46a7df7ce44333f5454ee1102d3371d34a` on `origin/main`,
[roadmap](../roadmap.md) 5.1.4 is complete. Preserve its mutation boundaries.
9.1.1 remains open.
[Design #346](https://github.com/leynos/mapsplice/issues/346) closed via
[#350](https://github.com/leynos/mapsplice/pull/350). The
[status design](../execplan-status-design.md) remains proposed. Its internal
API, ownership, budgets and release evidence guide this slice. Its examples do
not establish shipped behaviour. Follow the
[Mapsplice design](../mapsplice-design.md), [verification ledger](../verification.md)
and [ADR 0003](../adrs/adr-0003-shared-verified-kernels.md).

- EP-M1 covers pinned access, identity, limits and ordered scope.
- EP-M2 covers heading intervals, projections and opaque examples.
- EP-M3 covers the shared executable proof and evidence for both. The
  manifest `verus/obligations.toml` lists `MDQ-SCOPE` as open against #346.
  Closure of that design issue proves nothing about traversal.

The [coordinate plan](plan-334-share-source-coordinates.md) and
[child access plan](plan-335-share-child-visibility.md) are separate review
layers beneath this one. Issue 333 allows independent implementation. Require
the tested primitives from their first milestones before EP-M1 here. A merged
planning PR alone cannot supply either primitive. Check ongoing implementation
branches before starting any replacement work.

## Constraints

Only the owner can approve implementation or change scope, budgets, trust or
semantics. Record explicit approval and change status before starting. No
owner-only command is required. Leave the roadmap unchanged during planning.

Exclude status recognition, reserved-token errors, counts, `EP-COUNT`, JSON,
CLI, file and stdin limits, release and
[Ishiban #208](https://github.com/leynos/ishiban/issues/208) integration. These
follow in 9.1.2 with #338 and #340, the 6.2.1 envelope and external 7.1.1
identity. Leave roadmap inspection and edit migration with 9.1.3 and #161,
additional conventions with 9.1.4, and selectors, macros and publication
deferred per the [grammar assessment](../mdast-query-grammar.md). Do not change
the parser, renderer, validation rules, diagnostics or pin.

## Context and orientation

The planning branch is `9-1-1-typed-mdast-queries-and-visibility`. Recheck the
merge base, roadmap, manifest and issue state before work. Use CodeGraph MCP
for navigation. The Wyvern survey found these ownership boundaries.

- [#335](https://github.com/leynos/mapsplice/issues/335) is open. Compare
  `src/roadmap/ops/dependency_containers.rs`, `export/requires.rs` and
  `footnote_rules/labels.rs` under `src/roadmap/`. Dependency scans can enter
  quotes and labels. Footnote discovery enters definitions. Neither policy
  selects ExecPlan evidence. Qualify shared structural access only.
- [#334](https://github.com/leynos/mapsplice/issues/334) is open. Reuse its
  checked line starts and sorted coordinate advancement from the roadmap
  source-span kernel, `source_location.rs` and `source_location_alignment.rs`.
  Preserve decoded alignment for existing callers. Neither open ticket
  guarantees that its primitive has landed. If absent, record the missing
  contract and obtain the small change under its owning issue before use.
  Resume at its tested revision without waiting for wholesale migration. Do not
  implement sibling tickets or duplicate their helpers here.
- `src/roadmap/parse/mod.rs` supplies the parsing precedent.
  `parse/checklist.rs` imposes roadmap-specific head rules. Reusing those rules
  would lose ordinary bullets. Existing anchor enumeration and
  `tests/support/oracle_tree.rs` concern roadmap structure. A query oracle
  needs arbitrary child paths and independent opacity labels.

Review the [developers' guide](../developers-guide.md), especially section 8,
and the [documentation style guide](../documentation-style-guide.md). Apply the
[complexity guide](../complexity-antipatterns-and-refactoring-strategies.md)
to separate cursor, policy and projection. Use the
[injection guide](../reliable-testing-in-rust-via-dependency-injection.md) for
explicit inputs, the [fixture guide](../rust-testing-with-rstest-fixtures.md)
and [BDD guide](../rstest-bdd-users-guide.md) for shared examples, and the
[doctest guide](../rust-doctest-dry-guide.md) for executable documentation. The
[users' guide](../users-guide.md)
and [configuration guide](../ortho-config-users-guide.md) bound unchanged
application behaviour.

The #301 plan budgeted 900 net code lines, 80 configuration and 500 prose. The
[1.2.3](1-2-3-diagnose-requires-keywords-with-no-recognizable-anchors.md)
records extra alignment, oracle and scaling work after review. Neither gives a
comparable cursor proof estimate. Budget that work explicitly below.

## Tolerances (exception triggers)

Proposed ceilings for owner approval, in net lines against the recorded
implementation base after prerequisites land. Stage intended files first. Run
`git diff --cached --numstat "$base" -- . ':(exclude)docs/execplans/**'`. Count
additions minus deletions once per whole file. Exclude all ExecPlans from every
size measure. Include generated files. No cross-category offsets.

- Code including tests, fixtures, proof and scripts gets 2,600 lines. Allow
  600 for queries, 850 for tests, 900 for proof and 250 for integration.
- Configuration gets 100 lines for manifest metadata and spelling patterns,
  including 30 spare. No dependency, toolchain or workflow change.
- Documentation gets 350 lines for design, guides, ledger and roadmap,
  including 75 spare. Keep each code file within 400 lines.

Before exceeding any limit, adding public surface, changing an upstream
contract or weakening a proof, stop. Record measured impact, alternatives and
trade-offs in the decision log and await explicit owner direction.

## Risks

A generic walk can leak examples. Assert both a live neighbour and a hidden
candidate. Filtering can erase a section terminator. Compute intervals on
original slices. Parser allocation, recursion and destruction precede or
outlive query limits. Do not promise process isolation. A disconnected model
can verify while the cursor fails. Require shared bodies and mutations.

## Progress

- [x] (2026-12-31 14:55Z) Checked base, prerequisites, design and proof gap.
- [x] (2026-12-31 14:56Z) Incorporated Markdown and proof expert review.
- [ ] Obtain explicit owner approval.
- [ ] EP-M1. Qualify access and bounded traversal.
- [ ] EP-M2. Demonstrate visible sections and typed projections.
- [ ] EP-M3. Verify the shared implementation and reconcile evidence.

## Surprises & discoveries

The [pinned source](https://docs.rs/markdown/1.0.0/src/markdown/mdast.rs.html)
exposes children even for footnote definitions and both JSX element kinds.
Structural access alone cannot define eligibility. Both assertion libraries and
all selected test frameworks already appear in `Cargo.toml`.

## Decision log

- 2026-12-31. Count hidden nodes during admission. Prune them only during
  selection. Otherwise a quotation bypasses the document budget.
- 2026-12-31. Retain owned bounded paths because a borrowed mutable stack
  cannot preserve a previous match across iterator advancement.
- 2026-12-31. Gate the private module declaration with `cfg(test)` until
  9.1.2 supplies the first consumer. Keep one executable implementation. Avoid
  unused production code, lint exemptions and an accidental public API.

## Verification plan

### Abstract model and contracts

Take a finite ordered tree with root path empty. Append the zero-based original
child index at each edge. Paths identify occurrences even when text and offsets
coincide. Lexicographic order, prefix first, defines preorder. For a scope,
exclude its start. Immediate mode admits one edge. Recursive mode admits strict
descendants. Restrict the first edge to the selected half-open sibling
interval. A path qualifies if every intervening ancestor permits descent and
its own policy permits emission. Apply kind and attribute filters to this set.
Return its sorted sequence, one occurrence per path per scope. Overlapping
scopes are independent. Hiding a parent never reparents a child. Emission and
descent are independent decisions.

For heading index i at depth D, the section contains following siblings j for
which every heading in (i, j] is deeper than D. Direct blocks additionally
require no intervening or terminal heading. Thus a peer or shallower heading is
excluded, a deeper heading belongs only to the full interval and a nested
quotation heading changes neither. An empty suffix is valid.

An item projects its first child only if that child is a paragraph. Preserve
absence. Checklist membership requires a present Boolean. Only then can
unchecked mean false. Keep original source spans distinct from rendered text.
Missing positions, reversed ranges, non-boundary bytes and out-of-range ends
fail a requested projection. Offset zero is valid. Any error invalidates the
collected answer, even after matches. Empty success and refusal differ.

### Provisional proof obligations

Given faithful finite child slices, node tags and heading depths, establish
these properties for arbitrary admitted shapes. The adapter must supply the
same path, index, length and tag as the borrowed node. Check index and range
preconditions before access. Translate machine counts exactly to mathematical
indices and prove advances cannot wrap.

1. Admission accounts for each physical node once including root, regardless
   of opacity. Crossing either bound cannot yield an admitted query.
2. Relate each stack frame to its parent path and remaining sibling range.
   Pending ranges expand to the unvisited preorder suffix. Show that emitted
   prefix followed by eligible pending paths equals the independent sequence
   above initially and after advance, push, prune and pop. A pop removes an
   empty range. A prune discards only ineligible descendants. Decrease first
   remaining structural nodes, then empty-frame work on pops. Exhaustion gives
   soundness, completeness, uniqueness and order.
3. Prove the first stopping index implements the intervening-depth predicate
   by maintaining the property of the scanned prefix and showing minimality at
   exit. Relate direct and full bounds before applying filters. Establish that
   the actual policy excludes quoted paths even with live-shaped items.
4. Refusal is terminal. Show successful exhaustion requires no failed budget
   transition. Exhibit empty, peer, nested, live, pruned and overflow inputs
   satisfying the premises. Never require the expected output as a premise.

Use Verus for this compositional cursor, interval and policy reasoning. Refine
the statements when verification conditions are known. No assumptions,
admissions, external proof bodies or weakened checks. Kani over tiny trees
would duplicate sampled coverage without establishing the general relation. Use
proptest for the executable bridge and real fixtures for parser fidelity,
positions, checkbox classification and error propagation. Do not prove the
parser, diagnostic formatting or test infrastructure. Borrow-checker posture is
unknown. No proposed interface depends on a particular analysis mode.

## Plan of work

### EP-M1 Qualify access and bounded traversal

Confirm the prerequisite revisions with
`gh issue view 335 --repo leynos/mapsplice` and
`gh issue view 334 --repo leynos/mapsplice` and inspect their actual callers.
Record the base with `base=$(git rev-parse HEAD)` before implementation. Use
`markdown = "=1.0.0"`, `to_mdast` and `ParseOptions::gfm()` once per fixture.
Add private `src/mdast_query/mod.rs` from `src/lib.rs`. Borrow child slices,
treating absent children as empty. Compare child order and identity with
variant fields, including leaves, tables, definitions, links and both
constructed JSX kinds. Leave mutable qualification to #335.

Use an iterative whole-tree admission pass before exposing scopes. Accept
65,536 nodes including root and depth 128 with root zero. Reject 65,537 or 129,
independently, including excess inside a quote following a live match.
Construct wide and deep trees directly. Keep one sibling cursor per active
level, never a frontier of all siblings. Keep path length within depth.
Implement fallible children and descendants with the shared transition boundary
described above. No recursive search or global deduplication.

Run `cargo test --locked --lib mdast_query::traversal` for `rstest` limits,
empty scopes, all four policy pairs, siblings, duplicate labels, overlapping
queries and retained paths. Run
`cargo test --locked --lib mdast_query::oracle`. Generate labelled ordered
trees with proptest, depth up to six, up to four children per node and a total
cap of 128 nodes. Record index vectors and independent flags during generation
before constructing nodes. Sort vectors, check strict prefixes against the flag
table and compare complete sequences including multiplicity. Never call the
cursor or production eligibility predicate for expectations. Reversing siblings
or promoting a pruned child must fail. Save the minimized seed. Pass the common
gates. This leaves tested generic traversal without ExecPlan selection.

### EP-M2 Select visible sections and project items

Add typed heading, section, list, item and checklist views in the private
module. Preserve absolute indices in subslices. Match trimmed single text
labels case-sensitively and distinguish missing, unique and multiple matches.
Compute both bounds before filtering. Keep root preamble paragraphs and root
headings accessible. Only direct lists, immediate items and first paragraphs
can supply progress evidence. Expose all items before checkbox filtering so
9.1.2 can diagnose reserved plain bullets. Allow explicit inline code and raw
title slices without searching destinations or example prose.

Use `tests/fixtures/mdast_query/` for new Markdown inputs. Bind a proposed
`tests/features/mdast_query.feature` via `rstest-bdd` inside the library test
module. Run `cargo test --locked --lib mdast_query::visibility` including the
scenarios and `cargo test --locked --lib mdast_query::projection`. Require the
following results.

- `progress.md` includes a live checked and unchecked pair, an ordinary
  bullet, a nested duplicate and another direct list after a quotation
  containing a heading. Only direct checkboxes project. Nearby example prose
  cannot hide a live item. A non-paragraph first child yields absence even with
  a later paragraph.
- `opaque.md` pairs live controls with quoted, fenced, indented code, raw
  HTML block, table, definition, link destination and subheading examples.
  Assert parsed kinds and candidate content before testing exclusion. Construct
  JSX separately. Do not promise that arbitrary HTML delimiters hide Markdown
  parsed as live siblings.
- `sections.md` covers adjacent, duplicate, hidden peer, skipped depth,
  shallower and final headings. Extend the oracle command from EP-M1 with
  generated depths and the intervening-heading definition. Removing a peer
  before computing the interval must leak a sentinel and fail.
- Generate LF and CRLF from `positions.md` containing tabs, multibyte text,
  escapes and entities. Check sorted starts in one pass against hand-marked
  original bytes including EOF and #334 terminator cases. Inject missing and
  invalid positions after a valid match. Require a typed failure without a
  successful prefix. Preserve source bytes throughout.

Use `googletest` matchers for variants and `pretty_assertions` for ordered
vectors with diagnostics. Re-run EP-M1 and common gates. This leaves the full
private query callable by library tests. No report format exists for new
`insta` snapshots or CLI end-to-end scenarios until 9.1.2.

### EP-M3 Verify the cursor and close the library task

Use ADR 0003's `verified_function!` sharing pattern under `src/mdast_query/`
and include the verified expansion in the existing `verus/lib.rs` proof suite.
Audit both expansions for identical executable branches, conversions and
effects. Verify the composed driver over the cursor transitions, including the
actual policy and refusal paths. A separate tree model or proofs of isolated
steps alone do not suffice. Trace library scenarios through those bodies and
document the residual parser and slice correspondence boundary.

Run all focused commands and common gates, then the proof gates below.
Individually change the peer comparison from `<=` to `<` and allow quote
descent in the shared body. For each, require `make verus` to reject the
relevant obligation and the visibility command to fail on its sentinel. Restore
each change before the next and rerun clean acceptance. A compile failure,
unrelated assertion or timeout supplies no negative evidence.

Record results in this plan. Keep `MDQ-SCOPE` open in the manifest alone until
9.1.2 removes the test gate, traces the public status call and repeats both
mutations through the CLI as required by the ledger. Do not add a proved claim
row prematurely. Leave `EP-COUNT` untouched.

Document private ownership, proof-driven representation and permitted reuse in
the status design, link from the Mapsplice design and record test and proof
conventions in the developers' guide. For substantive departures obtain
approval and link a new ADR per the style guide. Update the users' guide only
if approved user behaviour changes. Reconcile all discoveries, then mark only
9.1.1 complete with its evidence and rerun documentation and ordinary gates on
the final candidate.

## Concrete steps and acceptance

From the repository root, use Bash with the shared Cargo cache and managed
compiler admission. Use the repository's clean Git environment. Assign the
sequential gate run to Scrutineer. Use a distinct action for each invocation,
including red tests, mutations and restored runs.

```bash
set -euo pipefail
suffix="$(get-project)-$(git branch --show-current | tr / -)"
record_gate() {
    local action=$1
    shift
    "$@" 2>&1 | tee "/tmp/$action-$suffix.out"
}
record_gate install make install-build-tools
record_gate tools make check-build-tools
```

Run the common suite before and after each milestone. Add the smallest failing
test with a compilable interface first. Record the expected semantic failure
separately, implement, refactor and repeat. For example,
`record_gate m1-green cargo test --locked --lib mdast_query::traversal`.
Require non-zero matching test counts and zero failures on green runs. Inspect
complete logs. A pipeline failure must stop the run.

```bash
stage=m2-final  # Change for each run.
for gate in fmt check-fmt lint test markdownlint nixie spelling; do
    record_gate "$stage-$gate" make "$gate"
done
git diff --check
git diff --cached --check
```

Inspect formatter changes. `make check-fmt` checks Rust and Markdown tables.
`make lint` checks ledger, manifest, domain purity, Rustdoc, Clippy, Whitaker,
YAML and Actions. `make test` warms nested compilation, runs workspace targets
with all features via nextest or Cargo and runs doctests. Preserve existing
snapshots.

At each milestone run `cargo test --locked --test roadmap_parse_structure` and
`cargo test --locked --test roadmap_golden` through the logger. Check anchor
round trips and the golden `c3_anchorless_requires_warning` target, fragment,
expected bytes and warning stream. Keep malformed map and invalid anchor
rejection separate from syntax parsing and successful rewrite. Run
`cargo test --locked --test roadmap_parse` for located diagnostics and
`parse_anchor_rejects_invalid_forms` returning `InvalidAnchor`. In the golden
suite require `f5_malformed_grammar_failure` to return `InvalidRoadmap` for
delete at 1 and `f5_missing_anchor_in_place_failure` to return `MissingAnchor`
for delete at 99. Both targets must stay byte-identical. Do not reinterpret
query absence as validation or authorize a write.

On a proof-capable host run `make verus-install` once if needed, then
`record_gate m3-proof make verus` and
`record_gate m3-control make verus-selftest`. Require the pinned runner, actual
inclusion of the new obligations, zero verification errors and attributable
rejection of `smoke_must_fail` with successful self-test exit. Record revision,
pins, witnesses, trusted boundaries, outcomes and log paths. Missing tooling,
skipped checks and timeouts leave acceptance outstanding.

## Interfaces and dependencies

Keep the pure borrowed query internal to Mapsplice. No new port, tree copy,
crate, environment read or filesystem adapter. Follow the CodeGraph MCP,
hexagonal architecture, Rust router, Rust verification, Kani, Verus and
ExecPlans skills. Firecrawl confirmed the pinned child surface. Future
consumers may reuse traversal only with an explicit visibility policy.

## Idempotence and recovery

Keep each milestone a gated, pushed rollback point. Use the repository
checkpoint CI convention within a milestone. Preserve failed seeds and logs,
remove only deliberate mutations and rerun the affected checks. Revert
published changes with new commits in reverse dependency order. Never reset
shared history or overwrite unrelated edits. Reopen the roadmap item if rolling
back accepted behaviour. Restore no data because queries never write.

## Outcomes & retrospective

Planning only. Approval, implementation, executable evidence and proof remain
outstanding.

## Revision note

The initial draft links both prerequisite plans, separates structural admission
from visibility and reserves the production linkage claim for the first public
consumer after expert review.
