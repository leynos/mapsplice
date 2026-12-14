# Architectural decision record (ADR) 0005: Export tables outside tasks

## Status

Accepted on 14 December 2026. GFM tables in phase and step content export as
structured entries; tables inside task bodies remain unsupported and fail with
a suggestion to use a list.

## Date

2026-12-14.

## Context and problem statement

`mapsplice export` rejected every GFM table outside the document preamble with
`unsupported block in phase or step content`. Real roadmaps use tables to
summarize structured decisions: the goals of each step in a phase, or deferred
scope with the evidence that would reopen it. `leynos/corbusier` keeps a table
of subphases and goals in phase 1's preamble, and `leynos/gallus` keeps a
deferred-scope table after the last task of the final phase. Both failed to
export even though the Markdown is valid and the tables carry information a
downstream design-contract checker needs.

The export contract also had no representation for a table. Adding one changes
the JSON shape, which the format document treats as versioned API.

## Decision drivers

- A valid roadmap containing a table must export instead of stopping at a
  diagnostic.
- The exported JSON must expose the table's structure, not a flattened string,
  so consumers can reason about rows and columns.
- The rewriter already preserves table source byte for byte, so rewriting
  commands must keep doing so; a no-op edit must not reformat a table.
- Tables inside a task body have no obvious place in the per-task entry list,
  and guessing a representation risks silently losing structure.
- Any JSON shape change needs a `format_version` increment and a matching
  format document.

## Requirements

### Functional requirements

- Accept tables in the document preamble, the phase preamble, step content
  before the task list, and trailing phase and step content after the last task.
- Export a table as an entry carrying `header` and `rows`, with each cell
  rendered by the existing inline rules.
- Reject a table inside a task body with a diagnostic that names the block and
  suggests expressing the rows as a list.
- Preserve table source byte for byte when a rewriting command leaves it
  untouched.

### Technical requirements

- Bump `FORMAT_VERSION` from 2 to 3 for the added entry field.
- Keep the export adapter pure: map the existing mdast nodes, add no parser
  grammar change and no new dependency.
- Document the field shape in `docs/roadmap-export-format.md`.

## Options considered

### Option A: Export a table as a rendered string

Render the table back to Markdown and store it in an entry's `value`. This
reuses the existing entry shape with no schema change, but the reader would
have to parse the string to recover rows, and the export would no longer be a
view of the parsed roadmap.

### Option B: Export a table as a structured entry (chosen)

Add a `table` object to every entry, carrying `header` and `rows`. Each cell
uses the same inline renderer as paragraph text, so code spans and emphasis
keep their delimiters. Tables become first-class entries; every other entry
declares `table: null`.

### Option C: Reject tables outside the preamble with a clearer message

Keep the export failure but improve the diagnostic. This asks roadmap authors
to avoid a valid Markdown construct, which the failing repositories already use
for legitimate reasons.

| Topic                 | Option A | Option B | Option C |
| --------------------- | -------- | -------- | -------- |
| Structure recoverable | No       | Yes      | N/A      |
| Schema change         | None     | `table`  | None     |
| Handles real roadmaps | Yes      | Yes      | No       |
| Keeps export a view   | No       | Yes      | Yes      |

_Table 1: Comparison of table export strategies._

## Decision outcome / proposed direction

Option B. `src/roadmap/export/schema.rs` gains `ExportTable { header, rows }`
and every `ExportEntry` carries `table: Option<ExportTable>`.
`src/roadmap/export/tables.rs` maps one mdast table to that payload, reusing
`render_text` so cells follow the paragraph inline and whitespace rules.
`src/roadmap/export/blocks.rs` routes phase and step tables to the mapper and
rejects a task-body or checkbox-detail table with a located diagnostic that
suggests a list. `src/roadmap/export/drift.rs` compares table presence, header
and rows, so a changed table cell is reported as semantic drift.

The rewriter needs no change: phase and step tables are already preserved via
their source spans, and the regression tests pin that a no-op rewrite keeps the
table source byte for byte.

## Goals and non-goals

- Goals:
  - Export phase and step tables as structured cells.
  - Keep task-body tables failing with a clear, actionable message.
  - Preserve untouched table source under rewriting commands.
  - Report table drift against a committed export.
- Non-goals:
  - A decision for a non-roadmap heading after the last phase, such as
    `## Appendix`; that remains a separate question.
  - A table representation inside task bodies.

## Known risks and limitations

- Every entry gains a `table` field, so a version 2 consumer that rejects
  unknown fields must be updated. The version increment makes this explicit.
- A table's cells are rendered as text, not as nested entries, so a cell that
  contains a block construct the inline renderer rejects still fails closed.
- Table alignment markers are not exported; only header and body cell values
  are. This matches the export's data-oriented contract rather than its
  presentation.

## Architectural rationale

The export adapter stays a pure mapping from the roadmap model to the versioned
schema. The table mapper is colocated with the other block mappers, so the
domain policy for what counts as roadmap content lives in one place. The
rewriter and renderer own source preservation, and this decision leaves that
boundary untouched, which keeps the hexagon's adapter edge thin.
