# Architectural decision record (ADR) 0031: Own roadmap domain errors in the domain

Renumbered from 0030 on 2026-12-16 (duplicate number).

## Status

Accepted on 2026-12-09. The roadmap domain returns `RoadmapError`, and the
crate-level `MapspliceError` wraps it transparently at the command boundary.

## Date

2026-12-09.

## Context and problem statement

`MapspliceError` began as one flat enum shared by every layer. It held the
roadmap grammar and dependency failures beside `Export(ExportError)`, `Clap`,
`Configuration`, and `Io`. The issue counted nine domain variants; by the split
the enum held twelve, because the completion work had added
`UnsupportedAnchorLevel`, `DetailOutOfRange` and `UnsafeCompletionEdit`. The
roadmap domain therefore had to name a type that also described JSON export,
command-line parsing, and filesystem access, and the dependency direction
pointed outward.

Issue #211 asked for a domain error that describes only the roadmap invariants.
The observable CLI behaviour had to stay stable: existing failures must keep
their exact `Display` text, their `class()` string, and their `Error::source()`
presence, because operators and tests match those values. The public library
API was allowed to break if the migration was recorded.

## Decision drivers

- The roadmap domain must not describe export, JSON, or filesystem concepts.
- The command error must remain the single type that `main` reports, and
  `class()` must stay a `const fn` for the trace and metrics paths.
- A failure's error variant must be constructed by the boundary that owns the
  failure, so construction sites are auditable.
- The rule must be enforced by a deterministic gate, not by convention.
- The public API break must be recorded for library callers.

## Requirements

### Functional requirements

- `parse_roadmap`, `parse_fragment`, `parse_anchor`, `render_roadmap`,
  `apply_command`, the number constructors, and `RoadmapAnchor: FromStr` return
  `RoadmapResult<T>`.
- `MapspliceError` remains the command error, with transparent `Roadmap` and
  `Export` variants.
- `roadmap::export::serialize` returns `serde_json::Error`; the export command
  maps it to `ExportError::Serialization`.
- `SourceLocation` stays reachable at `mapsplice::SourceLocation`.

### Technical requirements

- `Display`, `class()`, and `source()` for every existing failure are unchanged.
- `class()` remains usable in a `const` context.
- The domain-purity gate rejects `MapspliceError`, `ExportError`, and
  `crate::error` in production sources under `src/roadmap`, including grouped,
  renamed, and aliased forms.
- Contract tests pin the observable error behaviour before and after the split.

## Options considered

### Option A: keep the flat variants and map field by field

`MapspliceError` keeps its roadmap variants. The domain returns `RoadmapError`,
and the boundary maps each variant into its flat counterpart.

The mapping duplicates every variant and field, and any new domain failure
requires edits in two enums plus a conversion arm. The duplication is exactly
what the split is meant to remove.

### Option B: wrap the domain error transparently

The twelve variants move to `RoadmapError` in `src/roadmap/error.rs`.
`MapspliceError::Roadmap(#[from] RoadmapError)` carries them with
`#[error(transparent)]`, and `class()` delegates to `RoadmapError::class()`.
This mirrors the existing `Export(ExportError)` shape.

The boundary stays one type, no field is duplicated, and the observable
behaviour survives because a transparent variant forwards `Display` and
`source()`.

### Option C: keep the domain error crate-internal

Public domain functions keep returning `MapspliceError`, and `RoadmapError` is
used only inside the domain.

This leaves the public domain API describing infrastructure failures, which is
the condition the issue exists to remove. It also gives the domain nothing to
return without converting, so the dependency still points outward.

| Topic                | Option A  | Option B         | Option C        |
| :------------------- | :-------- | :--------------- | :-------------- |
| Domain API ownership | split     | split            | unsplit         |
| Duplicated variants  | yes       | no               | no              |
| Observable contract  | preserved | preserved        | preserved       |
| Construction owners  | two enums | one per boundary | one shared enum |

_Table 1: Comparison of the error-ownership options._

## Decision outcome / proposed direction

Option B. The domain owns `RoadmapError` and `RoadmapResult`; `MapspliceError`
wraps the domain error transparently and stays the command-level type. Export
serialization failures are constructed only in `src/export_command`, and `Io`
only in `src/fs`. `main` keeps typed handling rather than converting to an
opaque report.

`tests/error_contract.rs` was written and run before the split and passes
unchanged afterwards, so the `Display`, `class()`, and `source()` contract is
held by evidence rather than inspection. The domain-purity gate gained a fifth
shape that rejects the boundary type names and `crate::error`; the script and
its tests change together. `docs/migrations/0.2.0.md` records the public API
break for callers.

## Goals and non-goals

- Goals:
  - Give the roadmap domain an error type that names only its own failures.
  - Keep the CLI error contract stable for existing failures.
  - Keep one construction owner for each error family.
  - Enforce the ownership rule in the existing purity gate.
- Non-goals:
  - Introducing `eyre` or another opaque reporting layer.
  - Changing error messages, locations, exit codes, or metrics classes.
  - Splitting `ExportError` further or moving it into the domain.

## Known risks and limitations

- The purity gate is textual and name-based. It masks comments and string
  literals before matching, so prose that names a boundary type is not a
  violation, while a longer identifier containing a reserved name is allowed.
  The limits are documented in the script header and the developers' guide.
- The gate does not resolve names through the compiler. It classifies a
  crate-root `use` tree by counting `super` steps against the source's module
  depth and by tracking inline `mod` blocks, both textually. An alias of an
  infrastructure module or of the crate root is caught only by the shapes the
  script enumerates, so a new aliasing form would need a new shape and a test.
  A path built from separate runtime pieces is out of reach.
- The public API break affects callers that match the removed flat variants.
  The migration note and the version bump are the mitigation.
- `Markdown` and `UnexpectedFragment` have no reliable public trigger, so their
  contract rows construct the variants directly; the row pins the message and
  class, not a parser path.

## Architectural rationale

The split makes the dependency direction and the error-construction ownership
the same rule: a failure is described, raised, and constructed at the boundary
that owns it. Transparent wrapping keeps that change invisible to command
callers and to the CLI, which is the property that made the refactor safe to
perform under a contract test. The gate turns the rule into a failure the build
can report, matching how the repository already enforces the domain's freedom
from filesystem and environment access.
