# Mapsplice developers' guide

This guide is for maintainers and contributors changing `mapsplice` internals,
library APIs, command-line behaviour, tests, or build tooling.

> The imported OrthoConfig guides in `docs/` link here as `developers-guide.md`.
> This is the `mapsplice` developers' guide; the upstream developer guide is
> [pinned to OrthoConfig v0.12.0](https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/developers-guide.md).
> See [Imported OrthoConfig reference](#imported-orthoconfig-reference).

## Spelling policy

Run `make spelling` to enforce en-GB-oxendict prose spelling. The gate
regenerates `typos.toml` on every run from the live shared estate dictionary
and the `typos.local.toml` overlay, so a word added to the shared dictionary
needs no change here. Because the dictionary is live, `typos.toml` is never
drift checked in continuous integration. Add narrow repository-specific
identifier, API, proper-name, or fixture exceptions to `typos.local.toml`;
hand-editing `typos.toml` is not supported and any edits are overwritten on the
next run.

`TYPOS_CONFIG_BUILDER_VERSION` in the `Makefile` pins the
`typos-config-builder` release the gate runs (currently `v0.1.3`). Raise it
together with the regenerated `typos.toml`, never on its own.

## 1. Normative references

The source-of-truth documents for internal changes are:

- [Design document](mapsplice-design.md) for architecture boundaries and
  roadmap grammar.
- [Accepted decision record and implementation plan](execplans/initial-tool.md)
  for the initial tool decisions.
- [Roadmap](roadmap.md) for planned structural work.
- [Contributing guide](contributing.md) for local prerequisites and quality
  gates.
- [Documentation style guide](documentation-style-guide.md) for Markdown
  conventions.

## 2. Architecture boundaries

`mapsplice` is split into a narrow binary adapter, a library application
boundary, and roadmap domain modules:

- `src/main.rs` initializes tracing, calls `mapsplice::run_from_args`, writes
  roadmap output to standard output, and reports diagnostics on standard error.
  After standard output succeeds it writes each `MapspliceWarning` as one line
  to standard error and emits a `tracing::warn!` event with the stable
  `warning_code`; it never writes warnings for a failed command.
- Non-fatal edit diagnostics travel domain → application → binary without
  bypassing a layer. The rewrite pass collects domain `AnchorlessClause` values
  in `EditReport`; `src/lib.rs` maps them to public `MapspliceWarning` values
  with the file path resolved; `src/main.rs` writes their `Display` text.
  `src/warning.rs` owns `MapspliceWarning`, `WarningKind`, and the single
  display format. Domain code never formats a path or writes output. See
  [ADR 0032](adrs/adr-0032-non-fatal-edit-warnings.md) and
  [design section 7](mapsplice-design.md#7-the-dependency-reference-model-normative).
- `src/lib.rs` owns the application workflow: parse CLI input, read the target
  and optional fragment, translate CLI commands into roadmap operations, render
  the result, and perform in-place writes. It routes `complete` to
  `src/complete_command.rs`.
- `src/complete_command.rs` composes completion: it reads and parses the target,
  applies `complete_item` with a `CompletionSelector`, and either emits the
  patched document to standard output or rewrites the target in place. It stays
  outside the render-based pipeline because completion patches the original
  source bytes rather than rendering the model.
- `src/cli.rs` is the command-line and `ortho-config` adapter. It exposes
  `CommandKind`, `GlobalOptions`, and `CliRequest`. The `insert`, `complete`,
  and `export` argument types and their configuration merges live in the sibling
  `src/cli_insert.rs`, `src/cli_complete.rs`, and `src/cli_export.rs` modules;
  `AppendArgs`, `DeleteArgs`, and `ReplaceArgs` remain in `src/cli.rs`.
- `src/roadmap` owns domain parsing, mutation, renumbering, and rendering.
  `RoadmapOperation` is the domain command type; CLI command enums must be
  translated before entering `roadmap::ops`.
- `src/roadmap/parse/nested_task_list.rs` recognizes addendum sub-tasks per
  nested-list item and preserves consecutive ordinary items as
  `TaskChild::Body` runs in child order. Canonical rendering keeps tight list
  boundaries intact when those runs are adjacent to sub-tasks. See the
  [roadmap grammar][grammar],
  [C4](mapsplice-design.md#6-functional-and-contract-guarantees), and
  mixed-list regressions in
  [`tests/roadmap_sub_tasks.rs`](../tests/roadmap_sub_tasks.rs) and
  [`mixed_body.rs`](../tests/roadmap_sub_task_invariants/mixed_body.rs).
- `src/roadmap/export` adapts the existing model to the pure, ordered JSON
  schema. `src/roadmap/external_dependency/mod.rs` owns `ProjectAlias` and
  `ExternalSelector`, the typed project alias and external selector grammar
  shared by the export adapter and dependency scanner.
  `src/roadmap/export/external.rs` implements `requirements`, which reads only
  unkeyed, task-owned prose and maps validated selectors to the versioned
  `external_requires` field. It keeps range endpoints intact because their
  expansion depends on a consumer's selected repository revision.
  `src/roadmap/export/drift.rs` compares `external_requires` as part of
  semantic drift. The domain’s `dependency_paragraph::classify_with_provenance`
  classifies Markdown nodes — a leading `Strong` node labelled `Requires`, or
  the leading plain-text run — so escaped literal `\*\*Requires\*\*` prose
  stays content. The domain classifier uses the scanned projection to find the
  clause end. `dependency_projection::ScanMask` projects scanned text runs,
  citation spans, and formatting boundaries onto rendered text, preserving
  source offsets for clause removal. The export adapter maps the result to an
  entry or omits a dependency-only paragraph. `src/export_command/mod.rs`
  executes the read-only export, reading the source and committed export files
  without writing. The reader is injected as a private `ReadUtf8Fn`, so the
  orchestration is testable without a temporary filesystem. `run_export` is the
  instrumented command boundary: it records one export attempt and exactly one
  outcome in the process-local counters. Its `export_request` query performs
  the work without touching counters and without opening a span of its own, so
  a caller that only needs the rendered result cannot alter the recorded
  metrics. The spans owned by its callees, `parse_roadmap` and the injected
  reader, are unchanged.

  The outcome is derived from the returned result, so every return path records
  exactly one. `export_emitted` counts a render without `--check`;
  `export_matches` counts a `--check` run whose bytes equal the committed file;
  `export_drifts` counts a `--check` run rejected with `ExportError::Drift`,
  which covers formatting-only byte drift and semantic drift alike because both
  share that variant; `export_failures` counts every other error, including a
  source or committed-file read failure, an unsupported `format_version`, and a
  roadmap grammar error. Drift is therefore never counted as a failure.
- The private `render::inline` module, implemented in
  `src/roadmap/render_inline.rs`, renders supported inline Markdown AST nodes
  and reports unsupported nodes as roadmap errors. It renders in one of two
  modes: `Markdown`, used by `render_inline` on the rewrite path, escapes plain
  text so a rewritten roadmap stays reparsable, while `Export`, used by
  `render_inline_export` for the JSON export, emits plain text literally
  because the JSON is data rather than Markdown source. Formatting nodes keep
  their Markdown delimiters in both modes and render their children in the same
  mode; export-side text must not reuse the rewriter's escaping.
  `RenderSegment` carries rendered text and `scanned` and `grouped` flags. Its
  optional `FormattingEdge` marks the start or end of a formatting node.
  `ScanMask` pairs those edges in `formatting_bounds` so clause removal keeps
  delimiters belonging to neighbouring prose. `render_inline_export_segments`
  returns these tagged segments; the string renderers concatenate their text.
  The export projection uses the flags to scan only dependency text and exclude
  masked content while preserving group boundaries for footnotes and hard
  breaks. `dependency_projection` calls the segment renderer for domain
  paragraph classification. `render_text` renders export text and collapses
  whitespace.
- `src/roadmap/render.rs` delegates canonical list rendering to
  `src/roadmap/render_list.rs`. Its `render_list(list, indent, source)` emits
  ordered or unordered items at the requested indentation, aligning
  continuation blocks under the item content. A non-item child or an empty item
  returns `RoadmapError::InvalidRoadmap`. The `list_offset` conversion rejects
  a zero-based item index that does not fit in `u32`. Both this path and
  `render_table(table, indent, source)` in `src/roadmap/render_table.rs` pass
  optional container source through to their children so nested definitions and
  inline citations can reuse their original spelling. In
  `src/roadmap/render_text.rs`, `render_code_block(code, indent)` takes the
  complete `&Code` node, keeping its value, language and metadata together.
- The private `anchor::deserialize` module, implemented in
  `src/roadmap/anchor_deserialize.rs`, validates serialized phase, step, task,
  and sub-task numbers through their domain constructors.
- `src/fs.rs` is the capability-oriented filesystem adapter. Filesystem
  failures must surface as `MapspliceError::Io`, not roadmap validation errors.
  The exception is a committed export that cannot be read: the export command
  attributes it to the export contract as `ExportError::InvalidCommitted`,
  carrying the reader's message.
- `src/roadmap/model_source_span.rs` defines `ItemSourceSpan`, the retained
  byte range for an addressed item, and `is_valid_in` rejects a span that does
  not fit its source. `ItemSourceSpan::from_item` builds the span for a
  checklist item's opening paragraph, and `has_numbered_prefix` distinguishes a
  task or addendum title from an unnumbered checkbox detail.
  `src/roadmap/model_renumber_plan.rs` defines `RenumberPlan`.
  `src/roadmap/ops/complete.rs` resolves the target, patches the checkbox byte,
  and re-parses the result as a post-condition; the sibling
  `complete_detail.rs` selects the Nth directly owned unnumbered checkbox
  detail, and `complete_suffix.rs`, `complete_text.rs`, and `complete_wrap.rs`
  own suffix placement, rendered-text matching, and 80-column wrapping.
  `src/roadmap/ops/complete_selector.rs` defines `CompletionSelector`, the
  crate-visible pairing of a `RoadmapAnchor` with an optional one-based detail
  ordinal that `complete.rs` passes to `complete_detail.rs` for resolution.
  `complete_text:: RenderedText` and raw source byte offsets remain distinct
  types. See
  [design section 12](mapsplice-design.md#12-in-place-checkbox-completion).
  `src/roadmap/ops/phase_edit.rs` owns phase delete and replace under the
  explicit phase-zero numbering origin. The phase-zero placement and ordinal
  policy is shared by document validation, fragment validation, and the edit
  commit boundary; see
  [ADR 0033](adrs/adr-0033-phase-zero-as-a-numbering-origin.md).
  `src/roadmap/ops/dependency_containers.rs` owns which Markdown containers the
  shared dependency visitor descends into and treats inline code, HTML, link
  destinations, and footnote definitions as unscanned leaves;
  `dependency_walker.rs` calls it. `src/roadmap/ops/dependency_text_group.rs`
  flattens adjacent text, break, and footnote-reference nodes into one
  whitespace-normalized string and maps flattened byte ranges back to their
  text nodes; `dependency_group.rs` calls it.
  `src/roadmap/ops/dependency_walker.rs` walks Markdown nodes in source order
  and groups adjacent clause text nodes into one visit; `dependency_visitor.rs`
  and `dependency_containers.rs` invoke its entry point directly.
  `src/roadmap/ops/edit_report.rs` defines the domain `EditReport` outcome and
  `AnchorlessClause` records that the rewrite pass emits and `src/lib.rs` maps
  to public warnings.

[grammar]: mapsplice-design.md#4-the-roadmap-grammar-normative-reference

The roadmap model stores Markdown content in `MarkdownNodes`, a value object
that keeps parser nodes behind the parse/render boundary. New roadmap fields
should prefer typed domain values over raw parser or adapter types.

`MarkdownNodes` also retains the document it was parsed from, as a shared
`Arc<str>` handle, so a diagnostic can map a token inside a parser text node
back to its line and column in the original Markdown. `parse_roadmap` and
`parse_fragment` allocate that handle once per document and thread it through
every `MarkdownNodes` they build, so cloning it is a reference-count bump
rather than a copy of the document. `MarkdownNodes::source` returns the handle,
and adapters pass it to the dependency scanner for the nodes they own; the
export adapter therefore forwards the task body's handle into checkbox details
instead of dropping it, which is what lets a wrapped clause inside a detail
report the token's own coordinates. When a handle is genuinely unavailable,
diagnostics fall back to folding from the text node's start, which is exact for
a single-line node and approximate for a wrapped one.

`src/roadmap/model_nodes.rs` is a child module of `model`, mounted from
`src/roadmap/model.rs`, and is the only place outside the struct definitions
that edits `MarkdownNodes` private fields. It owns the node-level mutation
surface: `take_nodes_with_source` removes every node paired with its preserved
source, `push_node_with_source`, `prepend_nodes_with_source` and
`append_nodes_with_source` insert nodes with their source at the back or front
as one operation so the two cannot drift apart, and
`clear_changed_original_blocks` drops preserved source only for nodes whose
value differs from a supplied snapshot. The earlier `clear_original_blocks`
helper was removed: it discarded source for every node unconditionally. A
rewrite must instead clear preserved source only for the nodes it actually
changed, which is what lets an untouched footnote definition keep its exact
bytes when a sibling anchor is renumbered.

The private source adapter in `src/roadmap/definition_source/mod.rs` protects
the provenance of nested citations. In `render_markdown_nodes`,
`container_source` passes the original document only for lists, block quotes,
paragraphs, headings, and tables. A standalone definition may have come from
another document, so its offsets cannot identify bytes in the current one.

Both `render_block_in` and `rescue_nested_definitions` call
`preserved_definition` to reuse a positioned definition at its new indentation.
If the source or span is unavailable, the renderer uses canonical Markdown. Both
`preserved_definition` and the projection's `owner_source` call
`dedent_definition` to remove enclosing syntax. When a list loses its first
block, `restore_list_marker` calls `continuation_cut` to locate the surviving
content. These operations share `ContainerPrefix`, which accounts for quote
padding and tab stops and retains unused columns of a partially consumed tab.
The adapter locates openers with the existing `checked_line_start` kernel. Its
private `source_lines` iterator keeps each CR, LF or CRLF terminator intact for
indentation changes and projection.

`src/roadmap/definition_source/projection.rs` owns `DefinitionSources`, keyed
by the definition opener offset. Its source projection retains surviving lines
when definitions are split or pruned, adjusts container indentation when lines
are promoted, and preserves raw reference-style image syntax. Relative byte
offsets distinguish definitions sharing an opening line. Blank lines between
promoted paragraphs retain enclosing quote markers. The label lookup helper
`definition_label` lives in `src/roadmap/footnote.rs`.

Footnote definitions are citation source rather than roadmap content, so they
are subject to their own preservation rule. The policy lives in
`src/roadmap/footnote_rules/`, mounted from `src/roadmap/mod.rs`, as one owning
unit for definition rules. `footnote_rules/move_to_body.rs` provides
`move_definitions_to_body`, which the step parser calls when another task list
opens; it partitions trailing definitions label by label so definitions whose
label is already defined by a task or sub-task body stay in `trailing` and
cannot take an earlier citation binding, while non-conflicting definitions move
into the step body ahead of the merged list. A mixed definition subtree is
split: a non-conflicting outer definition moves to the body without dragging a
conflicting nested definition ahead of the task that owns its label, and a
non-conflicting nested definition is extracted from a retained outer
definition. Definitions sharing a label stay in source order. A split subtree
promotes its remaining nested definitions to the top level of their destination
so copies extracted from different ancestors cannot straddle another copy still
nested inside a retained ancestor. `footnote_rules/labels.rs` owns
`collect_definition_labels`. `footnote_rules/rescue.rs` rescues definitions
from non-task containers such as lists and block quotes when a step or phase is
deleted or replaced. Definitions inside task bodies leave with their task.
`take_phase_definitions` and `take_step_definitions` collect rescued
definitions in render order, `place_phase_definitions` and
`place_rescued_definitions` re-seat them ahead of the surviving section's own
definitions, and `retain_unreplaced_definitions` passes each rescued node
through `footnote_rules/prune.rs`. That helper drops a rescued definition whose
own label the replacement fragment defines and removes colliding nested
definitions from a surviving outer definition, so the fragment's definition
wins while a non-conflicting outer definition stays. A dropped or edited
definition yields its surviving non-conflicting descendants in place: for a
dropped definition they are promoted to the enclosing list, and inside a
surviving parent they replace the removed nested definition, preserving the
original relative order of surviving duplicate labels so a citation to a nested
label keeps its source. The canonical renderer supports inline images and
retains their source, alternative text, and title.

Placement follows source order, not convenience. `footnote_rules/rescue.rs`
prepends definitions rescued from a removed phase to a phase now at the removed
slot, which came *after* the removed one; the fallback target is an *earlier*
phase or the preamble, so its rescued definitions are appended to that phase's
trailing blocks. In either direction, rescue keeps the relative order of
surviving, non-replaced definitions. Definitions removed with a task or
deliberately replaced by a fragment are outside this invariant.

Clause scanning and citation preservation belong to the roadmap domain in
`src/roadmap/ops/dependency_projection.rs`. `ScanMask` projects each rendered
segment's scanned and grouped properties onto byte offsets, and replaces
citation bytes with spaces in the scan projection. Clause boundaries therefore
follow dependency collection while citation labels cannot be read as anchors.
`src/roadmap/ops/requires_scan.rs` builds `ClauseRender` from those segments;
`markers_in(start, end)` retains every citation marker inside a removed
dependency span at its source position in the output. Repeated citations stay
repeated. These are domain operations, not a separate export classifier.

## 3. Public library APIs

The library API is intentionally small:

- `run_from_args` executes the complete CLI workflow from command-line
  arguments and returns a `RunOutcome`.
- `RunOutcome` is `#[non_exhaustive]` and exposes `stdout`, `written_path`, and
  `warnings: Vec<MapspliceWarning>`. `MapspliceWarning` and `WarningKind` are
  re-exported from the crate root; `WarningKind::code()` returns the stable
  namespaced warning code used in structured logs. Warning construction is
  crate-internal, and warning fields are private so later additions do not
  break callers.
- `run_request` executes an already parsed `CliRequest`.
- `parse_roadmap` and `parse_fragment` parse supported roadmap Markdown into
  typed domain structures.
- `parse_anchor` validates canonical anchors such as `8`, `8.2`, `8.2.3`, and
  `8.2.3.1`, allowing zero only in the phase position.
- `metrics_snapshot` returns bounded process-local counters for failures,
  in-place rewrites, dependency rewrites, source-preservation outcomes, and
  export attempts, emissions, matches, drifts, and failures.

Public APIs must return typed errors. Roadmap parsing, validation, mutation,
and rendering return `RoadmapResult<T>`. The roadmap domain defines
`RoadmapError` in `src/roadmap/error.rs` and constructs only its own variants,
such as `InvalidRoadmap`, `InvalidAnchor`, `LevelMismatch`, `AnchorNotFound`,
`DanglingDependency`, `UnsupportedAnchorLevel`, and `UnsafeCompletionEdit`.
`ExportError` variants are constructed only in `src/export_command`, and
`MapspliceError::Io` variants only in `src/fs`.

`MapspliceError` is the crate-level command error. `src/lib.rs`,
`src/export_command`, and `src/main.rs` convert domain and export failures at
their boundaries, so command callers stay on one error type while each boundary
still owns the errors it can raise. Opaque reports belong only at external
process boundaries. The split, its options, and its known limits are recorded in
[ADR 0031](adrs/adr-0031-own-roadmap-domain-errors-in-the-domain.md).

`scripts/check-domain-purity.sh` also enforces error ownership: a production
file under `src/roadmap` must not name `MapspliceError`, `ExportError`, or
`crate::error`, and must not alias the crate root with `use crate as ...`. A
domain module that needs an error returns `RoadmapError`; the composition root
converts it. Extend the script and `tests/domain_purity.rs` together when the
rule changes.

The dependency scanner shares a private `ByteCursor` between anchor and
document recognition so a byte offset stays paired with its source.
`DependencyText` implements keyword boundaries and clause context for both
paths in `dependency_text_context.rs`. Within the external dependency module,
`ContextToken` handles punctuation around citation cues. In
`src/roadmap/external_dependency/project_context.rs`, `is_project_alias_at`
checks whether a candidate starts a recognized project alias before a numeric
span is treated as an external selector. In
`src/roadmap/ops/dependency_bytes.rs`, `anchor_candidate_at` returns a bounded
candidate range for the domain clause scanner. These borrowed views operate on
text only. The Markdown visitor maps their ranges to source locations and
applies edits.

## 4. Roadmap export schema changes

`docs/roadmap-export-format.md` is the downstream contract for
`mapsplice export`. Treat both field shape and field meaning as versioned API.
For any incompatible or semantic change, increment `FORMAT_VERSION`, update the
format document and example, add or update byte-exact fixtures, and verify
semantic drift reports against the prior shape. Deserialization rejects unknown
fields so consumers do not silently accept a schema they cannot interpret. The
pre-commit quality gates must pass before the change is reviewed.

Within the export drift module, `compare_numbered` matches phases, steps and
tasks by number and reports additions and removals. Each callback compares the
matched item's fields and children. Use `DriftReport::value` only for fields
with a stable debug representation. `DriftReport` in
`src/roadmap/export/drift_report.rs` formats scalar, ordered-list, external
requirement and table differences. Project prerequisites and design documents
retain their own formatting.

The task-level `external_requires` field and its shared project-alias and
selector grammar are versioned API. The `design_document_requires` field was
introduced in format version 5, moving `FORMAT_VERSION` from 4 to 5. Both
fields and their distinct meanings are specified in the
[roadmap export format](roadmap-export-format.md). A grammar change requires a
`FORMAT_VERSION` bump and fixture updates alongside that contract.

`export::text::entry_from_rendered` splits recovered rendered prose into an
optional label and its body. A strong Markdown label is accepted only when the
caller supplies `strong_label` provenance from the scanned source segments;
`dependency_paragraph::StrongLabelBounds` checks the first candidate pair
against the source node even when clause removal separates the delimiters into
different fragments. Escaped asterisks remain literal.

Each `ExportEntry` carries an optional `table` payload.
`src/roadmap/export/tables.rs` maps a GFM table to that payload, and
`src/roadmap/export/blocks.rs` routes phase and step tables to it while
rejecting task-body tables with a suggestion to use a list. When adding a new
entry-level block, extend `blocks.rs` rather than teaching the renderer a
second table path.

## 5. Configuration behaviour

Configuration behaviour has three current owners:

- `src/cli_config.rs` owns global `in_place` discovery and parsing. It reads
  `$XDG_CONFIG_HOME/mapsplice/config.toml` and local `./.mapsplice.toml`,
  applies `MAPSPLICE_IN_PLACE`, then lets `--in-place` / `-i` force `true`.
- `src/cli_insert.rs::InsertConfig` owns the insert command's `after` option. It
  removes Clap's implicit `false` value when `--after` is absent, then merges
  defaults through `ortho_config::load_and_merge_subcommand_for`.
- `src/cli_complete.rs::CompleteConfig` owns the complete command's `suffix` and
  `detail` options. It merges defaults the same way. `suffix` rejects embedded
  line breaks and treats blank input as no suffix, because the patcher inserts
  the text inside a single Markdown paragraph; `detail` carries the optional
  one-based unnumbered-detail ordinal through unchanged, and its range is
  validated when the command runs rather than at merge time.
- Required values such as target paths, anchors, and fragment paths remain
  command-line arguments.

`InsertConfig` and `CompleteConfig` derive `OrthoConfig`, which provides the
`RequiredConfigSchema` implementation required by the typed subcommand loader in
`ortho_config` v0.12.0. A handwritten `OrthoConfig` implementation that used
`load_and_merge_subcommand_for` would need that trait implemented explicitly.
The pinned upstream guides and their provenance are recorded in
[`docs/ortho-config-doc-provenance.md`](ortho-config-doc-provenance.md).

Future optional configuration settings must document which loader owns their
discovery path. Add or update `tests/roadmap_config.rs` coverage for every
source and precedence claim before changing the users' guide.

Configuration tests run the compiled `mapsplice` binary as a child process
through the `CliInvocation` fixture in `tests/support/config.rs`.
`Workspace::invocation` starts an invocation with an empty environment, `HOME`
and `XDG_CONFIG_HOME` pinned to workspace paths, and the workspace directory as
the working directory. `set_env` adds variables, and `run` executes the binary
and captures its exit status, standard output, and standard error. Nothing in
the test process changes its environment or working directory. Set `RUST_LOG`
on the invocation to observe the `error_class` tracing field of a failure.

`TaskEntry` and `SubTaskEntry` exclude the retained `source_span` from
equality, so a completion edit does not change item identity. `source_span()`
is populated only for items parsed from a target document, not for fragment
items.

The integration binaries that assert exact deltas of the process-global
observability counters (`roadmap_ops`, `roadmap_lookup_rendering`, and
`roadmap_preservation_observability`) mark every test that can write a counter
with `#[serial_test::serial(observability_metrics)]`. That key protects the
counters; it does not serialize any environment access.

## 6. Observability

Tracing spans exist at the process, filesystem, parse, splice, render, and
rewrite boundaries. Stable fields include operation, anchor, path, byte count,
phase count, and error class. Logs are disabled unless a subscriber is enabled
through standard tracing environment configuration.

`src/observability.rs` keeps bounded process-local counters. These are not
durable metrics; they exist to make failure and rewrite counts inspectable in
tests and embeddings without adding a metrics backend.

`MetricsSnapshot` reports `preserved_source_renders`,
`preserved_source_invalidations`, and `canonical_fallbacks` for the aggregate
source-preservation outcomes. It also reports the reason-specific counters
`invalidations_renumber`, `invalidations_dependency_rewrite`,
`invalidations_child_mutation`, `canonical_fallbacks_unstable_list_marker`, and
`canonical_fallbacks_unstable_code_fence`. All counters are atomic and
process-local; they are snapshots for diagnostics and tests, not durable
telemetry.

The closed `PreservationInvalidationReason` set is `Renumber`,
`DependencyRewrite`, and `ChildMutation`. The closed `CanonicalFallbackReason`
set is `UnstableListMarker` and `UnstableCodeFence`. Invalidation is recorded
at task or sub-task mutation points in `src/roadmap/model_task_entry.rs` and
`src/roadmap/ops/rewrite.rs`. Preservation and canonical-fallback outcomes are
recorded at the source-preservation rendering decision in
`src/roadmap/render_preservation.rs`.

## 7. Verification layers

The test suite has four layers:

- `rstest` unit tests cover parser, splice, configuration, and error behaviour.
- `rstest-bdd` scenarios exercise the compiled binary through user workflows.
- `proptest` properties cover canonical anchor round-trips, generated
  dependency rewrites across multiple insertion points, generated
  anchorless-clause and warning expectations, and footnote-definition ordering
  across movement, pruning, and rescue.
  `src/roadmap/ops/requires_scan_property_tests.rs` checks citation masking and
  that markers are selected only from the removed dependency span. It also
  checks that whitespace collapse matches the plain export text and maps source
  offsets to the corresponding word starts in the collapsed text.
- `trybuild` and `insta` cover compile-time API compatibility and stable CLI
  help output.

The anchorless-clause ownership kernel has a bounded exhaustive enumeration and
a property that check the same metamorphic oracle:
`src/roadmap/ops/anchorless_enumeration_tests.rs` enumerates every lexeme
sequence up to length five over its alphabet (271,452 strings, reaching every
ownership situation: two keywords plus a token needs five lexemes, as does
`Requires RFC 1.2`), and a `proptest` extends it beyond that bound. The oracle
is computed independently of the production ownership function; `anchorless`
owner-labelling and warning behaviour also have golden, behaviour, and
generated tests in `tests/roadmap_warnings.rs`,
`tests/cli_warning_contract.rs`, and `tests/roadmap_dependency_properties.rs`.
Because ownership is derived from the recognizer, the evidence is registered as
the sampled claim `ANCHORLESS-SAMPLED` in `verus/obligations.toml`; a proof
belongs to issue #161.

For the tests this item adds, `googletest::assert_that!` is the preferred
assertion for nested data, collections, variants, and text predicates, while
`pretty_assertions::assert_eq!` is used for simple scalar equality; existing
tests are not migrated. `insta` snapshots capture the ordered warning lines.

**Warning re-use policy.** `MapspliceWarning` is the only user-facing warning
type. A new warning is a new `WarningKind` variant produced as domain data in
the appropriate domain report (for anchorless clauses, `EditReport`), mapped to
`MapspliceWarning` in `src/lib.rs`, and printed by `src/main.rs`; it is not a
second public warning struct and not a formatted string in the domain.
Anchorless detection is owned by
`src/roadmap/ops/dependency_group.rs::record_group_tokens`, which calls
`dependency_text::anchorless_dependency_keywords` while traversing grouped text.
`dependency_walker.rs` owns the shared traversal and dispatches each text
group to the group handler; it does not classify anchorless clauses itself.

Source-location mapping is batched: `source_locations_at` in
`src/roadmap/source_location.rs` aligns a text node's decoded value with its
raw source span once and folds every requested range in one pass. Alignment
internals live in `src/roadmap/source_location_alignment.rs`, and grouped
dependency requests are bucketed by owning text node in
`src/roadmap/ops/dependency_locations.rs` so each node's ranges align once per
request list. Candidate and anchorless-keyword placements resolve separately,
each keyed to its own request list, so a text node owning both may align once
for each request class. Use the batch entry point when recording more than one
range from the same text node.

Property tests should construct valid inputs rather than filter invalid data
after generation. Any shrunk failure should be promoted to a named regression
test when it captures a real bug.

Task-list source preservation has a separate internal boundary from ordinary
Markdown-node source preservation. `src/roadmap/source_preservation.rs`
extracts source spans, while `StepSection::task_list_source` stores the exact
source for the first parsed task list in an unchanged step. Render validates
the task model before reusing that source, and mutation or dependency-rewrite
code must call `StepSection::clear_task_list_source` whenever the task list
itself changes. Target parsing also captures each task and addendum sub-task's
list-item source in `TaskEntry::original_source` and
`SubTaskEntry::original_source`; fragment items do not receive preserved source.
`src/roadmap/model_task_entry.rs` owns the per-item accessors and structural
invalidation, while `src/roadmap/render_task.rs` reuses preserved source before
falling back to canonical rendering. Clear an item only when its own number or
text changes, when dependency-related content changes, or when a structural
descendant changes. Preserve the source only when it is formatter-stable;
otherwise use the canonical fallback. Unchanged task and sub-task chunks remain
byte-identical, including continuation indentation. Invalidated or
formatter-unstable items use canonical rendering with the two-space
continuation convention.

Dependency-reference rewrite coverage is layered around `ProjectAlias` and
`ExternalSelector` in `src/roadmap/external_dependency/mod.rs`. The scanner in
`src/roadmap/ops/dependency_text.rs` uses the domain policy
`is_nonlocal_reference_context` to distinguish qualified selectors from local
anchors. It preserves foreign project numbers, RFC and ADR citations, and
`archive work` references. The words `depends on` alone do not make a reference
external. Without a valid project alias, a numeric reference stays eligible for
local rewriting. Non-local spans cover only the qualified selector list or
archive-work citation, allowing scanning to resume and rewrite a following
local reference in the same sentence. Export treats ordinary prose and
unqualified numeric phrases as non-clauses, and reports malformed
project-qualified aliases or selectors at the owning task. Domain unit tests
cover alias and selector validation and the citation policy. Dependency-text
unit tests cover rewrite outcomes. The behavioural tests in
`tests/roadmap_export/external.rs` cover the JSON export contract. Existing
tests cover unresolved references, invalid version-like tokens, and mapped
rewrites. Property tests cover generated invalid dependency tokens, incidental
numeric text, scoped reference preservation beside mapped `Requires`
references, and append preservation across generated task-list shapes.

`insert_fragment` dispatches phase, step and task insertion to `insert_phases`,
`insert_steps` and `insert_tasks`. These functions locate the target and handle
any source invalidation. The private `splice_at` helper only splices items at
the selected boundary. Sub-task insertion retains its own source preservation
rules.

The dependency-clause boundary is split by responsibility. In
`src/roadmap/ops/dependency_clause.rs`, `clause_tokens` produces ordered
`ClauseToken` values for roadmap anchors, RFC/ADR references and unsupported
internal-reference ranges. It calls `dependency_external::scan` for external
document syntax and uses `DependencyText` from `dependency_text.rs` for keyword
ownership and clause context. `dependency_external` recognizes the document
type, number and optional internal references. The shared domain classifier
gives a complete project-qualified selector or archive-work cue ownership of
its span before a number can become a local anchor. An invalid project alias
does not claim ownership of a following numeric anchor.

`dependency_visitor::collect_clause_tokens` walks Markdown nodes for export and
returns `CollectedToken` values in source order. The walker calls
`dependency_group::visit_text_group` to scan adjacent text and hard-break
nodes. The group handler routes contained and cross-node tokens while retaining
their order, then maps token ranges back to source locations through
`dependency_locations::locate_group_ranges` and `source_locations_at`.
`dependency_visitor` is shared with rewriting, while `dependency_group` owns
grouped token recording and anchorless warning placement.

The domain module `dependency_paragraph::classify_with_provenance` decides
whether a paragraph is a dependency clause, prose, or both. Its
`dependency_projection::ScanMask` projects scanned text runs, citation spans
and their byte offsets, so paragraph classification follows the domain
collector's group and keyword boundaries. The export adapter in
`export::requires_clause::paragraph_entry_or_clause` maps the domain result to
an entry or omits a dependency-only paragraph. The
`export::requires::ItemRequirements` type collects validated local anchors and
external design-document requirements for one owning item. The domain visitor
removes repeated identical `(document, refs)` pairs in first-occurrence order
while keeping distinct reference lists separate; export only maps the remaining
external values to `ExportExternalRequirement`. Its `from_markdown`,
`from_task`, `from_sub_task` and `from_checkbox` entry points are called by
`export::mod` and `export::details`. The adapter resolves local anchors against
known roadmap anchors and records RFC/ADR references separately. Design
decisions for the clause and export boundary are in
[design section 6](mapsplice-design.md#6-functional-and-contract-guarantees) and
[ADR 0006](adrs/adr-0006-external-design-document-requirements.md).

Which answer a reference resolves through is a separate, proven boundary.
`RenumberPlan::resolve_reference` in `src/roadmap/renumber_plan.rs` calls
`select_resolution` in `src/roadmap/ops/remap_kernel.rs`, a pure `const fn`
over two already-computed anchors and a `bool` source flag; it performs no
lookup and cannot fail. The kernel's body is shared as a `macro_rules!`
definition in `src/roadmap/ops/select_resolution.macro.rs`, expanded by both
the production `const fn` and the proof in `verus/lib.rs`, so the verified text
and the compiled text are one artefact rather than two that can drift. The body
is domain-owned and the proof reaches into `src/` for it, so the dependency
runs from verification infrastructure to the domain kernel rather than the
reverse. The splice is a macro rather than a bare `include!` because Whitaker's
`bumpy_road_function` lint cannot see through `include!` and aborts the
compiler; `verus/lib.rs` documents that convention, and
[mapsplice-design.md](mapsplice-design.md) records the dependency-clause
grammar the rewriter recognizes.

The source-span helpers are a second proven boundary of the same shape, and
they are the reference for a kernel that needs a loop. They live in
`src/roadmap/source_span_kernel.rs`, which expands the `exec` mode of the
shared source-span macro files beside it; `verus/lib.rs` expands the `verified`
mode of the same text. `original_position_source`, `task_item_sources` and the
line-start adapter in `src/roadmap/source_preservation.rs` call only its total
entry points, so no caller validates an offset before handing it over.

The source-coordinate kernel is the shared owner for forward line and column
advancement. `src/roadmap/source_location.rs` owns the two adapters:
`location_at` asks for `LineAdvance::AtLf` with `ColumnWidth::Bytes`, matching
`markdown::Location`, and `fold_offsets` asks for `LineAdvance::AtCr` with
`ColumnWidth::TabStops` for dependency diagnostics. Callers that need a line
start for slicing or indentation use `checked_line_start` from the span kernel,
and callers that need the first ending of a document use `first_ending`. Do not
add another local newline or tab scan; add a convention argument at the kernel
boundary if a genuinely new observation point is required, and record the
change in the verification ledger with a witness. The reuse boundary is
domain-only: the macro files live under `src/roadmap/` and the proof reaches
into them from `verus/lib.rs`; no production module names `verus/`. The retired
paths are `FoldCursor`, the duplicate `location_at` in
`src/roadmap/parse/classification.rs`, and `detect_line_ending` in
`src/roadmap/ops/complete_suffix.rs`.

`TaskEntry::body_children_mut` in `src/roadmap/model_task_entry.rs` is what
lets a rewrite reach a `Requires` clause in a nested task-body bullet: it
exposes the task's structural child sequence, which is where the parser drains
nested body Markdown. A clause is reachable through a task's body blocks rather
than through its summary. `docs/verification.md` records the proof obligations
and the boundary of what is proven — the clause recognizer is not verified.

## 8. Local tooling

Local builds use the pinned nightly toolchain in
[`../rust-toolchain.toml`](../rust-toolchain.toml) and build settings in
[`../.cargo/config.toml`](../.cargo/config.toml). The development default uses
LLVM code generation, the parallel rustc frontend, and, on supported Linux
targets, `clang` plus pinned `mold`. Cargo discovers these defaults from
`.cargo/config.toml`; Make restates the flags on gate recipes that set
`RUSTFLAGS`. Run `make install-build-tools` and `make check-build-tools` before
development builds. The pinned toolchain includes rustfmt, Clippy,
rust-analyzer, and LLVM tools. Coverage, release, and Whitaker use explicit
non-development routes; see [the contributing guide](contributing.md) for local
setup.

Make requires GNU Make 4.2 or later and Python 3.11 or later as `python3` on
`PATH`. The resolver runs while Make parses the Makefile and uses Python's
`tomllib` module to read Cargo configuration. On macOS, the system `make` may
be too old, so install a recent GNU Make and invoke it as `gmake` if needed. The
`make test-workflow-contracts` target requires `uv`; it supplies `pytest>=8`,
`PyYAML>=6`, and `Hypothesis>=6` through `uv run`. Markdown formatting requires
mdtablefix 0.6.0 or later; CI pins version 0.6.1.

On supported Linux hosts, `make check-build-tools` checks that `clang` and
`mold` are available on `PATH`, and that `ld.mold` reports version 2.41.0; the
Clang wrapper resolves that linker from `PATH`. The AArch64 route uses a
dedicated wrapper to pass `--target=aarch64-unknown-linux-gnu` to Clang.
Cross-linking still requires a compatible AArch64 linker sysroot and supporting
tools on the host; the preflight does not install or supply them.

Make's compiler and linker routing also accounts for Cargo target selection.
The Make recipes inspect `--target`, `CARGO_BUILD_TARGET`, and
`--config build.target` selectors. The `scripts/resolve-cargo-build-target.py`
helper resolves inherited `build.target` values from `CARGO_HOME` and ancestor
`.cargo/config` or `.cargo/config.toml` files, with nearer project
configuration overriding earlier values. A missing target leaves the current
selection unchanged. Ambiguous filenames, unreadable or malformed files, empty
targets, and other unsupported target values fail closed so Make cannot
silently choose the wrong linker route.

```mermaid
flowchart TD
    accTitle: Mapsplice compiler flag and linker routes
    accDescr {
        Bare Cargo and Make development gates follow separate flag routes.
        Supported Linux triples use target-aware Clang wrappers and pinned mold.
        Bare Cargo on other Linux triples keeps the Cargo mold flag without a pinned wrapper.
        Make routes use the platform linker for unsupported triples; coverage, release,
        and Whitaker use separate LLVM routes without development frontend or mold flags.
    }
    Start[Build or test command] --> Route{Selected route?}
    Route -->|Bare Cargo| Config[Cargo config defaults]
    Route -->|Make development gates| Compose[Compose policy flags with the GATE_RUSTFLAGS_* variables]
    Route -->|Coverage| Coverage[LLVM profiles and coverage-specific flags]
    Route -->|Release| Release[LLVM release profile and warning flags]
    Route -->|Whitaker| Whitaker[Installer-managed toolchain and LLVM profiles]
    Config --> CargoLinux{Linux target?}
    CargoLinux -->|No| Platform[Use platform linker]
    CargoLinux -->|Yes| CargoTriple{Supported Linux triple?}
    CargoTriple -->|Yes| Mold[Use target-aware clang wrapper and pinned mold]
    CargoTriple -->|No| Unsupported["Cargo mold flag; no pinned clang wrapper"]
    Compose --> MakeTriple{Supported Linux triple?}
    MakeTriple -->|Yes| Mold
    MakeTriple -->|No| Platform
    Coverage --> Platform
    Release --> Platform
    Whitaker --> Platform
```

*Figure 1. Compiler flag routing for Mapsplice. Bare Cargo commands use the
repository's Cargo defaults; Make development gates compose warning and policy
flags with the parallel frontend. The supported Linux targets are
`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`, which use
target-aware `clang` wrappers and pinned `mold`. Cargo's Linux configuration
also adds the `-fuse-ld=mold` argument for other Linux targets, but those
targets do not have the pinned Clang wrapper and are not a supported bare-Cargo
route. Make selects the `mold` route only for supported Linux targets; its
other targets use the platform linker. Coverage, release, and Whitaker use LLVM
without the development frontend or `mold` flags. Release uses the pinned
nightly Cargo, while Whitaker uses its installer-managed toolchain.*

Make also filters development-owned arguments from inherited
`CARGO_ENCODED_RUSTFLAGS` before composing each route other than Whitaker,
preserving other caller policy flags. Whitaker is the exception: its recipe
unsets `CARGO_ENCODED_RUSTFLAGS` outright rather than filtering it. Encoded
flags take precedence over `RUSTFLAGS`, so both flag sources must follow the
selected route.

Whitaker receives explicit LLVM development and test profile overrides without
the repository's development frontend or linker flags. Its recipe unsets
`CARGO_ENCODED_RUSTFLAGS` and assigns the literal `RUSTFLAGS="-D warnings"`, so
the isolation is statically readable. Keep
`CARGO_UNSTABLE_CODEGEN_BACKEND=true` on this route: Dylint may build a driver
from a temporary Cargo project outside the repository, where Cargo cannot
discover the root `.cargo/config.toml` that enables the unstable profile
setting. The environment variable opts that nested invocation into the Cargo
setting; it does not select Cranelift. On a cold runner, Dylint can still build
its per-toolchain driver as part of that runtime bootstrap. This is separate
from the installer's prohibited source fallback: Whitaker's suite library and
Dylint tool archive must come from published assets.

### Cranelift

The estate standard is LLVM; review due 14 May 2027. The Cranelift selection in
`.cargo/config.toml` is commented out, and the component stays installable for
an opt-in. Cranelift does not unwind, so no test may rely on a caught panic
under it; see ADR 001.

Run these gates before committing Rust changes:

```bash
make check-fmt
make test
make typecheck
make lint
```

`make test` begins with `cargo fetch --locked`, so the nested builds that tests
start find the package cache warm instead of resolving dependencies while they
hold the shared package-cache lock (the estate's offline-tests rule, NC-008).
The locked fetch needs `Cargo.lock` to be current: after changing a manifest,
run `cargo update --workspace` (or any cargo command that rewrites the
lockfile) and commit the result, or the test gate stops at the fetch with a
lockfile error. The fetch deliberately takes no `--target`, so it covers every
platform the tests might compile for, and it does not honour `TEST_FLAGS`: the
flags select what the tests run, not what the cache holds.

After the fetch, `make test` pays for the trybuild test's nested build outside
the timed run: it builds the test binaries with `cargo test --no-run`, then
runs the `compile_time` test binary once, because a plain `--no-run` leaves
trybuild's own build tree (`target/tests/trybuild`) empty. Both commands use
`WARM_FLAGS`, which is `CARGO_FLAGS` without `--all-targets`. `CARGO_FLAGS`
holds the build shape (packages, features, profile, target); `TEST_FLAGS` only
selects tests (a name, `--`) and never reaches the warm-up, so a selection
cannot fail it or select nothing.

Run these gates for Markdown changes:

```bash
MARKDOWN_PATHS='docs/users-guide.md docs/developers-guide.md' make markdownfmt
MARKDOWN_PATHS='docs/users-guide.md docs/developers-guide.md' make markdownlint-paths
make markdownlint
make nixie
make spelling
```

### 8.1 Verus proofs

`make verus` verifies the production-used kernels, and `make verus-selftest`
runs a deliberately false proof that must be rejected. Both are required in CI:
a run whose verifier never started reports success on the first target and
failure on the second, so the pair cannot pass vacuously. `make lint` depends on
`check-verification-ledger`, which requires `rg` (ripgrep) on `PATH` — a fresh
environment without it fails the lint gate before compiling anything — and on
`check-verification-manifest`, which reads `verus/obligations.toml` with the
standard-library `tomllib`, so `make lint` needs Python 3.11 or later. The
domain-purity gate described below shares the ripgrep prerequisite target.

The pinned inputs are `tools/verus/VERSION` (the release),
`tools/verus/SHA256SUMS` (its archive digests), and
`tools/rust-prover-tools/REF` (the commit of the runner that resolves and
invokes it). CI installs Verus, and the Z3 solver it uses, through the shared
`install-prover-tools` action, which reads those pins and caches the verified
archives. The `verus` and `verus-selftest` targets install no prover
(`verus run` still ensures the Rust toolchain through `rustup`); run
`make verus-install` once on a development machine to put Verus and Z3 under
`.verus/`. `scripts/check-verification-ledger.sh` requires every symbol named
in the ledger's claim table to exist as a declaration below `src/`, so a
renamed kernel cannot leave a claim behind as prose. A row whose
executable-function cell reads `Pending` is exempt, because it declares work
that has not landed rather than asserting a result.

`verus/obligations.toml` is the obligation manifest. Each claim records its
executable definition, shared body, production callers, specification, input
domain, prerequisites, proof entry point, trust dependencies, result class,
witnesses, negative controls, recorded result, source revision, and reviewer.
`check-verification-manifest` checks the schema and record references, and then
checks that the proof and the product include and expand the same shared body,
that the production module is registered without `cfg` gating, that the named
theorems are `proof fn` items inside a `verus!` block of the proof closure,
that witnesses exist with their test attributes and registration, and that
every local trust construct is inventoried. It also runs `make -n` with a
recording `VERUS_RUN` to require the Make target to route the module through
the classifier. Caller names and argument preparation are review aids, not a
call-graph proof; the integration witnesses and mutation controls carry the
production-reachability evidence.

`make verus` and `make verus-selftest` run through
`scripts/verification_gate.py classify`, which reduces each run to one of nine
documented outcomes. A clean run must report the module's recorded verified
count; a rejection must reach Verus, conserve the item total, and name the
recorded obligation at a location inside the recorded function. A compiler or
parser diagnostic takes precedence over the rejection banner. The captured
diagnostics under `tests/data/verus_output/` are the observed interface of the
pinned release; recapture them after a pin bump.

Proofs complement the property and end-to-end tests rather than replacing them.
Each kernel's trusted boundary and the obligations that were deliberately left
unproved are recorded in [verification.md](verification.md); the Markdown
clause recognizer is outside every proof, which is why the CLI regressions and
golden fixtures carry that part of the contract.

### 8.1.2 The verification-gate modules

`scripts/verification_gate.py` is the entry point, run as `python3 -I`. It
offers three subcommands: `check-manifest`, which validates the obligation
manifest and its linkage;
`classify --expect verified|expected_rejection --module FILE`, which reduces a
proof run to one outcome; and `mutate --mandatory | --all | --id ID`, which
runs revision-attributed mutation controls.

The exit status is shared across the subcommands, with one command-specific
code:

| Status | Meaning                                                                                                                                                                                    |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 0      | The expectation was met: the manifest is consistent, the run classified as the expected outcome, or every selected mutation was rejected for its recorded reason.                          |
| 1      | A classified mismatch or unresolved obligation: the manifest has missing or inconsistent entries, the run classified as the wrong outcome, or a mutation did not meet its recorded result. |
| 2      | A usage or infrastructure error: an unknown option, an unprovisioned prover tree, a runner that may install, a duplicate or escaping selection, or a missing command.                      |
| 130    | `mutate` was interrupted by `SIGINT`; it wrote an `interrupted` evidence record and then attempted to remove its archive copy, suppressing removal errors.                                 |

The supporting modules are standard-library only:

| Module                   | Responsibility                                                                             |
| ------------------------ | ------------------------------------------------------------------------------------------ |
| `verification_common`    | Subprocess execution with process-group cleanup, masking, includes, and the proof closure. |
| `verification_rust`      | Declaration ranges, attribute lookup, and keyword-block ranges over Rust text.             |
| `verification_schema`    | Result-class map, required field sets, and ID patterns.                                    |
| `verification_manifest`  | Manifest shape, claim, and witness validation; `ManifestChecker`.                          |
| `verification_records`   | Mutation, trust, evidence, and behavioural-child records; `RecordsChecker`.                |
| `verification_ledger`    | Ledger claim-ID and fixture byte-copy checks.                                              |
| `verification_linkage`   | Include, expansion, registration, theorem, and witness linkage; `LinkageChecker`.          |
| `verification_witnesses` | Witness attribute and registration checks, and the trust-construct scan.                   |
| `verification_classify`  | The nine-outcome classifier over captured verifier output.                                 |
| `verification_recorders` | Verus and Cargo legs, witness argv, and the compile-gate attribution.                      |
| `verification_archive`   | `git archive` export, the prover-tree link, and the recorded pins.                         |
| `verification_mutate`    | Orchestration of the selected mutation controls and the JSON evidence.                     |

The Verus workflow's `workflow_dispatch` input `mutations` selects `mandatory`
(the default, used for pull requests) or `all`, which runs every registered
mutation. `docs/contributing.md` names the same choice.

### 8.1.1 Writing a shared kernel

A kernel body that needs a loop invariant cannot share only its body: the
ordinary parser rejects `invariant` before Verus can see it. The unit of
sharing is therefore the whole function.
[ADR 0003](adrs/adr-0003-shared-verified-kernels.md) records the measurements
behind that choice.

Write the body once, inside a `macro_rules!` invocation that calls
`verified_function!` with a `$mode` parameter:

- The `exec` arm emits the attributes, signature, `before`, the loop,
  `loop_step` and `after`. Nothing else.
- The `verified` arm emits the same executable slots plus `requires`,
  `ensures`, the loop `invariant` and `decreases`, and the `proof_first`,
  `proof_before`, `proof_loop` and `proof_after` blocks, wrapped in `verus!`.

Ghost code must not change an executable branch, argument, conversion, binding,
return value or effect. Only an executable slot may carry behaviour, and a slot
that both arms emit is a change to the shipped body. Audit a new kernel by
reading the two arms against each other, not by assuming the shared text
implies shared semantics.

Practical rules:

- Keep literal `fn` declarations on one line of the invocation.
  `scripts/check-verification-ledger.sh` matches a line-initial declaration,
  and a name that exists only as `fn $name` satisfies no claim.
- Keep functions with `requires` private, and export only total entry points
  that validate their inputs first. A caller-established precondition that the
  product does not establish makes the proof a statement about dead code.
- Prefer a checked accessor when vstd specifies one: the task-item slice reads
  use `get`, whose contract states the in-range value under the caller's bound,
  so they need no suppression. Use one targeted
  `#[expect(clippy::lint, reason = "...")]` only where the checked form would
  change the executable shape the proof is about, and name the proof in the
  reason. Do not silence the lint at module scope.
- Prefer a small kernel to a clever one. The whole body is opaque to
  Whitaker's `bumpy_road_function` because it arrives as a macro expansion, so
  a nested conditional there is unreviewed by that lint; small functions and
  review are the compensating controls.
- The macro contract has a compile-time check.
  `tests/ui/verified_function_exec.rs` includes the real macro file, invokes the
  `exec` arm with every proof slot present, and must compile;
  `tests/ui/verified_function_malformed.rs` omits a slot and must fail. Neither
  fixture exports the macro as public API.
- Specifications are written against `Seq<u8>` and vstd's `str` contracts.
  Check what vstd actually specifies before choosing a call: `str::split_at`,
  `str::to_owned`, `str::as_bytes`, `str::len` and `str::is_char_boundary` are
  specified, `str::get` is not, and `String::from_utf8` is not.

Run the verification targets in this order:

```sh
make verus-install
make verus
make verus-selftest
make verus-mutation-controls
make verus-mutation
make verus-mutation-all
```

`make verus-mutation-controls` is the mandatory negative control on pull
requests. It exports `HEAD` with `git archive`, links the installed `.verus/`
tree into the copy, and runs the selector fragment-guard mutation with its
specification unchanged. The proof leg must reject the body at the
`select_resolution` `ensures`; the Cargo leg first requires the body-only edit
to fail the const self-check in `remap_kernel.rs`, then removes only that
self-check with a named auxiliary edit and requires the replace-sub-task
`DanglingDependency` witness to fail. A witness that passes is reported as
production bypass. `make verus-mutation` runs the two source-span controls, and
`make verus-mutation-all` runs every manifest mutation. The CR and return
mutations keep their split: the CR mutation is rejected by the loop invariant
and observed by the CR-only unit and append regressions; the return mutation is
rejected by the postcondition and observed by the extraction regression. Each
witness passes on the unmutated copy and fails with its own test name after its
mutation. A passing proof with a failing control means the proof stopped
reaching the shared body. The JSON evidence records the source revision, the
pins, each diff, the classified outcomes, and a digest of every log.

When editing `docs/verification.md`, keep the claim table's first column on a
manifest claim ID and its second column on a real symbol. The ledger checker
still reads the second column as its executable function, and the manifest gate
requires the ledger's IDs to equal the manifest's non-open claims. Open
obligations live only in the manifest, so they carry no ledger row.
`mdtablefix --wrap` re-wraps pipe tables, and a multi-line cell in the
executable-function column breaks the checker's field-count assumption. Write a
prose list instead when a row would need to name several things.

### 8.2 The domain-purity gate

`make lint` also depends on `check-domain-purity`, which runs
`scripts/check-domain-purity.sh`. The roadmap domain owns the Markdown model,
the splice, and the rendering; whatever reads a file, reads an environment
variable, or walks the filesystem belongs to an adapter that calls the domain,
never to the domain itself. Filesystem access lives in `src/fs.rs`. The gate
scans the production sources under `src/roadmap` and fails if any of them names
infrastructure — `fs`, `path`, `io`, `process`, `env`, `net`, or `thread` —
through an import, a qualified module path, a process call, or a build-time
macro such as `env!` or `include_str!`. The import shape does not model brace
groups: it asks whether the infrastructure name appears in a `use` statement as
a whole path segment, so no amount of nesting, aliasing, or member reordering
hides it. An earlier revision modelled the grammar with one alternative per
shape and was defeated three times — by `use std::{fs}`, then by
`use std::{fs as files}` (whose alias also hid the call site), and then by
`use std::{fmt::{self, Display}, fs as files}`, where an inner brace stopped
the group alternative short of the `fs`. The scan runs under ripgrep's
`--multiline` because a real `use` in `src/roadmap` spans lines, and a
line-at-a-time scan cannot see where such a statement ends. The rule matters
because nothing in the compiler enforces it: the resolved kernel is spliced
with a macro, and the obvious way to locate a file for `include!` is
`env!("CARGO_MANIFEST_DIR")`, which an earlier revision of this repository did.

Test files are exempt by name, since `src/roadmap/render_tests.rs` drives the
rendering path through the built binary and legitimately names `std::process`.
The exemption is by file rather than by region, so no brace count has to be
trusted, and `tests/domain_purity.rs` asserts it from both sides: the same text
in a production file must fail.

Like the verification-ledger check, the gate is necessary rather than
sufficient, and matching is textual. Before matching, one lexical pass replaces
comments and string literals with spaces while keeping every newline, so prose
that merely names a rejected type does not fail the gate and a finding still
reports its true source line. The boundary shapes accept any whitespace around
`::` and around a `use` path's braces, including a newline, so spacing cannot
hide an import. A path built from separate runtime pieces, rather than written
literally, remains out of reach; that is the boundary of a text scan rather
than a resolved one.

The gate is three focused modules. `scripts/purity_mask.pm` is the lexical
masker: it blanks comments, strings, raw strings, and character literals before
matching, strips a leading UTF-8 BOM and a leading shebang line, and reports a
read error rather than treating an unreadable source as empty. Crate-root `use`
trees are classified in `scripts/purity_uses.pm`, which counts `super` steps
against the source's module depth, so `use super::super::error::Result;` is a
violation in a file one level below `src/roadmap` and in a subdirectory
`mod.rs`, while the same spelling in a deeper file is not. The depth is derived
from the source's path relative to `src/roadmap`, never from the checkout's own
location, and a `mod.rs` is one step shallower because it names its directory's
module. It also tracks inline `mod` blocks, including raw and non-ASCII module
names, so a `super` inside `mod inner { … }` resolves against the enclosing
module, and it resolves an initial `self`, a `$crate` root, a raw `r#` member,
and a nested `super::{super::…}` group. Each member of a brace group is
classified with the same rules as the ungrouped form, so grouping an import
never changes its verdict. `scripts/purity_paths.pm` is the depth-aware
classifier for qualified paths outside a `use`, so a boundary type named in
place, such as `super::error::Result` in a `mod.rs`, is caught as the import
form is. `scripts/purity_mask.t` exercises all three directly and
`tests/domain_purity.rs` runs the gate over materialized trees, because a
masking or depth bug should name the construct that broke rather than an
unrelated import verdict.

Both this gate and the verification-ledger check run through the shared
`check-ripgrep` prerequisite, so a missing `rg` fails `make lint` before either
scan starts rather than inside one of them. `RG` selects a different executable
when ripgrep is installed under another name.

`check-domain-purity` also requires Perl on `PATH`, because the masking pass
and the use-tree classifier are Perl modules. `make check-domain-purity` and
`make lint` fail with a clear message when `perl` is missing, and `PERL`
selects a different executable when Perl is installed under another name or
path.

`MARKDOWN_PATHS` is a whitespace-separated list of existing Markdown paths to
format or lint. Use `make markdownfmt` for narrow Markdown maintenance;
`make fmt` remains repository-wide and can reformat unrelated Markdown files.
The `make fmt` and `make check-fmt` targets select tracked and unignored
untracked Markdown files directly through mdtablefix. The two indented-code
golden fixtures that are not formatter-stable have `.txt` extensions; their
contents remain byte-identical to the authored test data. Markdown linting
excludes `tests/fixtures/golden/**/*.md` through `.markdownlint-cli2.jsonc`; a
`fragment.md` fixture intentionally begins at the phase, step, or task heading
or list level it inserts rather than at a level 1 document title.

`make nixie` validates Mermaid diagrams in tracked Markdown files through the
CI-installed `merman-cli` renderer. The target runs one Markdown file at a time
and defaults both `NIXIE_MAX_CONCURRENCY` and `NIXIE_RENDERER_THREADS` to `1`,
so the default command is the serial comparison path used to prove CI
determinism. Contributors can still override the renderer job cap with, for
example, `NIXIE_MAX_CONCURRENCY=2 make nixie` when investigating local
performance, but the serial default is the gate that must pass before
committing Markdown changes.

## The build standard

Development, test, lint, and typecheck builds use the parallel `rustc` frontend
(`-Zthreads=8`) and, on Linux, the `mold` linker (`-Clink-arg=-fuse-ld=mold`).
The `[unstable]` table in `.cargo/config.toml` also sets
`embed-metadata = false`, so development builds link rlibs without embedded
metadata and keep only the separate metadata file. This belongs to the build
footprint settings alongside `debug = 0` in the development profile, and it
needs the nightly toolchain that `rust-toolchain.toml` pins; read the pin from
that file rather than from this guide.

These are defaults in `.cargo/config.toml`, which Cargo discovers on its own,
so a bare `cargo build` gets them. `mold` ships for Linux only, so the linker
flag lives in a Linux-only table and macOS and Windows keep their platform
linker. Cargo selects one `rustflags` source rather than merging them, so every
source repeats the same flags apart from the linker.

An assigned `RUSTFLAGS` replaces the configuration's flags, while Cargo uses
`CARGO_ENCODED_RUSTFLAGS` in preference when it is set. The Makefile therefore
assigns both sources: it builds `RUSTFLAGS` from `RUST_FLAGS` and the selected
route flags, and filters development-owned options from inherited
`CARGO_ENCODED_RUSTFLAGS` before appending those route flags. This preserves
other caller-encoded policy while removing `-Zthreads=8`, the Cranelift backend
selector, and the `mold` linker argument from the inherited source. Coverage
assigns warnings-only `RUSTFLAGS` and uses LLVM profiling; release uses
`RUST_FLAGS` and the LLVM release profile. Both routes omit the development
frontend and `mold` flags. Cargo has no per-profile `rustflags`, so a direct
`cargo build --release` uses the discovered configuration unless an environment
flag source is assigned.

On Linux, install `mold` before building: the configuration names it, so a
build without it fails at link time. CI installs it through `setup-rust`'s
`install-mold` input. `tests/build_standard_contract.rs` holds the standard. It
reads the configuration sources, the commands `make -n` prints for each
development target on a Linux host and a macOS host (each keeping the caller's
own `RUSTFLAGS`) and for the release target (the coverage exclusion is checked
in the workflow steps) on a Linux host, and the `setup-rust` steps of the CI
workflows (each must pass `install-mold`), so a flag lost through a recipe or
workflow edit fails there. The decision is recorded in
[ADR 001](adrs/adr-0001-rust-build-standard.md). The contract runs `make -n`,
so a direct `cargo test` needs GNU make on the `PATH`. It fails when `make` is
missing instead of skipping, so a missing tool cannot read as a pass.

### Cold-cache allowance for the trybuild tests

`.config/nextest.toml` keeps the 180 s per-test allowance that the coverage
action writes when a repository has no file of its own, and gives the
`compile_time` tests a bounded 30-minute allowance. They run a nested Cargo
that compiles the whole dependency graph, and a pull request has no warm
sccache directory until the default branch has written one (`setup-rust` owns
that directory and only a push to the default branch writes it). Before that
cache exists, the nested build alone can exceed 180 s on a GitHub-hosted
runner. Local cold builds may also queue through shared compiler admission; the
longer allowance keeps that legitimate wait within the test budget without
changing the compile-time assertions.

The aggregate no-op round-trip test invokes external formatters for every
conformant fixture. It has a separate, bounded nine-minute allowance for slower
shared-host execution. All fixtures and fidelity assertions remain enabled;
other ordinary tests retain the three-minute limit.

Mutation runs install the SHA-256-verified `cargo-nextest` 0.9.148 binary. The
`.cargo/mutants.toml` setting selects Nextest for the cargo-mutants baseline
and mutant tests, matching Make's Nextest route. Nextest does not run doctests,
so mutation runs omit the doctest pass that `make test` performs. Local
`cargo mutants` runs require `cargo-nextest` on the `PATH`; the setting has no
`cargo test` fallback. Mutation runs also install `ripgrep` alongside `clang`,
matching CI: the domain-purity baseline tests invoke `rg`, and
`make check-ripgrep` checks that prerequisite before the baseline. The workflow
provisions `mdtablefix` and `markdownlint-cli2` at the versions pinned in
`.github/workflows/ci.yml`. The named `make check-markdown-tools` preflight
verifies both formatter executables and their versions before mutation
enumeration and the unchanged-source baseline begin.

## 9. Workflow pins and Dependabot

Dependabot owns the upgrade of GitHub Actions and reusable workflows, including
calls into `leynos/shared-actions`. Contract tests that assert a caller's exact
commit SHA create a lockstep dependency: every time Dependabot opens a bump PR,
the test fails until a human edits the pinned constant to match. That defeats
the purpose of automated dependency updates and turns a routine bump into a
manual chore.

Contract tests may still verify the *shape* of a reusable-workflow caller. They
must not verify the specific SHA value.

- Do assert the workflow references the correct reusable workflow path.
- Do assert the ref is pinned to a full 40-character commit SHA, not a
  mutable branch such as `main` or `rolling`.
- Do assert the expected `on:` triggers, least-privilege `permissions:`, and
  the inputs the caller relies on.
- Do not hard-code the current SHA value as an expected string. Match it with
  a pattern instead.
- Do not fail a test purely because Dependabot bumped the pinned SHA.

```python
import re

SHA_RE = re.compile(r"^[0-9a-f]{40}$")


def test_uses_pinned_full_sha(caller_step):
    ref = caller_step["uses"].split("@")[-1]
    assert SHA_RE.match(ref), f"expected a 40-hex commit SHA, got {ref!r}"
```

If a workflow's behaviour genuinely depends on a feature only present from a
particular commit onwards, express that as a comment or a changelog note, not
as a test assertion on the SHA string.

## 10. Coverage administration and readiness

CV-005 has separate static and administrative prerequisites. The offline
`make test-workflow-contracts` gate validates the actual workflow files. Its
workflow-shape fixtures modify copies for mutation testing; they cannot prove
that a GitHub environment exists or that a secret has the correct scope. Keep
the live contract strict when an administrative prerequisite is missing.

The sole publisher is `coverage-main.yml`, job `coverage-publisher`, which runs
on pushes to `main` and already declares `environment: codescene`. The owner
must verify that this environment is provisioned and protected before readiness
and merge. If its policy is missing or has drifted, repair it through the
trusted administrative process and perform a fresh read-back. Do not remove the
workflow declaration or rely on a workflow to create or repair administrative
protection. PR workflows remain secret-free and cannot upload to CodeScene or
write the persistent coverage baseline. If `CS_ACCESS_TOKEN` is unavailable,
the publisher emits a fixed GitHub Actions warning that coverage was not
published; the upload step remains guarded. This warning reports a skipped
upload and does not prove that the environment or token has been provisioned.

The publisher runs the whole test suite, whose golden and formatter-boundary
tests run `mdtablefix` and `markdownlint-cli2` as subprocesses.
`coverage-main.yml` therefore installs both before it measures coverage, as
`ci.yml` does: `install-mdtablefix` at 0.6.1, and `markdownlint-cli2` from npm
at the version in `MARKDOWNLINT_CLI2_VERSION`, which must agree with `ci.yml`.
Without them every `Coverage (main)` run failed before the upload step (from
about 19 October). `tests/workflow_contracts/markdown_tools_test.py` holds both
installs and their order.

### Trusted owner checks

Run the read-only administrative verifier from an owner-reviewed checkout in a
trusted local session. Authenticate GitHub CLI as an authorized repository
owner or administrator with permission to read environments and deployment
policies. Keep those credentials outside PR workflows, logs, and committed
files. Review the verifier before executing it with administrative access;
executing arbitrary PR code with those credentials is not a readiness check.

```bash
python3 scripts/verify_codescene_environment.py --repo leynos/mapsplice
```

This command performs only GitHub API `GET` requests and exits non-zero when
the protection cannot be verified. It does not provision environments, read
secret values, upload coverage, or write a baseline. Its injected API client
and pure validation functions support offline tests without administrative
access; it is deliberately separate from `make test-workflow-contracts`.

Policy rules raise domain errors containing only a code and message. The
verifier translates these errors at its boundary and attaches trusted audit
operation and page context. API, pagination, and process errors remain in the
adapters. Generated link tests exercise permitted relation subsets and reject
changes to each required URL and paging field.

The command also emits JSON events on stderr for each API request and each
validation stage, followed by a session summary even on early failure. Fixed
operation and resource categories distinguish policy pages, their first-page
readback, and environment readback. Events contain bounded HTTP status or error
codes, outcomes, and monotonic elapsed milliseconds. The summary counts
requests, unique policy pages, page reads, request latency, and stage and
request outcomes, including drift, audit-cap rejection, timeout, and access
denial. These counters are process-local audit evidence rather than exported
monitoring metrics. Events exclude endpoints, repository names, response
bodies, headers, exception messages, and tokens; the existing human-readable
diagnostics remain available.

The verifier must read the `codescene` environment and enumerate every
deployment branch policy. Require `protected_branches: false` and
`custom_branch_policies: true`, with exactly one policy whose `name` is `main`
and whose `type` is `branch`. Tags, additional branches, and wildcard patterns
are not permitted. Missing or unreadable state, malformed responses, incomplete
pagination, and policy drift must block readiness. HTTP 403 means access was
denied; HTTP 404 means the resource was not found or was concealed from the
current identity. Neither response proves protection.

Before readiness and again immediately before merge, the owner must complete
these actions and record non-secret evidence:

1. Verify that `codescene` exists and repair it through the trusted
   administrative process if needed. Then run a fresh policy read-back. Record
   the repository, authenticated identity, UTC time, inspected Git head, policy
   flags, complete pagination, and the sole permitted branch policy. A
   committed response snapshot is historical evidence, never a substitute for
   the live check.
2. Provision `CS_ACCESS_TOKEN` as an environment-scoped secret. Read its
   metadata through the environment secrets API and record only its name,
   scope, and creation/update timestamps. Never retrieve, print, or commit its
   value. Token existence does not establish the policy or project identity.
3. Remove obsolete repository-level or organization-level token exposure
   through an authorized owner action. Read back repository secret metadata and
   any applicable organization secret access configuration to establish that
   PR-accessible routes no longer expose `CS_ACCESS_TOKEN`. If either inventory
   is unreadable or incomplete, record an unresolved prerequisite; do not infer
   removal.
4. Confirm in the trusted CodeScene administrative interface that the token
   belongs to the intended project for `leynos/mapsplice` and that the project
   tracks this repository and the main coverage publication. Record the
   verified project identity and mapping without its token. Do not invent a
   project identifier or treat a fixture as confirmation.
5. Keep `jobs.coverage-publisher.environment: codescene` on the existing
   publisher and proceed only after authorized protection evidence is
   available. Preserve its action pins, compiler route, coverage parity,
   concurrency, permissions, token guard, and sole baseline writer. Rerun the
   strict live contract and the full workflow-contract gate.

Repeat the live policy and secret-scope checks at least weekly and after
changes to environment settings, deployment policies, secret scope, or
administrative access. Any drift blocks readiness and merge until the owner
repairs and re-verifies it. A read-back is a point-in-time observation, not an
atomic guarantee that settings cannot subsequently change.

### Evidence boundaries

- **Static validation:** Offline mocked API tests exercise verifier behaviour;
  workflow contracts enforce the checked-out YAML trust boundary. Record the
  exact head and any uncommitted patch identity with their actual results.
- **Administrative verification:** Fresh owner-authorized reads establish
  environment policy and secret metadata. Record missing evidence explicitly.
- **Hosted PR coverage:** An actual run on the current PR head measures the
  secret-free PR lane. Local tests do not prove that hosted measurement.
- **Protected main publication:** The first post-merge main run must enter
  the protected environment and demonstrate the sole publisher's baseline write
  and guarded upload to the verified CodeScene project. PR coverage does not
  prove that publication.

Merge remains blocked while the administrative prerequisites, required gates,
or review findings are incomplete. The maintainer has deferred canonical Rust
environment-access policy publication and adoption to
[Concordat issue #157](https://github.com/leynos/concordat/issues/157); that
follow-up is outside this pull request. PR review status is tracked separately
from merge readiness.

The GitHub API references are:

- [Environments](https://docs.github.com/en/rest/deployments/environments)
- [Deployment branch policies](https://docs.github.com/en/rest/deployments/branch-policies)
- [Environment secret metadata](https://docs.github.com/en/rest/actions/secrets#get-an-environment-secret)

## Lint baseline

[`Cargo.toml`](../Cargo.toml) holds the package's Clippy, Rust, and rustdoc
lint levels. [`clippy.toml`](../clippy.toml) sets the argument limit to 4, the
line limit to 70, and the nesting limit to 4. Clippy's `cognitive_complexity`
scores code after macro expansion, so it counts branching a macro generated and
is not enabled. Whitaker's experimental `macro_aware_cognitive_complexity`
gates complexity at `max_complexity = 9`, CodeScene's ceiling, and
[`dylint.toml`](../dylint.toml) opts in with
`[whitaker] experimental = ["macro_aware_cognitive_complexity"]`. Fix a finding
by extracting named helpers, never by raising the threshold. The selected
estate baseline is Concordat revision
`902d034d9da8e7ca33a0d4032770519dd1609de2`; this repository also requires
`missing_assert_message`, `missing_docs_in_private_items`, and
`unsafe_code = "forbid"`. Fix findings in source. Any unavoidable exception
needs a narrow scope and a stated reason; do not use `#[allow]` to carry a
backlog.

This package has no Cargo workspace. If it gains one, put the authoritative
tables under `[workspace.lints.*]` and make every member inherit them with
`[lints] workspace = true`. Use the components in
[`rust-toolchain.toml`](../rust-toolchain.toml), including rustfmt and Clippy;
the build and verification routes also require their documented tools. Keep
environment access at an explicit CLI configuration boundary and inject an
environment reader into code that needs deterministic testing. The
`disallowed_methods` lint level is enabled, and `clippy.toml` forbids three
process-wide mutations in tests: `std::env::set_var`, `std::env::remove_var`,
and `std::env::set_current_dir`. The repository has no environment-wrapper
dependency. A site that cannot yet migrate carries a narrowly scoped
`#[expect(clippy::disallowed_methods, reason = ...)]`. These mutation bans do
not cover environment reads, so the environment-access rule above is still
enforced by review. The maintainer selected Netsuke as the reference for the
environment and current-directory bans. Canonical publication and consumer
adoption remain follow-up work in
[Concordat issue #157](https://github.com/leynos/concordat/issues/157).

The binding `make lint` documentation check runs
`cargo doc --workspace --no-deps` with
`RUSTDOCFLAGS='--cfg docsrs -D warnings'`. The doctest route uses the same
Rustdoc flags. This enables docs.rs-only documentation paths in both checks
while denying Rustdoc warnings.

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the estate canon; do not edit it).
The base ignores Helm chart templates (`**/charts/**/templates/`), so a tracked
file there is passed to yamllint but not checked, and a local `ignore` in
`.yamllint.yml` replaces that entry rather than adding to it. Run it from the
repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their Bash
and `sh` `run:` scripts when it is on `PATH` (it skips PowerShell steps).

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.

## Imported OrthoConfig reference

The imported OrthoConfig guides keep their original relative links to this
filename. The upstream developer guide is the one published with OrthoConfig
v0.12.0:

- [OrthoConfig developer's guide](https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/developers-guide.md)

### Development build standard

See
[the development build standard](https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/developers-guide.md#development-build-standard)
in the pinned upstream guide.

### The manual requirement schema contract

See
[the manual requirement schema contract](https://github.com/leynos/ortho-config/blob/00d273c3bf3fa0b8009195c67be354df907c4a41/docs/developers-guide.md#the-manual-requirement-schema-contract)
in the pinned upstream guide.

## Running uv through the helper

Every `uv` call in the Makefile goes through `scripts/uv_gate.py`, a copy of
the helper in
[shared-actions](https://github.com/leynos/shared-actions/tree/main/uv_gate),
with one exception, which does not use the helper: the spelling baseline
requires typos-config-builder at a release tag to be called directly. The
helper cleans the environment, uses the global uv cache, runs offline first,
and goes online at most once, only when uv proves a cache entry, a managed
Python or a Git source is missing. The copy is vendored byte for byte and is
never edited in place: the concordat `uv-gate-baseline` rule audits its digest,
so the repository's file-length and scripting-stack conventions do not apply to
it. A caller's `UV=/path/to/uv` is honoured by putting that uv's directory on
`PATH`, so the executable must be named `uv`. A Git-sourced tool that is not
cached yet needs uv 0.11.28 or newer; with an older uv, running the tool once
with `uvx` warms the cache.
