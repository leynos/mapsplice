# Architectural decision record (ADR) 0030: Address unnumbered checkbox details by ordinal

## Status

Accepted on 8 December 2026. `mapsplice complete --detail N` checks off the Nth
unnumbered checkbox detail directly owned by an anchored task or addendum
sub-task, using the same source patch as ordinary completion.

Amended by [ADR 0031](adr-0031-own-roadmap-domain-errors-in-the-domain.md) on
16 December 2026: the failure types this decision names moved to `RoadmapError`.

## Date

2026-12-08.

## Context and problem statement

Roadmap tasks commonly carry unnumbered checkbox details: follow-on obligations
nested beneath a task and exported with `number: null` and an `open` or `done`
state. Issue #268 records that completion could address only a task (`8.2.3`)
or a numbered addendum sub-task (`8.2.3.1`). An unnumbered detail has no
anchor, so the only ways to tick it were hand-editing the marker or using
`replace` to retype the whole task. In practice the detail stayed `[ ]`, and a
reader could not distinguish a delivered obligation from an outstanding one.

[ADR 0002](adr-0002-in-place-checkbox-completion.md) established completion as
a fail-closed source patch with byte preservation, an optional done marker, and
idempotent no-op behaviour. This decision extends that addressing surface; it
does not revisit the patch strategy.

## Decision drivers

- The selector must be deterministic and require no retyping of the detail.
- The ordinal must match the order the JSON export uses for unnumbered
  `details`, so a caller can correlate the export with the command.
- The edit must keep every byte outside the selected detail's marker and
  optional suffix, including the parent's checkbox, numbering, wrapping,
  `Requires` references, and nested bullets or paragraphs.
- Re-running the command, with or without a configured marker, must remain a
  successful no-op.
- Invalid selectors need a typed, inspectable error that states how many
  unnumbered details the item actually owns.
- Phase and step anchors must stay rejected, because they have no checkbox.
- The library request type must express the selector without a parallel
  command.

## Options considered

### Option A: Text-prefix selector

Match a detail by a prefix of its rendered title. This survives reordering but
introduces prefix-matching rules, ambiguity between similar details, and a
second text-comparison path beyond suffix detection. It can be added later if
ordinals prove brittle.

### Option B: Source-order ordinal (chosen)

`--detail N` selects the Nth unnumbered checkbox detail directly owned by the
anchored item, counting from 1 in Markdown source order. The export already
reports details in that order, so the ordinal is observable without retyping
anything, and selection needs no new matching grammar.

### Option C: Require a fragment and use `replace`

Extract the task, tick the detail, and replace the whole item. This rewrites
the item canonically and can produce unrelated diff noise, defeating the
byte-preservation guarantee ADR 0002 established.

| Topic                      | Option A     | Option B | Option C |
| -------------------------- | ------------ | -------- | -------- |
| Deterministic addressing   | Prefix rules | Yes      | Yes      |
| Survives detail reordering | Yes          | No       | Yes      |
| Byte preservation          | Yes          | Yes      | No       |
| New matching grammar       | Yes          | No       | No       |
| Matches exported order     | Indirect     | Yes      | Yes      |

_Table 1: Comparison of unnumbered-detail addressing strategies._

## Decision outcome / proposed direction

Option B. `CommandKind::Complete` gains `detail: Option<usize>`, parsed from
`--detail`, `MAPSPLICE_CMDS_COMPLETE_DETAIL`, or a `[cmds.complete]` table.
Selection lives in the roadmap domain and walks the same body blocks and
unordered lists that the export adapter maps, counting only unnumbered checkbox
items. Numbered addendum sub-tasks keep their anchor selector, ordered lists
are skipped because the export rejects them, and a checkbox nested beneath a
detail belongs to that detail's own `details` array rather than the anchored
item.

The selected detail's mdast span supplies the checkbox marker and opening
paragraph, and its parsed inline nodes drive suffix detection. The
`ItemSourceSpan` records whether the paragraph begins with a numbered prefix,
so an unnumbered detail's first word separator is not mistaken for a number
boundary. The patch changes only the detail's marker and, when configured, the
suffix at the end of its paragraph. The patched text is re-parsed, and the same
ordinal is re-selected beneath the anchor; the edit fails closed unless that
detail parses as checked and carries the configured suffix.

A zero or out-of-range ordinal fails with `RoadmapError::DetailOutOfRange`,
reporting the requested ordinal, the number of unnumbered details directly
owned by the anchored item, and the item's source location. Phase and step
anchors fail with a located `RoadmapError::UnsupportedAnchorLevel`.

## Goals and non-goals

- Goals:
  - Address an unnumbered checkbox detail of a task or addendum sub-task
    without retyping the item.
  - Preserve every byte outside the selected detail's marker and optional
    suffix.
  - Make a second run, and a run on an already-ticked detail, a successful
    no-op.
  - Report invalid ordinals and unsupported anchor levels with typed errors
    that include a source location where the item exists.
- Non-goals:
  - Refusing to complete a parent while open details or sub-tasks remain; issue
    #229 records that guard as separate work.
  - A text-prefix detail selector.
  - Reopening a detail, or addressing a checkbox nested beneath another detail
    from the owner's anchor.
  - Rewriting, renumbering, or validating dependencies during completion.

## Known risks and limitations

- An ordinal is positional. Inserting or reordering details between two runs
  changes which detail a stored ordinal addresses; the caller must re-read the
  export. A prefix selector can be added later without changing this command's
  marker and suffix guarantees.
- Counts and selection intentionally exclude numbered addendum sub-tasks and
  nested checkboxes. An item whose details are all numbered reports a count of
  zero rather than treating the addenda as unnumbered.
- Completion still does not validate dependencies or guard a parent's open
  obligations; those remain separate concerns.

## Architectural rationale

The selector is domain policy and stays in the pure roadmap layer, using the
mdast positions already retained for completion. The CLI adapter only merges
configuration, and the composition root chooses preview versus in-place output.
The export adapter and completion therefore share one source-order definition
of a direct unnumbered detail without calling the renderer or the exporter
during an edit.

## Amendments

### 16 December 2026: error types moved to the roadmap domain

The accepted text named the completion failures as `MapspliceError` variants
(`MapspliceError::DetailOutOfRange`, `MapspliceError::UnsupportedAnchorLevel`,
and `MapspliceError::UnsafeCompletionEdit`).
[ADR 0031](adr-0031-own-roadmap-domain-errors-in-the-domain.md) moved these to
`RoadmapError`, so the body now reads `RoadmapError::…`. The decision itself is
unchanged: the same conditions fail with the same messages and classes, and
command-level callers see the same failure wrapped as
`MapspliceError::Roadmap(RoadmapError::…)`.
