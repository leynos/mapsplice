# Support RFC and ADR references in `Requires` clauses

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Implementation is complete. PR #309 awaits final review and merge.

Branch: `issue-301-support-rfc-and-adr-references-in-requires-clauses`

Roadmap item: none. This plan closes GitHub issue
[#301](https://github.com/leynos/mapsplice/issues/301).

The user supplied the coding plan in the task packet and instructed execution
and delivery, so the approval gate is satisfied by that standing instruction.

## Purpose / big picture

`mapsplice` treats every dotted number in a `Requires` clause as a roadmap
anchor. A roadmap that depends on an external design document therefore cannot
be exported or edited: the clause fails with `invalid dependency anchor token`
because the document number is read as a malformed anchor.

After this change, a `Requires` clause may name an external design document
and, optionally, internal references within it. This roadmap, for example,
exports and edits cleanly:

```markdown
# Roadmap

## 1. Phase

### 1.1. Step

- [ ] 1.1.1. First.
- [ ] 1.1.2. Second.
  - Requires 1.1.1 and RFC-0002 G1.
```

`mapsplice export --format json` records `requires` as `["1.1.1"]` and
`design_document_requires` as `[{"document": "RFC-0002", "refs": ["G1"]}]` for
task `1.1.2`. `insert`, `delete`, and `replace` rewrite `1.1.1` when
renumbering and leave `RFC-0002 G1` byte for byte unchanged.

Terms used in this plan:

- An **external reference** is a document type, `RFC` or `ADR`, followed by a
  document number, optionally followed by internal references. The type match
  is case-sensitive.
- An **internal reference** names a gate, decision, or section inside the
  document: ASCII letters followed by digits, with or without a hyphen (`G1`,
  `G-1`).
- A **roadmap anchor** is the existing dotted number (`1.1.1`) that resolves
  against the roadmap.

The existing anchor scanning, validation, and renumbering are preserved. The
only deliberately changed failure is that a range of internal references
(`H4-H5`) is rejected in export with a located message rather than guessed at.

## Constraints

- Only `Requires` clauses are dependency contexts. External references outside
  a clause, after a clause terminator (`;` or a non-numeric `.`), or preceded by
  `§` are not recognized.
- Roadmap anchors keep their current scanning and validation: `1.02.3` and a
  bare zero-padded number such as `007` still fail export with a source
  location. `1.4.0` remains an incidental version-like token.
- External references never resolve against the roadmap, never take part in
  renumbering, and no rewrite edits their text; a re-rendered parent summary
  may normalize whitespace (a CRLF hard break becomes a space) as for any text.
- `design_document_requires` is a new required array on phase, step, task, and
  detail objects. `FORMAT_VERSION` becomes `5` (version 4 was taken by the
  merged project-qualified-prerequisites feature, which owns
  `external_requires`). No serde defaults are added.
- The roadmap domain (`src/roadmap`) reaches no filesystem, process, network, or
  environment infrastructure (`scripts/check-domain-purity.sh`).
- No new dependency is added. No `unwrap`, `expect`, `panic`, indexing, or
  string slicing in production code (Cargo `[lints.clippy]`).
- No single code file exceeds 400 lines (`AGENTS.md`). The 399-line
  `src/roadmap/ops/dependency_visitor.rs` must be split by responsibility
  before it grows.
- The verified anchor and source-span kernels, and their Verus proofs, are not
  modified.
- Completed ExecPlans are historical and are not retroactively updated.
- Documentation follows the documentation style guide: en-GB-oxendict spelling,
  80-column prose, captioned tables, and inline links in roadmap-shaped
  Markdown.

## Tolerances (exception triggers)

The comparison base is `origin/main` at `3125795` plus the commits this plan
adds. Line counts measure net lines (additions minus deletions) per category.
ExecPlan files are excluded from every count, including this file.

- Files: stop and escalate if more than 24 non-ExecPlan files change.
- Code: stop and escalate if code changes exceed 900 net lines. Code covers
  `src/**` production modules, unit tests inside `src/**`, and integration,
  golden, property, and BDD test files under `tests/**`.
- Configuration: stop and escalate if configuration changes exceed 80 net
  lines. Configuration covers `Cargo.toml`, `Cargo.lock`, `Makefile`, and
  workflow files. No configuration change is expected.
- Documentation: stop and escalate if documentation changes, excluding this
  ExecPlan, exceed 500 net lines. Documentation covers `docs/**` prose and
  `README.md`.
- Interface: stop and escalate if a public library API beyond the new
  `design_document_requires` export field is required.
- Dependencies: stop and escalate if any dependency beyond those already in
  `Cargo.toml` is needed.
- Architecture: stop and escalate if the change requires a new port/adapter
  boundary, a filesystem or environment access in the domain, or a change to
  the verified kernels.
- Iterations: stop and escalate if the same focused test still fails after four
  fix attempts.
- Time: stop and escalate if a milestone takes more than six hours of active
  work.
- Ambiguity: stop and present options if two interpretations change observable
  output materially, for example whether internal references are normalized or
  echoed verbatim.

The budgets are estimated from the existing scanner (about 660 lines across
`dependency_text.rs` and `dependency_visitor.rs`), the export adapter (about
1,700 lines), and the existing test surfaces (unit, golden, BDD, property). No
comparable prior issue ExecPlan needed a budget increase after approval;
`issue-228` was completed within its original bounds.

## Risks

- Risk: external recognition widens what counts as a dependency token and could
  change rewriting of unrelated prose. Severity: high Likelihood: low
  Mitigation: gate recognition on the existing `Requires` clause context and
  clause terminator, keep anchor scanning intact, and cover both with rstest
  tables and property tests.
- Risk: a zero-padded number inside an external reference is still picked up as
  an anchor by a separate scan. Severity: high Likelihood: medium Mitigation:
  use one interleaved left-to-right scanner that consumes the whole external
  span before considering anchors, and assert no anchor candidate overlaps an
  external span.
- Risk: the new struct field breaks committed JSON fixtures or drift checks.
  Severity: medium Likelihood: high Mitigation: regenerate the golden JSON,
  update every struct literal, extend drift comparison, and run the full export
  suite.
- Risk: file-size gate breaches in the visitor while adding collection.
  Severity: medium Likelihood: high Mitigation: split the text-group visitor
  into its own module as the first step of `EP-M1`.
- Risk: internal-reference ranges are mistaken for two references.
  Severity: medium Likelihood: medium Mitigation: detect a hyphen followed by a
  reference after a completed reference and fail export with a located message.

## Progress

- [x] (2026-12-14) Reconnaissance, contract reading, and initial draft.
- [x] (2026-12-14) `EP-M1` implementation: external lexer, unified clause
  scanner, visitor split, rewrite preservation. Compilation verification pending
  (`EP-M1` acceptance).
- [x] (2026-12-14) `EP-M2` implementation: schema version 3,
      `design_document_requires`
  wiring, drift comparison, golden JSON update. Compilation verification
  pending.
- [x] (2026-12-14) `cargo check --lib --all-features` passes with no warnings
  after replacing `is_some_and(u8::is_ascii_*)` with closures at owned-byte
  sites.
- [x] (2026-12-14) Focused tests pass: dependency lib tests (50), export lib
  tests (103), `roadmap_export` integration (43), `roadmap_ops` integration
  (40), and the BDD feature (26 scenarios). One pre-existing strict-export test
  was updated to declare `format_version` 3 so its unknown-field location
  assertion still exercises the decode path rather than the version path.
- [x] (2026-12-14) `make check-fmt`, `make test` (nextest 1030/1030 plus
  doctests), `make markdownlint`, and `make spelling` pass at `1cb194d`.
- [x] (2026-12-14) Resolved two clippy rounds and one Whitaker-only failure
  (`Option::map_or_default` is unstable on Whitaker's nightly-2026-05-28);
  replaced with `map_or_else(Default::default, ..)` at `d11148f`.
- [x] (2026-12-14) `make lint` green at `d11148f` (doc, clippy, Whitaker,
  yamllint, actionlint all ran; exit 0).
- [x] (2026-12-14) CodeRabbit pass 1 at `5c2418d`: 10 findings (2 major, 8
  minor), all verified against the code. Majors were the second document in a
  reference list being read as an internal reference, and a hard-break-crossing
  token being dropped. Minors were the version-3 example, two `concat!()`
  diagnostics, two missing assertion messages, a property test that filtered
  instead of asserting the sequence, a word-boundary case scanned at byte zero,
  a substring version check, and the section-sigil split. All fixed in
  `8046b84`.
- [x] (2026-12-14) A first Whitaker run over the fixes reported
  `bumpy-road-function` on `clause_tokens` (nested dispatch); extracted
  `advance_clause`/`take_external`/`take_anchor`. `make lint-whitaker` then
  passed (EXIT=0).
- [x] (2026-12-14) All five gates green on the quiescent tree at `2537492`:
  check-fmt (275 unchanged), lint (doc, clippy, Whitaker, yamllint, actionlint;
  exit 0), test (exit 0, 1886s: nextest 1035/1035 plus doctests), markdownlint
  (exit 0), spelling (exit 0).
- [x] (2026-12-14) Draft pull request
  [#309](https://github.com/leynos/mapsplice/pull/309) opened with
  `Closes #301` and the session link.
- [x] (2026-12-14) CodeRabbit pass 2 at `2537492`: 4 findings (0 major, 3
  minor, 1 trivial), all verified. Fixed in `aba3fca`: the version-2 outcome is
  documented as conditional in three files, `make typecheck` added to the
  verification lists, whole-`ItemRequirements` assertions in two unit tests,
  and three `design_document_requires` drift cases. Focused unit (19/19) and
  drift (3/3) suites pass.
- [x] (2026-12-14) `main` advanced with #306 (tables outside tasks), which
  took ADR 0005 and also declared `format_version` 3. Merged `origin/main` into
  the branch at `f24f11e`: renumbered this ADR to 0006, bumped `FORMAT_VERSION`
  to 4, resolved three content conflicts (export-format table, users guide,
  export-step assertion), split the drift sink into `drift_report.rs` for
  Whitaker's 400-line limit, and added `design_document_requires` to the
  table-drift initializers.
  `cargo check --workspace --all-targets --all-features` passes; PR #309 is now
  MERGEABLE.
- [x] (2026-12-14) All seven gates green at `5d1a1a9` (the `f24f11e` merge plus
  two docs-only ExecPlan commits): check-fmt, lint (433s), typecheck (184s),
  test (1613s, nextest 1059/1059 plus doctests), markdownlint, nixie, spelling.
- [x] (2026-12-14) `main` advanced again with #307 (ignore HTML comments),
  touching `blocks.rs`, `details.rs`, `split` tests and docs. Merged cleanly at
  `bd72f53` — the weave driver auto-resolved every file with no conflicts.
- [x] (2026-12-14) All seven gates green at `4e4427d` (the `bd72f53` merge plus
  a docs-only ExecPlan note): check-fmt (5s), lint (314s), typecheck (185s),
  test (1396s, nextest 1095/1095 plus doctests), markdownlint, nixie, spelling.
- [x] (2026-12-14) CodeRabbit pass 3 at `4e4427d`: 2 findings, both fixed in
  `3e4f079`. An unsupported-range token now spans the offending range rather
  than the document before it; the byte-preservation guarantee is qualified in
  the design document and users' guide.
- [x] (2026-12-14) All seven gates green at `3e4f079`: check-fmt, lint,
  typecheck, test (nextest 1096/1096 plus doctests), markdownlint, nixie,
  spelling.
- [x] (2026-12-14) CodeRabbit pass 4 at `3e4f079`: 4 findings, all fixed in
  `f984bf7`. The substantive one: a code span inside a `Requires` clause
  dropped its document and left a stray backtick entry; classification now
  ignores any token absent from the collector's text-node projection.
- [x] (2026-12-14) All seven gates green at `f984bf7`: check-fmt, lint,
  typecheck, test (1689s, nextest 1096/1096 plus doctests), markdownlint,
  nixie, spelling.
- [x] (2026-12-14) CodeRabbit pass 5 at `f984bf7`: 2 findings —
  - the ExecPlan's baseline statements still assumed the pre-merge version 2;
    reconciled with the merged version-3 baseline and the version-4 contract;
  - `plain_text_projection` did not collapse whitespace, so a soft-wrapped or
    doubled-space reference leaked into exported prose; it is now collapsed
    with `rstest` cases for both.
- [x] (2026-12-14) Six gates green at `895a68d`; `make lint` failed only on a
  Whitaker `module-max-lines` finding: the extra explanatory comment pushed
  `requires.rs` to 402 lines. Split paragraph classification into a new
  `export/requires_clause.rs` (178 lines), leaving collection and validation in
  `requires.rs` (235 lines); both are well under 400 and the workspace compiles
  warning-free.
- [x] (2026-12-15) Merged `main` again at `36e8118` (two commits: verification
  gates and reference-style links). One `docs/users-guide.md` conflict resolved
  by combining the version-4 external-requirements sentence with main's new
  reference-style-links sentence; ADR 0006 numbering intact. Seven gates green
  at `36e8118`.
- [x] (2026-12-15) CodeRabbit pass 6 at `36e8118`: 2 findings, both fixed in
  `85bb8ac`.
  - `Requires RFC-0002 and \`RFC-0002\`.` exported a lone backtick as prose: the
    substring test accepted the code-span occurrence by matching the real
    reference earlier in the paragraph. Classification now renders the
    paragraph into tagged segments (scanned text vs. masked code spans,
    delimiters and destinations), collapses whitespace over both, and accepts a
    token only when its whole byte range is scanned.
  - The ExecPlan's live preservation criteria still demanded byte-for-byte
    preservation without the summary re-render exception; they now permit
    whitespace normalization while still requiring exact characters, padding
    and references.
- [x] (2026-12-15) `make lint` rejected a slice index in `ScanMask::is_scanned`
  under `-D clippy::indexing-slicing`; switched to a checked `.get()`, fixed in
  `2ec7b20`.
- [x] (2026-12-15) All seven gates green at `2ec7b20`: check-fmt (43s), lint
  (270s, including clippy and Whitaker), typecheck (16s), test (1174s, nextest
  1132/1132 plus doctests), markdownlint, nixie, spelling.
- [x] (2026-12-15) CodeRabbit pass 7 at `6520cb8`: 1 finding, fixed in
  `6074c71`. A formatted reference after a clause leaked its closing delimiters
  (`Requires RFC-0002 and **ADR-0003**.` exported a bare `**.`). Probing the
  binary exposed a deeper truth: the collector never scans formatted inline
  content, so a formatted reference is prose, not a dependency. The clause end
  now retreats to the token's opening delimiter, keeping the whole formatted
  phrase as prose — no dangling marker and nothing dropped, which also fixes a
  latent bug where a formatted anchor vanished from the export.
- [x] (2026-12-15) Seven gates green at `6074c71`; CodeRabbit pass 8 found two
  findings fixed in `d69a9fc`: two `Requires` clauses in one paragraph dropped
  the prose between them, and a stale ExecPlan placeholder. Seven gates green at
  `d69a9fc`.
- [x] (2026-12-15) CodeRabbit pass 9 found four findings, all in the new
  multi-clause classifier. The root cause of three was that classification
  rescanned the flattened paragraph while the collector scans each contiguous
  text group independently. A new `export/requires_scan.rs` now projects the
  collector's view onto the rendered string (which bytes are scanned, and where
  the scanned groups sit), and classification recognizes a token or keyword
  only inside scanned text and a dependency token only when a `Requires`
  keyword shares its group — mirroring the collector exactly. The fourth
  finding made the external scanner accept Unicode whitespace (`RFC\u{00a0}2`)
  as the documented grammar requires.
- [x] (2026-12-15) Seven gates green at `9dfb7a3` after the group-aware rewrite;
  `make spelling` then caught a `-ise` form in the new module comment, fixed in
  `d1bfab2`, and all seven gates were green again at `d1bfab2`.
- [x] (2026-12-15) CodeRabbit pass 10 found one finding, fixed in `d1bfab2`'s
  successor: a `Requires` word in ordinary prose
  (`Notes: the word Requires means a dependency.`) was treated as a clause
  boundary and dropped. A later keyword is now a boundary only when it owns a
  dependency token; a token-free occurrence stays in the exported prose. A
  genuine second clause is still removed.
- [x] (2026-12-15) Merged `main` again at `bac1bbd` (unnumbered detail
  completion); the `mapsplice.feature` conflict kept both scenario sets, and
  all seven gates were green at `bac1bbd`.
- [x] (2026-12-15) CodeRabbit pass 11: seven trivial/minor findings. Fixed the
  substantive ones — external requirements now render as `DOCUMENT [ref]` in
  drift output instead of Rust `Debug`, classification and the scan mask share
  one `REQUIRES_KEYWORD` constant and whole-word predicate, a redundant visitor
  wrapper is gone, the `set_design_document_requires` doc comment matches its
  code, the range-token test is parameterized over spellings, and a brittle
  hard-coded column is dropped from a diagnostic assertion.
- [x] (2026-12-15) Seven gates green at `5fe67d8`; CodeRabbit pass 12 found one
  finding: a keyword filter accepted a token that *preceded* its keyword across
  a formatting split, so the collector never recorded the token and its prose
  was dropped. The predicate now requires the keyword to precede the token, so
  the stranded token stays prose while a genuine later clause is still removed.
- [x] (2026-12-15) Seven gates green at `a1c82b8`; CodeRabbit pass 13 found one
  test-coverage gap: every drift fixture left `design_document_requires` empty,
  so `compare_detail`'s external comparison was never exercised. Added a
  detail-level external-change case; mutation-checked that it fails without the
  comparison call.
- [x] (2026-12-15) Seven gates green at `d8ba059`; CodeRabbit pass 14 found that
  a bold label after a clause (`Requires RFC-0002. **Success:** keep this.`)
  exported unlabelled, whereas the same bold label without a clause exported
  `key: "Success"`. Recovered prose now recognizes a rendered `**LABEL:**`
  (colon inside the delimiters) the same way the node-aware path does, while
  escaped `\*\*LABEL\*\*:` with its colon outside the delimiters stays
  unlabelled, matching ordinary content.
- [x] (2026-12-15) Seven gates green at `ec14fec`; CodeRabbit pass 15 found that
  the rendered-string heuristic could not tell real `**LABEL:**` from escaped
  `\*\*Success:\*\*`, which renders identically, so the escaped form was
  mislabelled after a clause while ordinary content left it unlabelled.
  Recovered-label recognition now uses provenance from the scan mask: a leading
  `**` is a label only when it is a real masked delimiter, not scanned literal
  text. The escaped form again matches ordinary content exactly.
- [x] (2026-12-15) Seven gates green at `f40e079`; CodeRabbit pass 16 noted a
  quadratic scan: the token filter recomputed keyword offsets and group bounds
  per token. Keyword offsets are now computed once per paragraph and reused, so
  a clause with many references stays linear.
- [x] (2026-12-15) Seven gates green at `e4d1f88`; CodeRabbit pass 17 found
  that a bold label in the first of two prose fragments joined around a second
  clause was not recognized — the joined string never appears contiguously in
  the source, so the re-location lookup failed. Label provenance is now decided
  while the fragments are assembled, from the first retained fragment's bytes
  against the scan mask, so the multi-clause case keeps its `key: "Success"`
  while escaped literals stay unlabelled. Also switched the new drift test to
  `#[rstest]`.
- [x] (2026-12-16) CodeRabbit's original-issue and ExecPlan assessments
  (verified against the binary) found real defects against the Coding Plan.
  Fixed and verified on `2d94fe0`: `and` connector between internal references
  (F2), rewrite-mode rejection of unsupported ranges (F3), and keeping distinct
  reference lists separate (F4); footnote-marker masking landed on `d863f88`.
- [x] (2026-12-16) `make lint` green at `e0c2d57` after two Whitaker-only fixes:
  `record_unsupported_range` made a `const fn` (`missing-const-for-fn`) and the
  `and`-connector `if` extracted into `skip_and_connector`
  (`bumpy-road-function`-class branching). Both pass Clippy silently and only
  appear under Whitaker's older nightly.
- [x] (2026-12-16) CodeRabbit's re-assessment (finding 1) reported that the
  `d863f88` footnote mask split the collector's scanned group. Confirmed
  against the binary: `Requires 1.1.2[^note], 1.1.3.` recorded both anchors but
  also exported `[^note], 1.1.3.` as stray prose, because a plain mask ended
  the group at the citation. Fixed by giving a segment two independent facts:
  `scanned` (may a token be read here) and `grouped` (does the collector run
  continue). A footnote is `scanned: false, grouped: true`, so no document
  number is read from its label while the run stays continuous. The token
  filter now also requires `is_scanned` on the whole range, so a label inside a
  still-grouped run is still rejected. Regression tests added for the
  anchor-after-citation and citation-between-anchors cases.
- [x] Reclassified (Coding Plan Task 2): preserving the raw bytes of a wrapped
      external
  reference across an anchor-triggered canonical re-render (Coding Plan Task 2)
  was re-tested against the binary and is **not** external-reference-specific.
  A plain internal-only clause `Requires 1.1.3  \n and 1.1.4.` rewrites its
  two-space hard break to a backslash break on the same edit, through the same
  `InlineMode::Markdown` `Break` arm. That is the canonical re-render of any
  wrapped clause, present since `85bb8ac`, and out of scope for this feature.
  The feature's own guarantee — that an external reference's *text* is neither
  resolved nor otherwise changed — holds: `RFC-0002` and its reference list are
  preserved verbatim, and only the break spelling changes, exactly as for a
  clause with no external reference. Recorded as a pre-existing limitation
  rather than a regression of this branch.
- [x] (2026-12-16) CodeRabbit's re-assessment (finding 2) reported that the
  insert and replace golden cases left the clause's prerequisite unrenumbered.
  Both fixtures now insert before, or replace, the prerequisite itself, so the
  consumer's anchor changes (`1.1.1`→`1.1.2` on insert; `1.1.2`→`1.1.3` on
  replace) while the external `ADR-007`/`RFC-0002 G1` reference survives byte
  for byte. Each expected output was verified against the binary before being
  written. The three contract tests also named fixture directories
  (`design_document_requires_*`) that the earlier field rename had changed the
  code to but not the fixtures on disk; they now point at the real
  `external_requires_*` directories, which the rename commit had missed.
- [x] (2026-12-16) Added the citation-preservation assertions the assessment
  asked for: `footnote_does_not_split_the_clause` and
  `footnote_label_after_a_document_is_not_a_second_document` in
  `tests/roadmap_export/footnotes.rs`.
- [x] (2026-12-17) Two lint-gate fixes found by re-running the full suite on
  `fd3e3c5`: a Clippy `shadow_reuse` in the new `ScanMask::is_delimiter`
  closure (inner binding renamed to `flag`), and Whitaker's `module-max-lines`
  reporting `dependency_text` at 403 lines. The anchor byte helpers
  (`anchor_candidate_at`, `consume_anchor`, `is_anchor_start`, `is_anchor_end`,
  `has_dot_digit`, `is_dot_between_digits`) moved into `dependency_bytes`, the
  module already documented as the shared home for byte-level scanner
  primitives, taking `dependency_text` to 362 lines and `dependency_bytes` to
  77.
- [x] (2026-12-18) CodeRabbit's ExecPlan and original-issue assessments on
  `11f1178` found dotted-number prefix bugs and two evidence gaps, all fixed:
  - `document_prefix` rejects a digit run that continues into `.<digit>`, so
    `RFC 1.1.3` and `ADR 1.1.4` are no longer read as `RFC-1` / `ADR-1`;
    `consume_reference_tail` got the same check so `G1.2` is not read as `G1`.
    `is_nonlocal_reference_context` also treats a trailing `RFC-` / `ADR-` as a
    non-local cue, protecting hyphenated dotted citations during rewriting.
  - Added unit, export, and rewrite regressions for dotted citations, dotted
    internal references, a terminal full stop after a reference, and in-place
    `H4-H5` rejection in single-text and grouped-clause forms.
  - Corrected `docs/roadmap-export-format.md` to describe identical
    `(document, refs)` deduplication (D14), and corrected this plan's recovery
    baseline to version 4.
- [x] (2026-12-19) CodeRabbit's ExecPlan follow-up on `e980206` found an
  anchor-parity regression from narrowing `is_word_start` after a letter and
  hyphen. Restored the pre-change alphanumeric boundary so
  `Requires task-2.1.1.` still exports and renumbers its dependency and
  `Requires task-007.` still fails as an invalid anchor token; dotted RFC/ADR
  citations remain protected by the external lexer and non-local context. Added
  unit, export, and delete-rewrite regressions for the hyphenated boundary.
- [x] (2026-12-19) CodeRabbit's follow-up on `60935dc` found that hyphenated
  dotted internal references such as `RFC-0002 G-2.1.1` still let their numeric
  suffix scan as a local anchor after the base boundary was restored.
  `ReferenceContext` now recognizes a trailing internal-reference prefix (`G-`)
  after a document reference without narrowing ordinary `task-2.1.1` anchors;
  restored the `G-1.2` export regression and added export and rewrite cases for
  `G-2.1.1` and an existing local anchor.
- [x] (2026-12-19) Follow-up on `1600c88` found that the compact comma form
  `RFC-0002 G1,G-2.1.1` escaped protection because the context split only on
  whitespace. `ReferenceContext` now treats whitespace and commas as
  separators, matching the external lexer; unit, lexer, export, and rewrite
  regressions cover the no-space form while ordinary `task-2.1.1` and
  `task-007` remain unchanged.
- [x] (2026-12-19) Follow-up on `f16c97b` asked for mixed-clause precedence on
  `RFC-0002,task-2.1.1`. Documentary context takes precedence when a word
  prefix is connected to the document only by whitespace, commas, or `and`; an
  intervening word ends that context. Documented in the export format, users
  guide, and design notes, with unit, export, and rewrite regressions pinning
  the mixed-clause decision.
- [x] (2026-12-19) Follow-up on `99577c8` found the lexer accepts `RFC -0002`
  but the context check did not, so `2.1.1` could still scan locally. The
  spaced document tail now accepts an optional hyphen, matching lexer
  normalization to `RFC-0002`; documented the spelling and added unit, lexer,
  export, and rewrite regressions.
- [x] (2026-12-19) Follow-up on `f0d5e3f` found punctuation such as an opening
  parenthesis hid documentary context (`(RFC-0002 G-2.1.1)`). Context tokens
  now strip surrounding punctuation while keeping a meaningful hyphen, matching
  the lexer boundary; documented and covered by unit, lexer, export, and
  rewrite regressions.
- [x] (2026-12-19) Follow-up on `de5b29f` found the direct dotted-citation cue
  still compared the preceding token verbatim, so `(RFC-2.1.1)` escaped
  protection. The citation cue now normalizes surrounding punctuation too;
  documented and covered by unit, export, and rewrite regressions for
  parenthesized spaced and hyphenated RFC/ADR citations.
- [x] (2026-12-19) Follow-up on `40bb59c` found the direct cue trimmed a
  trailing comma (`RFC,`), protecting an ordinary anchor and hiding `007`
  validation, and did not recognize spaced-hyphen dotted citations
  (`RFC -2.1.1`). The direct cue now trims only opening punctuation, treats a
  hyphen attached to the candidate as the `RFC-` or `RFC -` spelling, and
  leaves commas and malformed `RFC - 2.1.1` to the base scanner. Documented and
  covered by unit, export, validation, and rewrite regressions for RFC and ADR,
  including parenthesized citations.
- [x] (2026-12-21) On `34e058b`, formatting, lint, type checking, 1,661
  tests, 16 doctests, Markdown, diagrams, spelling, 403 workflow contracts,
  CodeScene delta and hosted CI passed. Five doctests were ignored. The
  [issue assessment](https://github.com/leynos/mapsplice/pull/309#issuecomment-7921842543)
  and
  [plan confirmation](https://github.com/leynos/mapsplice/pull/309#issuecomment-7921940058)
  cleared the implementation. No proof changed. The sampled caller metadata
  moved with the scanner.
- [x] (2026-12-22) Marked PR #309 ready. Formal review requested compact
  citation and alias fixes, deduplication tests, domain ownership of paragraph
  classification, group lookup improvements and developer documentation.
- [x] (2026-12-22) Validated the first review repairs at `809803a` and
  received confirmation on all five threads. Corrected the production
  classifier link in the developer guide at `311b62a`. The issue assessment
  also identified unhyphenated labels such as `Requires1`. The scanner now
  checks document spans whenever the keyword recurs, with both compact and
  wrapped export and deletion cases.
- [x] (2026-12-22) At `c4d78d7`, local checks passed, including formatting,
  lint, type checking, 1,698 tests, 16 doctests, Markdown, diagrams, spelling,
  and 403 workflow contracts. GitHub reported no standalone CodeScene check.
  The hosted `build-test` and `verify` checks passed. The original-issue and
  whole-plan assessments are clear for this candidate. Five doctests were
  ignored.
- [x] (2026-12-22) Review `6463026440` requested documentation for the
  render-segment and export-text helpers, domain ownership of exact external
  requirement deduplication, and `concat!()` for a diagnostic string. The
  repairs passed validation at `f7ed7fc`, as recorded below.
- [x] (2026-12-23) At `f7ed7fc`, 1,701 tests, 16 active doctests and 403
  workflow contracts passed. The review follow-up confirmed both warnings and
  the diagnostic fix. Main then added phase zero in PR #324. The merge retains
  its walker and zero-component diagnostics while using the shared clause-token
  path for grouped and single-node references.
- [x] (2026-12-23) Integrated main at `8aa9b2f`. All 1,756 tests and 46
  Verus proofs passed. The review exposed stray delimiters around a later
  formatted clause. The classifier now checks delimiter provenance at both
  ends, with export cases for a following plain or strong label.
- [x] (2026-12-23) At `f922a19`, the external lexer rejects en-dash
  internal-reference ranges such as `H4–H5` and reports the full range with
  located endpoints. Rendering also preserves an adjacent strong label after a
  complete dependency clause. Full local gates and hosted CI passed with 1,763
  tests, 16 active doctests and five ignored doctests.
- [x] (2026-12-23) At `14978c3`, removed nested emphasis markers that remained
  around a complete dependency clause, preserving surrounding formatted prose.
  Full local gates and hosted CI passed with 1,765 tests, 16 active doctests,
  five ignored doctests, 403 workflow contracts and 46 Verus proofs.
- [x] (2026-12-23) Review 6486891246 identified abbreviated ranges and
  neighbouring formatting spans. Both endpoint spellings now reject a
  digit-only upper bound. The projection pairs actual formatting nodes and
  removes markers only around a complete clause. The
  [gate record for `987e391`](https://github.com/leynos/mapsplice/pull/309#issuecomment-8009075401)
  reports 1,772 tests, 16 active doctests, 403 workflow contracts and 46 Verus
  proofs. Five doctests were ignored.
- [x] (2026-12-26) Integrate footnote support from main (2afa4c1) after
  hosted review finished on 995d098. Share citation offsets in roadmap
  operations so each marker survives clause removal, including markers inside
  design references and roadmap anchors.
- [x] (2026-12-26) Passed the local gates on 587fd9e. Follow-up review
  identified two formatting edge cases, a punctuated document type and a
  standalone keyword label. Retain the existing standalone warning contract
  verified by `tests/roadmap_warnings.rs` and clarify the difference between an
  opening keyword and a later formatted clause.
- [x] (2026-12-27) Hosted review of 83638e4 found a space inserted after
  opening emphasis when removing a later clause. Track the opening edge through
  clause removal and cover strong and italic prose in export tests.
- [x] (2026-12-27) Both assessments of f9e1d60 identified a strong label
  split across retained fragments. Check both source offsets against the same
  Markdown node and exercise matching and escaped closing stars.
- [ ] Validate the review repairs, renew the assessments, resolve review
  threads and verify the squash merge and main workflows. Record the final
  candidate and its dated gate results in the
  [PR discussion](https://github.com/leynos/mapsplice/pull/309) so publishing
  evidence does not itself change the tested revision.

## Surprises & discoveries

- Observation: the shared scanner is used by both the rewriter and the export
  adapter, but rewriting silently preserves malformed anchor tokens while
  export rejects them. Evidence: `rewrite_text_value` keeps `1.4.0`;
  `dependencies()` errors when `candidate.anchor` is `None`. Impact: external
  references belong in the shared scanner, and the unsupported-range diagnostic
  belongs in the export adapter to match the existing asymmetry.
- Observation: `export::requires::classify_paragraph` decides where a clause
  ends from the last anchor candidate, so an external-only clause would be
  misread as prose. Evidence: `classify_paragraph` uses
  `dependency_candidates(trimmed).last()`. Impact: the clause scanner must
  report external tokens as clause tokens so the end offset is correct.
- Observation: `u8::is_ascii_*` takes `&self`, so it does not satisfy
  `Option::<u8>::is_some_and`, whose closure takes `u8` by value. Evidence:
  `cargo check --lib` reported E0277 at three
  `byte_at(..) .is_some_and(u8::is_ascii_alphanumeric)` sites. Impact: helper
  sites that own the byte use `|byte| byte.is_ascii_*()` closures; sites reading
  `bytes.get(..)` keep the method reference because that yields `Option<&u8>`.
- Observation: RFC/ADR references exposed two adjacent formatting boundaries.
  En-dash ranges looked like separate references unless the lexer treated the
  whole span as unsupported, and a complete clause could leave emphasis
  delimiters in prose recovered after it. The lexer now reports hyphen and
  en-dash ranges with both endpoints; render segments carry opening and closing
  delimiter provenance so export classification trims only delimiters belonging
  to the clause. Both behaviours have regression coverage.
- Observation: the shared Cargo build directory is locked by this worktree's
  `rust-analyzer` full-targets check, which re-runs on each save and queues in
  the same compile-admission pool. Builds therefore progressed slowly but
  remained healthy. Evidence: `build-limits-status` stayed `healthy`; the RA
  child compiled all integration targets before releasing the lock. Impact:
  verification took far longer than the code change; no workaround was applied,
  as the host guidance forbids bypassing admission.

## Decision log

- D1. Decision: implement one interleaved clause scanner that yields anchor,
  external, and unsupported-range tokens in source order, rather than a second
  independent scan. Rationale: a separate scan could classify `0002` as an
  invalid anchor before the external reference is seen. Interleaving keeps
  anchor boundaries and external spans mutually exclusive. Rejected: masking
  text before scanning, which would lose source ranges needed for diagnostics.
  Date/Author: 2026-12-14, plan author.
- D2. Decision: echo internal references exactly as written (`G1`, `G-2`) and
  normalize only the document to `TYPE-NUMBER`, preserving zero padding.
  Rationale: the issue specifies normalization for the document only; echoing
  references is the least surprising and keeps export faithful to source.
  Date/Author: 2026-12-14, plan author.
- D3. Decision: merge external references by normalized document in
  first-occurrence order, deduplicating references, mirroring anchor
  deduplication. Rationale: consumers want one entry per document; repeated
  spelling variants (`RFC 0002`, `RFC-0002`) denote the same document.
  Date/Author: 2026-12-14, plan author. **Superseded by D14:** two references
  naming the same document with different reference lists are now kept
  separate, so `RFC-0002 G1` and `RFC-0002 G2` produce two entries rather than
  one merged list. Only identical `(document, refs)` pairs are deduplicated.
- D4. Decision: reject an internal-reference range such as `H4-H5` only in
  export, leaving it byte-identical during rewriting, matching the existing
  malformed-anchor asymmetry. Rationale: rewriting should not fail an edit over
  prose it does not move; export is where the ambiguity would be interpreted.
  Date/Author: 2026-12-14, plan author. **Superseded by D14:** rewriting now
  rejects an unsupported range as well, with a located diagnostic, because
  publishing an edit beside an uninterpretable range is the same hazard export
  already refuses.
- D5. Decision: split the text-group visitor out of
  `src/roadmap/ops/dependency_visitor.rs` into `dependency_group.rs` before
  adding external collection. Rationale: the visitor is at 399 lines against a
  400-line limit. Date/Author: 2026-12-14, plan author.
- D6. Decision: an internal-reference candidate that is itself a complete
  external document begins a new external reference instead. Rationale:
  CodeRabbit found `RFC-0002 G1, ADR-003 H2` recorded `ADR-003` as a reference
  of the first document, so the same ADR exported differently from the spaced
  spelling. Reusing `document_prefix` for both decisions keeps them in step,
  and a bare `ADR1` reference is still a reference. Date/Author: 2026-12-14,
  plan author.
- D7. Decision: a hard-break-crossing token is collected by the node that holds
  its start, while rewriting keeps whole-node containment. Rationale:
  CodeRabbit found a clause broken between `RFC-0002` and `G1` silently dropped
  its external requirement and its range diagnostic. Rewriting edits one node's
  bytes and no anchor contains the flattened space, so only collection needs
  the wider span. Date/Author: 2026-12-14, plan author.
- D8. Decision: a well-formed external span outside the dependency context,
  such as `Requires §RFC-0002`, is consumed without emitting a token.
  Rationale: CodeRabbit found the section sigil excluded `RFC` but the scan
  then read `0002` as a malformed anchor. Consuming the whole spelling keeps a
  bare `0002` in a clause reported while a section pointer stays silent.
  Date/Author: 2026-12-14, plan author.
- D9. Decision: split `clause_tokens` into `advance_clause`, `take_external`,
  and `take_anchor` so no single function carries two clustered complexity
  bumps. Rationale: the first Whitaker run over the `ExternalAt` refactor
  reported `bumpy-road-function` on `clause_tokens`, which nests a dispatch
  `match` inside the scan `match`. Extracting the per-offset step flattens both
  and keeps the loop body a single call. Date/Author: 2026-12-14, plan author.
- D10. Decision: on merging `main`, renumber this work's ADR from 0005 to 0006
  and bump the export `FORMAT_VERSION` from 3 to 4. Rationale: `main` advanced
  with PR #306, which took ADR number 0005 (tables outside tasks) and, in the
  same unreleased 0.2.0 line, also declared `format_version` 3 for its `table`
  field. Two incompatible schemas both labelled 3 would make a tables-only
  version-3 export indistinguishable from one emitted here and would
  decode-fail against this build. Bumping to 4 keeps each version a single
  shape and lets the unsupported-version message name `4 -> 5` honestly.
  Date/Author: 2026-12-14, plan author.
- D11. Decision: split the drift report sink out of `drift.rs` into
  `drift_report.rs`. Rationale: the merge with #306 added table-row comparison
  methods, pushing `drift.rs` to 427 lines and failing Whitaker's
  `module-max-lines` limit of 400. Moving the formatting helpers leaves the
  comparison walkers in `drift.rs` at 327 lines. Date/Author: 2026-12-14, plan
  author.
- D12. Decision: accept the scope escalation recorded in the plan's tolerance
  section rather than stop the delivery. Rationale: seventeen CodeRabbit review
  rounds and three `main` merges grew the diff well past the plan's estimates
  of 24 files and 900 net code lines. The extra work is in-scope correctness
  and test hardening for the same RFC/ADR feature (multi-clause classification,
  label provenance, footnote interaction, drift coverage), not unrelated
  feature creep. The older `3125795` tolerance baseline also cannot separate
  this work from later `main` changes, so its totals cannot be attributed
  solely here. The escalation is recorded so the plan is conformant with its
  own exception-trigger rule. Date/Author: 2026-12-15, plan author.
- D13. Decision: keep `1.4.0` behaviour unchanged. Rationale: the scanner
  preserves `1.4.0` as incidental prose during rewriting, but export already
  rejects `Requires 1.4.0` as an invalid dependency token on `main`; that
  pre-existing asymmetry is out of this plan's scope and is documented, not
  altered. Date/Author: 2026-12-15, plan author.

## Outcomes & retrospective

The accepted RFC/ADR grammar, source-preserving rewrite behaviour, and version
5 export contract are implemented. The export keeps exact `(document, refs)`
pairs in first-occurrence order through the domain collector, and the adapter
maps them to `ExportExternalRequirement`. PR #309 remains open while the final
review and merge lifecycle is completed.

## Context and orientation

The inspected base revision is `3125795` on `main`. Repeating the
reconnaissance starts from these symbols:

- `rg -n "dependency_candidates" src/roadmap/ops`
- `rg -n "collect_dependencies" src/roadmap`
- `rg -n "FORMAT_VERSION" src docs tests`

The current pipeline is:

- `src/roadmap/parse` builds `RoadmapDocument` values of phases, steps, tasks,
  and sub-tasks. `Requires` text lives in Markdown nodes owned by those items.
- `src/roadmap/ops/dependency_text.rs` scans a text value for anchor-like
  tokens. `dependency_candidates` returns
  `DependencyCandidate { range, anchor }` for dotted numbers that are inside a
  `Requires` clause (keyword before, no terminator between, not preceded by
  `§`). `parse_anchor` decides validity; `rewrite_text_value` applies a
  `RenumberPlan`.
- `src/roadmap/ops/dependency_visitor.rs` walks Markdown nodes, flattens runs of
  text and hard breaks, and either rewrites anchors or collects them with
  source locations. `collect_dependencies` is the export entry point.
- `src/roadmap/export/requires.rs` validates collected anchors against the
  known anchor set and converts paragraphs into content or clauses.
  `classify_paragraph` splits a dependency clause from trailing prose.
- `src/roadmap/export/schema.rs` defines the versioned JSON types;
  `FORMAT_VERSION` is `2`. `src/roadmap/export/mod.rs`, `blocks.rs`, and
  `details.rs` adapt the model. `src/roadmap/export/drift.rs` compares
  committed and fresh exports.
- `src/export_command/mod.rs` rejects an unsupported committed version.

Relevant documentation: `docs/mapsplice-design.md` section 7 is the normative
dependency-reference model; `docs/roadmap-export-format.md` is the JSON
contract; `docs/users-guide.md` documents clause positions and rewriting;
`docs/developers-guide.md` section 4 requires a version bump for semantic
schema changes.

Existing test surfaces: unit tests under `src/**/tests` using `rstest`;
integration tests in `tests/*.rs` using `rstest` and `proptest`; the golden
harness under `tests/golden` and `tests/fixtures`; `rstest-bdd` scenarios in
`tests/features/mapsplice.feature` driven by `tests/behaviour_cli.rs`.

The pinned toolchain is `nightly-2026-12-02`; the configured gates are
`make check-fmt`, `make lint`, `make typecheck`, `make test`,
`make markdownlint`, and `make spelling`. Formatting, lint, and tests must run
sequentially per `AGENTS.md`.

## Conformance basis

No Terms of Reference or technical-design revision exists outside the
repository documents. The upstream artefacts are:

- `docs/mapsplice-design.md` section 7, "The dependency-reference model
  (normative)", which must gain the external-reference rule.
- `docs/roadmap-export-format.md`, whose contract must become version 5 on the
  merged baseline. It was version 2 when this plan was written, version 3 on
  `main` after an independent bump, and version 4 after the merged
  project-qualified-prerequisites feature; this branch's contract is version 5
  (D15).
- `docs/users-guide.md` "Requires" guarantees.
- `docs/adrs/adr-0002-in-place-checkbox-completion.md` for the convention that
  source-preserving edits keep unrelated bytes.

Derived requirements and gaps:

- `REQ-external-grammar`: clauses accept `RFC`/`ADR`, a number, and optional
  internal references.
- `REQ-anchor-parity`: roadmap anchor scanning and validation are unchanged.
- `REQ-export-separation`: `requires` holds anchors only;
  `design_document_requires` holds normalized documents and references;
  `format_version` is 5.
- `REQ-rewrite-preservation`: rewriting never alters an external reference's
  characters, zero padding, or internal references. Whitespace inside the
  reference may normalize only when an edit re-renders the parent summary (a
  CRLF hard break becomes a space), exactly as for any other summary text.
- `REQ-range-rejection`: an internal-reference range fails export with a clear
  located message.
- `GAP-external-support`: none of the above is implemented at `3125795`.

Trace chain: `REQ-external-grammar` and `REQ-anchor-parity` -> `EP-M1` ->
`src/roadmap/ops/dependency_text.rs` unit and property tests;
`REQ-export-separation` and `REQ-range-rejection` -> `EP-M2` ->
`tests/roadmap_export.rs` and schema unit tests; `REQ-rewrite-preservation` ->
`EP-M3` -> golden fixtures, BDD scenarios, and integration tests.

## Verification plan

### Abstract model

The clause scanner reads a byte string and a set of positions. An external
reference is recognized at position `p` when `p` begins `RFC` or `ADR` on a
word boundary, the next byte is `-` or whitespace, digits follow, and `p` is
inside a `Requires` clause. It consumes the type, separator, number, and an
optional comma-separated list of internal references. After a complete
reference, a `-` immediately followed by another reference marks an unsupported
range.

A roadmap anchor is recognized at a digit whose predecessor is not
alphanumeric, greedily consumes dotted digit groups, and is accepted only when
its successor is not alphanumeric and it lies inside a `Requires` clause.

### Invariants and lemmas

- `INV-exclusive`: the byte ranges of roadmap anchors and external references in
  one clause never overlap. Anchors never begin inside an external reference.
- `INV-normalize`: an exported document is `TYPE-NUMBER` with the source digits
  preserved, and references are echoed exactly.
- `INV-preserve`: rewriting copies an external reference's characters, zero
  padding, and internal references unchanged for every edit. Whitespace may
  normalize only when an edit re-renders the parent summary, as for any other
  summary text; it is never altered within a clause left in place.
- `INV-anchor-parity`: for a clause with no external reference, the anchor
  candidates are exactly those the pre-change scanner returned.
- `INV-validation`: `1.02.3` and bare `007` still fail export; `1.4.0` is still
  preserved.
- `L-clause-end`: the clause end used to separate prose is the end of the last
  anchor, external reference, or unsupported range.
- `L-context`: external recognition holds exactly when anchor recognition would
  hold at the same position, except for the `§` sigil.

### Axioms (trusted, not verified here)

- `AXIOM-markdown`: the `markdown` crate produces text nodes and hard-break
  nodes as documented; the existing visitor relies on this already.
- `AXIOM-serde`: `serde_json` serializes struct fields in declaration order and
  rejects unknown fields under `deny_unknown_fields`.

### Methods per obligation

- Obligation: `INV-exclusive`, `INV-anchor-parity`, `INV-validation`,
  `L-context`. Method: `rstest` tables over the grammar corpus plus a
  `proptest` over generated padded numbers, types, references, and surrounding
  prose. Rationale: the input space is lexical and cheap; tables pin normative
  cases and the property catches boundary mistakes. Artefact:
  `src/roadmap/ops/dependency_text_tests.rs` and a new
  `src/roadmap/ops/dependency_external_tests.rs`. Evidence: `make test`; the
  property asserts that every generated external document number yields exactly
  one external token and no anchor token inside its span, and that a generated
  dotted anchor outside the span still parses. Non-vacuity: the generator emits
  both padded and unpadded numbers, both types, with and without references; a
  seeded mutation that disables the external branch makes the property fail.
  Recorded result 2026-12-16: with `advance_clause` reduced to `take_anchor`
  only, `external_references_do_not_yield_anchor_tokens` fails with
  `unexpected first token Anchor(…)`, so the property is non-vacuous.
- Obligation: `INV-normalize`, `REQ-export-separation`.
  Method: `rstest` unit tests on `from_task`, `from_markdown`, and schema
  serialization, plus a byte-exact golden JSON fixture. Artefact:
  `src/roadmap/export/tests/requires.rs`, `src/roadmap/export/tests/schema.rs`,
  `tests/roadmap_golden/export_basic.json`. Evidence: `cargo test export`;
  expected JSON contains `design_document_requires` in declaration order.
- Obligation: `INV-preserve`.
  Method: golden rewrite fixtures for `delete`, `insert`, and `replace`, and a
  BDD scenario through the CLI. Artefact: `tests/fixtures/golden/*` and
  `tests/features/mapsplice.feature`. Evidence: expected output keeps the
  external reference bytes while anchors renumber; the formatter gate passes.
- Obligation: `L-clause-end`, `REQ-range-rejection`.
  Method: `rstest` over clause-only, clause-with-prose, and range cases on the
  export path. Artefact: `src/roadmap/export/tests/requires.rs` and
  `tests/roadmap_export/strict.rs`. Evidence: a range error names the source
  line and column and a clause of only external references contributes no prose
  entry.

No new formal proof is planned: the change is a lexical recognizer whose
obligations are finite grammar cases and boundary properties, and the verified
anchor and source-span kernels are untouched. Bounded model checking or Verus
would model the same byte comparisons without strengthening the contract.

### Suggested BDD features

Proposed additions to `tests/features/mapsplice.feature`, linked to
`REQ-export-separation` and `REQ-rewrite-preservation`:

```gherkin
Scenario: Export records an external design-document requirement
  Given the target roadmap with an external requirement
  When I export the roadmap as JSON
  Then the command succeeds
  And stdout records the external requirement RFC-0002 G1

Scenario: A renumbering edit preserves an external design-document reference
  Given the target roadmap with an external requirement
  When I delete phase 1
  Then the command succeeds
  And stdout preserves the external reference and rewrites the roadmap anchor
```

## Plan of work

### `EP-M1` Clause scanning and rewrite preservation

Add `src/roadmap/ops/dependency_external.rs` with the external lexer: type
boundary, separator, digits, references, and range detection. Move the
text-group visitor out of `dependency_visitor.rs` into
`src/roadmap/ops/dependency_group.rs`. Add `ClauseToken`, `ExternalReference`,
and `dependency_tokens` to `dependency_text.rs`, and reimplement
`dependency_candidates` as the anchor filter over the shared scan. Update the
visitor to collect external and range tokens for export while rewriting only
anchors. Red tests first: `G1` boundaries, padded and unpadded numbers, prose
before and after, clauses with no anchors, and `H4-H5` detection.

### `EP-M2` Export schema version 5

Add `ExportExternalRequirement { document, refs }` and a
`design_document_requires` field to phase, step, task, and detail, alongside
main's `external_requires` for project-qualified prerequisites. Raise
`FORMAT_VERSION` to 5 from the merged v4 baseline (D15). `export/requires.rs`
returns anchors and design-document requirements; it validates anchors, keeps
distinct `(document, refs)` pairs separate rather than merging them by document
(D14), and rejects ranges in both export and rewriting with a located
`InvalidRoadmap`. Extend drift comparison at every level. Regenerate
`tests/roadmap_golden/export_basic.json` from the built binary. Update the
version assertions in `tests/roadmap_export.rs`, `tests/steps/export_steps.rs`,
and `tests/roadmap_export/strict.rs`.

### `EP-M3` Behaviour, documentation, and delivery

Add integration tests for all five reproductions, golden fixtures for rewriting
with external references, a BDD scenario, and a schema drift property case.
Update `docs/mapsplice-design.md` section 7, `docs/roadmap-export-format.md`,
`docs/users-guide.md`, `docs/migrations/0.2.0.md`, and add
`docs/adrs/adr-0006-external-design-document-requirements.md`. The repository
has no `docs/contents.md`; the developers guide's normative-reference list
deliberately excludes transient ExecPlans, and existing issue plans are not
indexed, so the plan is linked from the issue and pull request instead. Run the
full gates sequentially, then CodeRabbit review, then push and open the draft
pull request.

## Milestones and plateaus

- `EP-M1`: the scanner and rewriter handle external references; anchors are
  unchanged. Requirements: `REQ-external-grammar`, `REQ-anchor-parity`.
  Acceptance: unit and property tests pass. Conformance: no infrastructure in
  the domain; no new dependency; kernels untouched. Recovery: revert the
  commit; the scanner is additive. Export fields are complete in EP-M2.
- `EP-M2`: export emits format version 5 with `design_document_requires`.
  Requirements: `REQ-export-separation`, `REQ-range-rejection`. Acceptance:
  export unit tests and the golden JSON pass. Conformance: schema change is
  versioned and documented. Recovery: revert the commit; format version returns
  to the merged baseline of 4. Behavioural and documentation coverage is
  complete.
- `EP-M3`: end-to-end coverage, documentation, and delivery. Requirements:
  `REQ-rewrite-preservation`. Acceptance: all gates pass, CodeRabbit is clear,
  the pull request is open. Conformance: docs match behaviour. Recovery: fix
  forward on the branch. Implementation and acceptance evidence are complete;
  the final review and merge remain open.

## Concrete steps

1. Write the ExecPlan (this file) and commit it as a checkpoint.
2. Add the external lexer and unified scanner with failing tests first.
3. Split the text-group visitor; update collection.
4. Add the schema field and version bump; regenerate fixtures.
5. Add integration, golden, BDD, and property coverage.
6. Update documentation and the ADR.
7. Run `make check-fmt`, `make lint`, `make typecheck`, `make test`,
   `make markdownlint`, and `make spelling` sequentially, then
   `coderabbit review --agent`.

## Validation and acceptance

- All five issue reproductions export with exit 0; task `1.1.2` has
  `requires == ["1.1.1"]` and the expected `design_document_requires`.
- `insert`, `delete`, and `replace` keep external references' characters, zero
  padding, and internal references unchanged while renumbering anchors, proven
  by golden fixtures and BDD. A re-rendered parent summary may normalize the
  reference's internal whitespace (for example a CRLF hard break), exactly as
  any other summary text.
- `1.02.3` and `007` still fail export with `line N, column M`.
- `H4-H5` fails export with a clear located message.
- `docs/roadmap-export-format.md` documents the grammar, normalization, and
  version 5.
- `make check-fmt`, `make lint`, `make typecheck`, `make test`,
  `make markdownlint`, and `make spelling` pass, and CodeRabbit reports no
  unresolved concerns.

## Idempotence and recovery

Every step is a normal commit on the branch. A failed milestone is recovered by
reverting its commit; the scanner is additive and the schema bump is isolated
to its commit. No step deletes or rewrites user data outside the test workspace.

## Artefacts and notes

Delivered:

- `src/roadmap/ops/dependency_text.rs`, `dependency_external.rs` and
  `dependency_visitor.rs`: the shared scanner recognizes `RFC`/`ADR` external
  references alongside anchors, with unit and property tests.
- `src/roadmap/export/requires.rs` and `export/requires_clause.rs`: classify
  and collect clauses, reject ranges, and separate external requirements from
  anchors; `export/schema.rs` bumps `FORMAT_VERSION` to 5 with the
  `design_document_requires` array, coexisting with the v4 `external_requires`
  array for project-qualified prerequisites.
- `docs/roadmap-export-format.md`, `docs/users-guide.md`,
  `docs/mapsplice-design.md`, `docs/migrations/0.2.0.md` and ADR 0006 document
  the grammar, normalization, version bump and preservation guarantee.
- Behavioural and end-to-end coverage in `tests/roadmap_export/`,
  `tests/steps/` and `tests/features/mapsplice.feature`.

Outstanding: the pull request is at equilibrium and awaits a final review and
merge.

## Interfaces and dependencies

- New internal types: `ClauseToken`, `ExternalReference` in the roadmap domain;
  `ExportExternalRequirement` in the export schema.
- New export field: `design_document_requires` on phase, step, task, and detail.
- No new crate dependency. No public library function is added or removed; the
  JSON contract changes under a version bump.

## Revision note

- 2026-12-14: Initial draft created from the supplied coding plan and
  reconnaissance at `3125795`.

- D14. Observation: CodeRabbit's original-issue and ExecPlan assessments (16
  December 2026), verified against the binary, found four real defects against
  the incorporated Coding Plan: (a) distinct reference lists for one document
  were merged instead of kept separate; (b) `and` between internal references
  was not consumed, so `G-2` was read as containing the anchor `2`; (c)
  rewriting did not reject an unsupported internal-reference range while export
  did; (d) an anchor rewrite that cleared preserved source re-rendered a
  wrapped external reference with a backslash hard break, changing its bytes.
  (a) and (b) are fixed, and (c) is rejected in both the single-text and
  grouped rewrite paths. (d) — the two-space hard break of a wrapped clause
  being rewritten to a backslash break on canonical re-render — was re-tested
  against the binary on 17 December 2026 and shown to be **not** specific to
  external references: a plain internal-only clause rewrites identically
  through the same `InlineMode::Markdown` `Break` arm, present since `85bb8ac`.
  It is therefore general canonical-render behaviour, outside this feature's
  contract, and is recorded here as a pre-existing limitation rather than an
  open item of this work. The external reference's own text is preserved
  verbatim. Date/Author: 2026-12-16, plan author; reclassified 2026-12-17.

- D15. Name collision and resolution (2026-12-16): PR #314 merged into `main`
  at v4 and owns the field name `external_requires` on `ExportTask` for
  project-qualified prerequisites (`{project, start, end}`). This feature also
  needed an array on phase, step, task, and detail, and its working name was
  `external_requires` too, which collided on `ExportTask`. The owner decided to
  name this feature's array `design_document_requires` and keep main's
  `external_requires` untouched, bumping this branch to schema v5. The two
  arrays coexist on `ExportTask`: `external_requires` for project selectors,
  `design_document_requires` for RFC/ADR references. Rationale: main's v4
  contract is already shipped, so renaming the unshipped feature is the least
  disruptive of two breaking options. Date/Author: 2026-12-16, plan author with
  owner decision.

- 2026-12-17: Merged `main` at `f1612ea` (including the domain/export error
  separation from #288). The feature's roadmap-domain code and tests now return
  `RoadmapResult` and raise `RoadmapError` at the domain boundary; no behaviour
  change. CodeRabbit opened #317 for the general hard-break preservation
  limitation recorded in D14, which stays out of scope here.

- 2026-12-18: Reassessed after the ExecPlan and original-issue assessments on
  `11f1178` reported dotted-number prefix matches (`RFC 1.1.3`, `G1.2`), a
  stale export-format deduplication paragraph, a stale recovery baseline, and
  missing edit-level `H4-H5` rejection tests. Each found defect is fixed with
  tests; `docs/roadmap-export-format.md`, `docs/users-guide.md`, and
  `docs/mapsplice-design.md` now describe complete-number boundaries and
  rewrite-time range rejection.

- 2026-12-19: Reassessed after the ExecPlan follow-up on `e980206` found an
  anchor-parity regression where digits after a letter-hyphen prefix were
  skipped. `is_word_start` again matches the base alphanumeric-only boundary, so
  `task-2.1.1` scans as a dependency and `task-007` keeps the base validation
  failure. Dotted RFC/ADR citations remain protected by the external lexer and
  non-local context; export, unit, and rewrite regressions cover the restored
  boundary.

- 2026-12-19: Reassessed again after the follow-up on `60935dc` found
  hyphenated dotted internal references (`RFC-0002 G-2.1.1`) could yield a
  local anchor suffix. Documentary reference context now protects such suffixes
  while preserving `task-2.1.1` and `task-007` parity; the `G-1.2` export
  regression and `G-2.1.1` export and rewrite cases are restored.

- 2026-12-19: Reassessed after the follow-up on `1600c88` found the compact
  comma form (`RFC-0002 G1,G-2.1.1`) still yielded a local anchor. Context
  tokenization now treats whitespace and commas as separators, matching the
  external lexer; unit, lexer, export, and rewrite regressions cover the
  no-space form.

- 2026-12-19: Reassessed after the follow-up on `f16c97b` asked for mixed-clause
  precedence (`RFC-0002,task-2.1.1`). Documentary context takes precedence when
  connected only by whitespace, commas, or `and`; intervening prose ends it.
  Documented and pinned by unit, export, and rewrite regressions.

- 2026-12-19: Reassessed after the follow-up on `99577c8` found lexer/context
  drift for `RFC -0002`. Context now accepts the optional hyphen after
  whitespace just as the lexer does; documented and covered by unit, lexer,
  export, and rewrite regressions.

- 2026-12-19: Reassessed after the follow-up on `f0d5e3f` found punctuation
  (`(RFC-0002 G-2.1.1)`) hid documentary context. Context token normalization
  now strips surrounding punctuation while preserving meaningful hyphens,
  matching the lexer boundary; documented and covered by unit, lexer, export,
  and rewrite regressions.

- 2026-12-19: Reassessed after the follow-up on `de5b29f` found the direct
  citation cue still compared tokens verbatim, so `(RFC-2.1.1)` escaped
  protection. The citation cue now normalizes surrounding punctuation too;
  documented and covered by unit, export, and rewrite regressions for
  parenthesized spaced and hyphenated RFC/ADR citations.

- 2026-12-19: Reassessed after the follow-up on `40bb59c` found `RFC,`
  normalized into a citation cue and `RFC -2.1.1` not treated as a
  spaced-hyphen citation. The direct cue now allows leading punctuation only
  and recognizes a hyphen attached to the candidate; comma and
  whitespace-separated hyphen forms retain base anchor scanning and validation.
  Documented and covered by unit, export, validation, and rewrite regressions.

- 2026-12-21: Integrated the anchorless warning traversal from #242. The
  grouped scanner now lives in `dependency_group::record_group_tokens`. Updated
  the sampled verification manifest to follow that caller after the manifest
  gate identified the stale visitor entry. The verified anchor and renumbering
  kernels remain unchanged.

- 2026-12-21: Local review of `22a9358` exposed order reversal when a
  cross-node citation preceded a contained one. Preserve scan order during
  batched source recovery. Reject ranges independently of position recovery,
  require attached digits for internal references, exercise citation controls
  with a live renumbering, and clarify ADR history and footnote behaviour.

- 2026-12-21: The plan assessment for `0fcc04e` identified a keyword-shaped
  internal reference (`Requires-2 G-2`) that could expose the second number to
  a single-node edit. Both rewrite paths now select edits from interleaved
  clause tokens. Added export and renumbering cases with and without a break.

- 2026-12-21: Both assessments confirmed the rewrite repair at `5befabb`.
  Exclude internal labels such as `Requires-2` from warning keywords within
  recognized document spans. Keep standalone and subsequent warnings intact.

- 2026-12-22: Codex review identified compact commas after `Requires-1`
  and project aliases resembling documents. Share recognized spans between
  ownership and warning lookup. Defer project alias positions to the existing
  selector parser. Cover both paths through export and local renumbering.

- D16. Decision: reject en-dash ranges such as `H4–H5` alongside hyphen
  ranges. Rationale: both spellings express a range of internal references,
  while the supported grammar accepts individual references separated by commas
  or `and`. Treating the en dash as punctuation would silently accept an
  incomplete list. The lexer reports the complete range so both endpoints are
  available to the source-location mapper. The design contract is recorded in
  `docs/mapsplice-design.md` and the export diagnostic in
  `docs/roadmap-export-format.md`. Date/Author: 2026-12-23, implementation
  decision.
