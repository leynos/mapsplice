# Architectural decision record (ADR) 0033: Phase zero as a numbering origin

## Status

Accepted on 2026-12-21. A single phase numbered zero is accepted only as the
unique first phase, and structural edits preserve its explicit numbering origin.

## Date

2026-12-21.

## Context and problem statement

Roadmaps that use a phase `0` for scaffolding or foundation work are rejected by
`mapsplice`. The shared anchor grammar permits only positive components, so
the parser reports the first zero-prefixed task as having a malformed anchor
prefix without explaining that the phase number is the cause. The C2 renumber
contract and the canonical numbering check also assume every level starts at
one, which leaves two questions unanswered: what origin a document uses after
an edit, and how an edit may create, replace, or remove phase zero.

Steps, tasks, and addendum sub-tasks remain one-based. Allowing zero below the
phase would make ordinals ambiguous and would weaken the existing descendant
contract for no user-facing benefit.

## Decision drivers

- A phase `0` must survive export, dependency resolution, and every structural
  edit with references intact.
- Phase `0` is an explicit origin, not an ordinary slot that renumbering can
  silently move or normalize.
- Structural edits must remain fail-closed: an ambiguous splice fails without
  writing rather than guessing the author's intent.
- Diagnostics for zero step, task, or sub-task components must name the
  offending component instead of reporting a generic malformed prefix.
- The shared anchor kernel remains the single grammar for production and Verus
  proofs, with no second parser.

## Options considered

### Option A: allow zero at every structural level

Accept `0` in phase, step, task, and sub-task positions. This broadens the
change beyond the requested exception and conflicts with the established
one-based descendant model, including renumbering and dependency references.

### Option B: accept phase zero anywhere

Treat phase zero as an ordinary phase number that can appear in any position.
Renumbering in document order would then decide whether a document starts at
zero or one, so an edit could silently change the origin and rewrite references
in ways the author did not request.

### Option C: accept a unique first phase zero with explicit edit rules (chosen)

Accept zero only as the phase component, require phase zero to be unique and
first, and make structural edits validate placement before renumbering. This
keeps the exception narrow while preserving deterministic numbering and
fail-closed behaviour.

## Decision outcome / proposed direction

Adopt Option C.

- The shared anchor grammar accepts a single canonical `0` in the phase
  component only. Leading zeroes, empty components, overflow, and more than
  four components remain invalid. A zero component below the phase is rejected
  with a diagnostic naming the step, task, or sub-task.
- `PhaseNumber::new(0)` is accepted and renders as `0`. Descendant
  constructors remain positive.
- Accepted documents and phase fragments require phase zero, when present, to
  be unique and the first phase.
- Structural edits validate placement on the staged phase sequence before
  renumbering. Phases are numbered from zero when the resulting first phase is
  zero and from one otherwise; descendants always start at one.
- Inserting before phase zero is rejected with a message suggesting insertion
  after it. Inserting a phase-zero fragment before the first positive phase
  establishes the origin. Appending or inserting a zero phase later, or
  duplicating zero, is rejected.
- Replacing phase zero requires a fragment beginning with phase zero; replacing
  another phase cannot introduce phase zero. Deleting phase zero removes the
  origin and compacts the remaining phases from one.
- Strict export reports a malformed dependency anchor token naming the zero
  descendant when one is present.

The placement and ordinal policy live in the roadmap domain, shared by document
validation, fragment validation, and the edit commit boundary. The design
document's C2 contract records the same rules.

## Known risks and limitations

- An existing roadmap that starts at a positive number other than one still
  canonicalizes to one after an edit; phase zero is the only origin exception.
- Documents that place phase zero later in the file are rejected rather than
  reordered. Authors must move the phase manually before editing.
- The renderer's decimal-value relation is sampled rather than proved, as
  recorded in the verification manifest; phase-zero rendering is covered by
  boundary and property tests.

## Consequences

- Roadmaps using phase zero export with dotted phase numbers such as `"0"`,
  `"0.1"`, and `"0.1.2"`, and dependency references resolve in both directions.
- Editors and reviewers can rely on a single origin rule: explicit phase zero
  when present, otherwise one.
- Diagnostics for invalid zero descendants are component-specific across CLI
  anchors, Markdown headings and checklists, and strict export. Edit-time
  dependency rewriting keeps malformed dependency tokens silent until roadmap
  item 6.1.2.
- The Verus grammar specification and its mutation control accept the
  phase-zero exception and continue to reject zero descendants.

## Architectural rationale

The anchor grammar is already a shared pure kernel expanded into both the
production parser and the Verus proof. Extending that kernel keeps parsing and
verification aligned, while placement validation belongs in the pure roadmap
domain so adapters cannot normalize an invalid splice into a valid document.
Making the origin explicit at the edit boundary preserves the existing
fail-closed, identity-preserving renumbering design described in C2 and
[ADR 0031](adr-0031-own-roadmap-domain-errors-in-the-domain.md).
