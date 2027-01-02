# Read milestone status from one ExecPlan

## Status and scope

- **Status** — Proposed for
  [#346](https://github.com/leynos/mapsplice/issues/346). The example JSON is
  available now. The command is planned.
- **Scope** — Read-only Markdown queries and a versioned projection of one
  ExecPlan's declared milestones and completion evidence.
- **Audience** — Mapsplice maintainers and Ishiban collector developers.
- **Precedence** — The [roadmap](roadmap.md) governs phase 9 delivery and
  the [users' guide](users-guide.md) governs released behaviour. The
  [phase 6 design](validation-and-agent-output-design.md) defines shared exit
  classes and diagnostic envelopes. The
  [renumbering design](execplan-renumbering-design.md) governs plan identity.
  Individual ExecPlans govern implementation steps within that scope.

## Design goal

A Building task with two checked records for four required declarations can show
`2 / 4 milestones complete`. This measures what one revision of the plan says.
It establishes nothing about correctness, approval, merge or deployment.
[Ishiban #208](https://github.com/leynos/ishiban/issues/208) owns association,
freshness and display. Mapsplice receives just the document. No GitHub link,
checkout, plan rename, model inference, mutation or agent action is involved.

## From Markdown to facts

Expose a pure library entry point
`execplan::status(source: &str) -> Result<Report, StatusError>`. Validate the
byte limit even for library callers. Parse once with the pinned `markdown` 1.0.0
`to_mdast` and `ParseOptions::gfm()` as in `src/roadmap/parse/mod.rs`. Keep
parser failures distinct from a successfully parsed document outside the
supported profile. A borrowed query extracts ordered facts. A pure reducer
joins them, returning either a determinate report with counts or an unavailable
reason with diagnostics. Only the CLI adapter handles input, exit mapping and
JSON. No domain type needs a file handle or a serializer.

### The internal mdast-query API

Use a private Rust module `mdast_query`. The pinned
[`Node`](https://docs.rs/markdown/1.0.0/markdown/mdast/enum.Node.html) offers
`children() -> Option<&Vec<Node>>`, `children_mut()` and optional `position()`
and `position_mut()`. Borrow slices, treating absent children as empty. Keep a
missing position distinct from the beginning of the file. Neither mutable
accessor is needed by this reader.

The proposed signatures below illustrate composition. A view borrows the
document, sibling index and path. A section borrows a range in one sibling
slice. A step takes one scope and yields ordered matches. Each iterator item
can fail on a budget or position error.

```rust
let progress = root.children(policy).headings(Level::H2).named("Progress").unique()?;
let entries = progress.section().direct_blocks(policy).lists().items().checklists();
let checked = entries.filter_checked(true).project(|item| (item.position(), item.first_paragraph()));
```

- `children` yields immediate children. `descendants` excludes the start,
  using an explicit stack of sibling cursors for left-to-right preorder. Each
  reachable path occurs once per scope. Multiple overlapping scopes are
  separate queries. No global deduplication by text or offset occurs.
- A policy decides independently whether to emit and whether to descend at
  each path. Pruning never promotes descendants to siblings. Kind filters
  refine the borrowed node type before testing attributes. For example,
  `checklists` retains only list items with `checked: Some(bool)`, so
  `filter_checked(false)` cannot select ordinary bullets. Projections may
  borrow text or request a checked source location. The status reader stops at
  `items()` and checks every first paragraph for a reserved prefix before
  filtering. A reserved item without a checkbox gives `invalid_record`.
  Preserve both checkbox values on valid records.
- A heading of depth D opens the following sibling interval up to, excluding,
  the first heading of depth at most D or the slice end. Determine boundaries
  before filtering. Deeper headings belong to that interval. Direct blocks end
  at the first deeper heading. A heading inside a quotation cannot close a root
  section. There is no native section node.
- The ExecPlan policy inspects root headings and preamble paragraphs, and
  only direct lists, their immediate items and first paragraphs for evidence.
  It never searches nested lists, quotations, definitions, examples under
  subheadings, tables, code blocks, raw HTML nodes or JSX. Inline code is
  available explicitly as an ID or title component. Links in titles retain
  their source spelling. Link targets and example text are never searched. A
  live-shaped item directly under Progress is live even if nearby prose calls
  it an example. Fence examples or place them under another heading.

[`indextree`](https://docs.rs/indextree/) provides arena indices and
[`ego-tree`](https://docs.rs/ego-tree/) provides ordered traversal with parent
and sibling links. Both would require another representation and a mapping back
to positions. Slice cursors need neither. Keep the typed builder and defer a
selector language per the [grammar assessment](mdast-query-grammar.md).
Consider a separate crate only when another project needs this same API and can
test its stability across parser releases.

### Production ownership

Coordinate with [#333](https://github.com/leynos/mapsplice/issues/333). These
shared owners are planned. If absent, land the necessary small primitive with
its owning issue before use. Do not fork it or wait for every caller to migrate.

- [#335](https://github.com/leynos/mapsplice/issues/335) owns dependency
  visibility and thin read/write access. Today
  `src/roadmap/ops/dependency_containers.rs` and
  `src/roadmap/export/requires.rs` enumerate containers. Both enter quotes and
  link labels and skip citation definitions. By contrast,
  `src/roadmap/footnote_rules/labels.rs` uses generic children to enter
  definitions. Share structural access, keep those policies separate.
- [#334](https://github.com/leynos/mapsplice/issues/334) owns the verified
  line-start kernel and coordinate advancement in
  `src/roadmap/source_location.rs` and `source_location_alignment.rs`. Validate
  original UTF-8 byte offsets and project sorted starts in one pass. Never
  normalize line endings first. The coordinate kernel is `sorted_positions`,
  `advance_coordinate` and `classify_terminator` in
  `src/roadmap/source_span_kernel.rs` and its `source_coordinate_*` macro files;
  `location_at` and `fold_offsets` in `src/roadmap/source_location.rs` are its
  access boundary, and `src/roadmap/source_location_alignment.rs` stays
  adapter-owned for decoded-to-raw alignment. The `LineAdvance` and
  `ColumnWidth` conventions are chosen at each adapter call site.
- [#338](https://github.com/leynos/mapsplice/issues/338) owns the bounded
  reader and `src/fs.rs` capability resolution.
  [#340](https://github.com/leynos/mapsplice/issues/340) owns checked output
  growth including framing. Use those primitives at the CLI boundary.

Migrate read-only formatted keyword inspection first, then compare the mutable
visitor against the same tagged trees. Preserve cross-node groups, marker
provenance, excluded bytes, unsupported formatting errors and edit order.
Switch one caller at a time only on identical edit, inspection and
[roadmap export](roadmap-export-format.md) fixtures, then delete superseded
paths. Keep export version 5, byte-first drift checks and rendering unchanged.

## Profile 1

The following observations motivate the narrow grammar.

- GitHub App transport[^1] has timestamped, backticked records,
  preliminary tasks and a heading ending in
  `(post-approval, optional prototype)`. Its checked probe is visible but
  excluded. Four required milestones count.
- Issue-to-Prompt Studio[^2] omits the timestamp on ID records. Its
  work section explicitly describes six milestones. The probe lacks an optional
  marker, so all six count. Zero is an ID suffix, not a policy.
- Khufu 1.2.1[^3] has a plain `EP-M1.` check and narrative work
  description but no declaration heading. Return `unsupported`.
- [Initial Mapsplice plan](execplans/initial-tool.md) has Progress and
  `Status: COMPLETE` but no milestone IDs. Return `no_milestones`.

[^1]: <https://github.com/leynos/ishiban/blob/main/docs/execplans/github-app-transport.md>
[^2]: <https://github.com/leynos/ishiban/blob/main/docs/execplans/issue-to-prompt-studio.md>
[^3]: <https://github.com/leynos/khufu/blob/main/docs/execplans/roadmap-1.2.1.md>

### Recognition

Use case-sensitive names and ASCII spaces or tabs for token gaps. Match root
level-two headings with a single trimmed text label. Read the optional
`Status:` line at the start of a root paragraph before the first level-two
heading. Preserve the trimmed remainder of that line verbatim. It cannot
override evidence. An empty value is malformed and multiple values ambiguous.

1. Declarations are root level-three headings in `Plan of work`. The first
   token is `EP-M` plus one to six ASCII decimal digits without leading zeros
   except zero itself, plain or in one inline code span. Require a gap then a
   non-empty title. Take trimmed original inline source after the gap,
   excluding heading syntax. Strip a gap followed by terminal `(optional)` or
   the transport plan's exact terminal `(post-approval, optional prototype)`
   and mark that row optional. Reject a title empty after stripping. All other
   titles are required. No keyword inference.
2. Evidence is a GFM checkbox in the direct blocks of `Progress`. After
   optional timestamp `(YYYY-MM-DD HH:MMZ)` and a gap (decimal shape only),
   require the same leading ID, optional full stop, then end or a gap. The
   checkbox asserts the whole ID. Ignore trailing narrative including
   continuation lines and references. Use separate nested tasks for substeps. A
   split record for the same ID cannot establish completion by accumulation.
3. Ignore unrelated entries including approval, verification and prose
   mentioning an ID later. Reserve an initial plain or inline-code `EP-M`
   prefix in either slot. Invalid tokens, missing titles or a reserved record
   without a checkbox are malformed. Before ignoring a non-match, check the
   first line for one leading parenthesized group starting with four digits and
   a hyphen, ending at the first closing parenthesis. If a gap and a reserved
   ID prefix follow this group but the timestamp does not match rule 2, return
   `unsupported` with `unknown_timestamp` at the item. Never search arbitrary
   prose for an ID.

### Reconciliation and failure precedence

Evaluate in the following order. Within a rule take the earliest offending node
in source order. Return one diagnostic for an unavailable result.

1. Repeated canonical sections or status lines yield `ambiguous` with
   `duplicate_section` or `duplicate_status`. Invalid reserved syntax yields
   `malformed` with `invalid_declaration`, `invalid_record` or `empty_status`.
   Apply `unknown_timestamp` next, before joining or counting.
2. Without declarations, a leading ID record or a level-three ID heading
   outside the work section yields `unsupported` with `unknown_layout`.
   Otherwise a recognized Progress or work section yields `no_milestones` with
   `no_declarations`. Neither section yields `unsupported`.
3. With declarations, absent Progress yields `incomplete` with
   `missing_progress`. A present empty Progress section is valid.
4. Join by exact ID in declaration order. Duplicate declarations, repeated
   same-value records, opposing records and orphan records yield `ambiguous`
   with `duplicate_id`, `duplicate_record`, `conflict` and `orphan`
   respectively. Diagnose the second occurrence against the first. Never choose
   a winner by timestamp.
5. A checked match is `complete`, an unchecked match `open`, and absence
   `unrecorded`. Count each required declaration once and only its checked
   match towards completion. An optional-only plan yields `no_milestones` with
   `no_required`. Otherwise return `determinate`, even at zero complete.

Recompute from scratch per revision. Added IDs enter immediately, removed IDs
leave immediately, and stale records for removed IDs block a ratio. Splitting a
milestone requires fresh declarations and evidence. Reusing an ID for new work
cannot be detected from a single document. Plan naming under
[#319](https://github.com/leynos/mapsplice/issues/319) and the mapping in
[7.1.1](execplan-renumbering-design.md) remain external to this local join.

## Consumer contract

Use `mapsplice execplan status --format json FILE` with exactly one regular
file or `-` for stdin. No directory search or implicit configuration reads.
When phase 6.2.1 lands, route global `--json` to this same projection. Follow
the [phase 6 envelopes](validation-and-agent-output-design.md) from the first
release without waiting for unrelated command migrations.

Exit 0 writes one report on stdout and nothing on stderr, including for
unavailable states. Serialize UTF-8 with two-space indentation, field order as
in the examples and one final LF. Omit no keys. Never include a path, clock,
hash or locale-dependent text. Check the exact kind and string `schema_version`
before decoding. Reject unknown versions, shapes, enum values, duplicate keys
and inconsistent counts. Any shape or semantic change increments this command's
version independently of roadmap export.

- [Building input](examples/execplan-status/building.md) and
  [report](examples/execplan-status/building.json) define the determinate shape.
  `plan_status` is a string or null. Each milestone has a string ID and title,
  boolean `required`, completion enum, declaration start and zero or one
  evidence objects containing a boolean and item start. Locations are one-based
  line and column of the heading or list marker. Count UTF-8 bytes with
  four-column tab stops and CRLF as one line break. Counts are non-negative
  integers with `completed <= total` and positive total. Diagnostics are empty.
- [Conflicting input](examples/execplan-status/ambiguous.md) and
  [report](examples/execplan-status/ambiguous.json) define every unavailable
  shape. Keep any unique valid plan status, use null counts and empty rows. The
  diagnostic has a stable code, primary and related start (each null when
  absent) and fixed English repair hint. Use the first declaration for
  `no_required`, the orphan record for `orphan` and the first unexpected ID for
  `unknown_layout` if present. Consumers branch on codes, never prose.

Compare the [date-only record](examples/execplan-status/unsupported.md) and
[its diagnostic](examples/execplan-status/unsupported.json) with
[an incidental reference](examples/execplan-status/zero.md) and
[its zero count](examples/execplan-status/zero.json). Include both pairs in
file and stdin golden tests.

The following executable example runs today from the repository root with `jq`.
In the delivery slice, pipe the command's successful stdout through the same
filter and compare the complete output bytes with the fixture. This illustrates
rendering after validation.

```sh
jq -er '
  select(.kind == "mapsplice.execplan_status" and .schema_version == "1"
         and .state == "determinate" and .counts.total > 0)
  | "\(.counts.completed) / \(.counts.total) milestones complete"
' docs/examples/execplan-status/building.json
```

Failures before writing produce empty stdout and one phase 6
`mapsplice.diagnostic` on stderr. Use exit 1 for invalid UTF-8, parser or limit
refusal, 2 for usage, 3 for I/O and 4 for internal invariants such as invalid
parser offsets. Use codes under `mapsplice::execplan::` with suffixes `utf8`,
`parse`, `limit`, `usage`, `io` or `invariant`. A failed write may leave a
prefix. Discard both streams as evidence on any non-zero exit, interruption,
truncated frame or transport failure.

### Budgets and distribution

The four surveyed inputs span 24,582 to 72,162 bytes. Start with 256 KiB input.
Read actual bytes to EOF with a separate overflow probe at capacity. Retry
interrupted reads, handle short reads and never parse a prefix. After parsing,
reject above 65,536 nodes, nesting depth 128 (root zero), 1,024 declarations or
4,096 candidate records, or above 1,024 UTF-8 bytes per title or status. Bound
pretty output to 1 MiB including escapes and LF, diagnostic stderr to 8 KiB.
Check before appending, buffer before writing and use a fixed small limit error
on overflow. These ceilings are independent. A legal input can exceed the
output budget. Test exact and one-over cases. Tree admission does not bound
parser allocation, recursion or destruction. Stress deep inputs before release
and require process isolation for remote content. A blocked stdin is also
outside the byte guarantee.

Ship the command and fixtures together in a tagged Mapsplice release. Ishiban's
Python collector should pin the tested binary build and checksum per platform,
verify fixtures at upgrade and retain the prior build for rollback. Invoke by
fixed argument vector with `-`, send bytes only through stdin and drain both
pipes concurrently under the above caps. Start with a five-second operation
budget including cleanup, reserving the last second for termination and
reaping. Kill on cancellation, overrun or timeout. Run in a memory-limited
worker. Keep failures separate from unavailable reports. Cache by repository,
head, path, blob when available, binary and schema versions. Invalidate on
association or revision changes. Never show a stale ratio as current. A missing
binary or incompatible report disables the indicator without a fallback parser.

## Release evidence

Use `rstest` tables for sibling boundaries, policy decisions, ID tokens,
timestamp shapes, optional markers, joins and failure precedence. Use
`rstest-bdd` to run the real CLI against files and stdin, comparing exit, both
streams, exact golden bytes, decoded invariants and untouched input. Include
all four examples, the Building case with the optional declaration and record
removed (still two of four), a plain `- EP-M1. Done` bullet that must yield
`malformed`, all four historical profiles, unrelated checks, approval, repeated
and conflicting evidence, duplicate sections and IDs, missing and malformed
sections, zero recorded, optional-only, orphan, reordered and split work.
Include nested headings, fenced examples, quotes, definitions, multiline
records, Unicode, tabs, LF and CRLF, bad bytes, unreadable paths and overflow
including the final LF.

Generate labelled trees with `proptest` and compute expected paths by sorting
child-index vectors and removing paths with independently marked excluded
ancestors. Compare ordered paths and multiplicity. Derive section membership
from sibling indices and intervening depths. Separately generate declarations
and evidence as relations, then render Markdown. Compare against set
intersection of required and checked IDs after independent uniqueness checks.
Permute irrelevant entries and require identical semantic results modulo
shifted locations. Check count bounds, exact-once IDs, denial on conflicts and
byte determinism on replay. See the [verification ledger](verification.md) for
production obligations and negative controls.
