# Share Markdown child access and dependency visibility (#335)

Status: DRAFT

## Purpose / big picture

A dependency inside a link label must be seen and rewritten in order while a
bold keyword inside a footnote definition stays untouched. Qualify the
structural access required by [9.1.1](../roadmap.md) and give dependency
consumers one policy without imposing it on ExecPlan evidence.

## Conformance basis

At Mapsplice `144c0b46`, [#335](https://github.com/leynos/mapsplice/issues/335)
and [#333](https://github.com/leynos/mapsplice/issues/333) separate access from
recognition (#161), rewriting (#162) and export (#167). The
[coordinate plan](plan-334-share-source-coordinates.md) sits below this one for
review only. The workstreams are independent. Issue 336 needs the citation
policy. Preserve nested footnotes from PR 308 and reference forms from PR 309.
Leave generic query adoption to 9.1.3 after the 9.1.2 reader.

## Context and orientation

Under `src/roadmap/`, compare `ops/dependency_containers.rs` and
`ops/dependency_walker.rs` with `export/requires.rs` and the separate
`footnote_rules/labels.rs`. Read and edit enumerate similar containers.
Definition collection deliberately enters definitions. The
[pinned source](https://docs.rs/markdown/1.0.0/src/markdown/mdast.rs.html)
provides shared and mutable children even for JSX and definitions. Reconcile
the separate implementation worktree before starting. Preserve unpublished
work, adopt any landed primitives and verify remaining gaps.

## Constraints

Wait for owner approval. No change to grammar, JSON version or bytes,
unsupported-format errors, authored markup, public API or dependencies. Do not
implement the ExecPlan reader, migrate to a selector engine or claim
recognition and rewrite proofs from a visibility result.

## Tolerances (exception triggers)

The issue 301 reference-form plan budgeted 900 net code lines. No comparable
budget revision for a verified traversal was identified. Allow 2,200 net code
lines (450 owner and adapters, 750 tests, 800 proof and 200 reserve), 100
configuration lines (70 manifest and 30 reserve) and 300 prose lines (250
policy, guides and ledger plus 50 reserve). Count staged additions minus
deletions per whole file against the implementation base. Include generated
files. Tests, fixtures, proofs and scripts count as code. Exclude all
ExecPlans. No offsets across categories. Keep code files within 400 lines.
Before exceeding limits or changing behaviour stop, log alternatives and
trade-offs and seek owner approval.

## Risks

Read and write can agree on the same error. Require an independent path oracle.
Mutating a parent could invalidate paths. Restrict changes to eligible leaf
content and preserve sibling order and arity.

## Progress

- [x] (2026-12-31 15:00Z) Compared pinned access, exclusions and proof scope.
- [ ] Obtain explicit owner approval.
- [ ] EP-M1. Qualify the structural boundary.
- [ ] EP-M2. Verify shared dependency traversal and consumer parity.

## Surprises & discoveries

The pinned accessor exposes a wider tree than dependency processing needs. An
empty container and a leaf can both yield an empty traversal.

## Decision log

- 2026-12-31. Keep the structural child slice available independently of
  dependency policy. This permits 9.1.1 to prune quotations and definitions
  even though dependency scans enter quotations.

## Verification plan

Model a finite ordered tree with unique original index paths and tagged leaves.
Specify eligible paths by direct variant fields and independently labelled
ancestors, sorted lexicographically with prefixes first. Include quotes,
eligible nested blocks, tables, formatting and visible link labels. Exclude
destinations, code, HTML, JSX attributes and citation definitions. Preserve
existing JSX child rules explicitly. Treat definition discovery as a different
operation. Record every pinned variant and its action.

Given faithful immutable and mutable child order and node tags, show the
production decision agrees with the independent policy by variant. Prove that
consumed paths followed by pending eligible subtrees always equal the specified
sequence. Induct on remaining nodes and pending frames. Advancing a sibling
partitions disjoint path ranges, descending preserves order and pruning removes
no eligible path. Exhaustion gives exact-once emission and opaque exclusion.
Connect both adapters to the same executable decisions and transitions.
Preserve path identity under content-only edits. Limit the proof to the
verified projection where borrow mechanics remain tested. Exhibit visible and
hidden twins, empty containers and nested siblings. Mutating footnote descent
must fail both proof and real tests.

## Plan of work

### EP-M1 Qualify child access

Use `markdown` 1.0.0 `Node::children()` and `children_mut()` through thin
borrowing adapters. Prefer direct access over wrappers that add no contract.
Exercise an existing production caller. Compare both accessors with direct
variant fields, including empty versus absent children. Tag a selected mutable
child and verify the corresponding original node alone changed.

Run `cargo test --locked --lib dependency_visibility` for new tables and
`cargo test --locked --lib node_children` for existing JSX coverage. Use GFM
Markdown for real containers and construct both JSX kinds explicitly. Cover
footnotes, tables, nested lists, emphasis, links and leaves. A skipped or
swapped child must fail. Run common gates. Record which structural primitive
9.1.1 can consume independently of dependency migration.

### EP-M2 Share the policy and verify both paths

Put one private decision and traversal owner beside the roadmap walker. Use the
same transitions for inspection, location and editing. Preserve cross-node
groups, marker provenance, order and unsupported formatted keyword errors. Keep
label discovery separate. Remove duplicate container tables, moving their tests
to the owner without losing the JSX cases. Extend the Verus suite with the
shared policy and traversal bodies.

Run `cargo test --locked --lib dependency_visibility` with proptest generating
nested tagged trees. Compare read and write sequences with the independent
oracle, including repeated text at distinct paths. Assert one rewrite per
selected eligible tag, zero elsewhere and identical excluded subtrees. Reject
reversed siblings and double edits. Run common and proof gates.

Use one proposed `tests/fixtures/golden/dependency_visibility/` input with
nested footnotes, a bold keyword inside a definition, table, link label,
formatting and live dependency. Exercise inspection, a renumbering edit and
export via existing bindings and an `rstest-bdd` scenario in
`tests/features/mapsplice.feature`. Compare ordered dependency locations, exact
edited bytes, preserved opaque source and exact version 5 JSON. Include an
unsupported visible formatted keyword as a separate error case. Run
`cargo test --locked --test roadmap_export` and
`cargo test --locked --test roadmap_golden`. Require `make test` to execute the
new scenario. Preserve `c3_requires_outside_dependency_text_no_warning`,
`f5_malformed_grammar_failure` and `f5_missing_anchor_in_place_failure`.
Distinguish parse errors, missing anchors and valid rewrites. Failures must
leave target bytes unchanged. Reconcile all consumers and issue 335 evidence.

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
