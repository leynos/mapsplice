# Architectural decision record (ADR) 0006: External design-document requirements

Renumbered from 0005 on 2026-12-14 (duplicate number).

## Status

Accepted on 14 December 2026. A `Requires` clause may name an external design
document such as an RFC or an ADR, and the JSON export records those documents
in a separate `design_document_requires` array rather than in `requires`.

## Date

2026-12-14.

## Context and problem statement

Roadmaps legitimately make a task depend on a design document that is not a
roadmap item, for example "Requires an explicit RFC 0002 G1 decision" or
"Requires ADR-003 and an evidence update". The dependency scanner treated every
dotted number in a clause as a roadmap anchor, so any clause naming an RFC or
an ADR failed with `invalid dependency anchor token`. Even the preferred
hyphenated form, `RFC-0002`, failed, because `0002` was read as a zero-padded
anchor.

The fix has to answer two design questions. First, how does the scanner tell an
external document number apart from a roadmap anchor without weakening anchor
validation? Second, where do external references appear in the export, given
that they are not roadmap items and never resolve or renumber?

## Decision drivers

- Roadmap anchors must keep their current scanning and validation, so `1.02.3`
  and a bare `007` still fail with a source location, and `1.4.0` is still an
  incidental version.
- External references never resolve against the roadmap and never take part in
  renumbering, so a rewriting edit must not alter their text. A re-rendered
  parent summary may normalize whitespace (a CRLF hard break becomes a space),
  as it does for any other text; the document spelling, zero padding and
  internal references are always kept.
- The export is a versioned contract. A consumer must be able to read anchor
  dependencies without filtering out documents it cannot resolve.
- The change must not add a dependency, reach infrastructure from the domain,
  or disturb the verified anchor and source-span kernels.

## Options considered

- Fold external documents into the existing `requires` array as strings. This
  mixes resolvable anchors with unresolvable documents in one list, so a
  consumer cannot tell which entries name roadmap items. Rejected.
- Add a second, independent scan for external references after the anchor scan.
  The anchor scan would see the document number first and could reject it
  before the external scan ran. Rejected in favour of one interleaved scan.
- Mask external spans in the text before scanning for anchors. Masking loses the
  source ranges the diagnostics need. Rejected.
- One interleaved, left-to-right clause scanner that recognizes external
  references before anchors at each offset, plus a separate
  `design_document_requires` array. Accepted.

## Decision outcome

The roadmap domain gains a lexical recognizer for external references in
`src/roadmap/ops/dependency_external.rs`. The clause scanner in
`src/roadmap/ops/dependency_text.rs` consults it before the anchor scanner at
each offset, so a recognized document number is consumed whole and never
re-read as an anchor. Both shapes share the existing `Requires` clause-context
rules, including the clause terminator and the `§` sigil exclusion.

The JSON export adds a `design_document_requires` array to phase, step, task,
and detail objects. Each element is
`{ "document": "RFC-0002", "refs": ["G1"] }`. The document is normalized to the
hyphenated form while keeping source padding, and internal references are
echoed as written. Mentions with distinct reference lists stay separate in
first-occurrence order, and only identical document-and-references pairs are
deduplicated. Because a field is added, `FORMAT_VERSION` rises to `5` (version
4 was taken by the merged project-qualified-prerequisites feature).

A range of internal references such as `H4-H5` is rejected by export and by
rewriting, each with a source location, rather than expanded, because guessing
which references it means would be unsafe.

## Consequences

- A roadmap may name an RFC or an ADR in a `Requires` clause and still export
  and edit cleanly, which unblocks the roadmaps that motivated the change.
- Consumers of the JSON contract must read `format_version` 5 and the new
  array. A committed export still declaring an earlier version is reported as
  drift naming the version change when its fields decode against the current
  schema, and otherwise as an invalid committed export naming the unsupported
  version.
- The clause scanner is now the single owner of what a clause contains, so the
  rewriter and the export cannot disagree about an external reference.
- The verified anchor and source-span kernels are untouched, because the change
  is lexical and sits above them.

## Amendment

- 16 December 2026: the export field is named `design_document_requires`, not
  `external_requires`, and `FORMAT_VERSION` is `5`. After this decision was
  accepted, a separate project-qualified-prerequisites feature merged into
  `main` and took the `external_requires` field name and version 4. Because
  both features cannot share one array of incompatible element types, the owner
  chose to rename this unshipped feature's array and bump to version 5, leaving
  the shipped project-prerequisite contract unchanged.
