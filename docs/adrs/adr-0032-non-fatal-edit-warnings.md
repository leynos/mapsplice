# Architectural decision record (ADR) 0032: Non-fatal edit warnings

## Status

Accepted on 2026-12-19.

## Date

2026-12-19.

## Context and problem statement

`mapsplice` is fail-closed: an edit that would strand a dependency, address a
missing item, or splice a fragment of the wrong level fails and leaves the
target untouched. That rule protects roadmap integrity, but it leaves an inert
`Requires` clause silent. A clause such as `Requires none.`, `Requires: TBD`, or
`Requires §1.2` contains a dependency keyword that governs no recognizable
anchor, so the edit succeeds and the text survives unchanged while nothing
tells the author that the keyword has no effect. The roadmap item asks for
those clauses to be diagnosed without making them fatal.

## Decision drivers

- Diagnosis must come from the same recognizer and ownership rule the rewriter
  uses, so a warning and a rewrite cannot disagree about what a clause means.
- The edit must still succeed and its rendered document and exit status must
  not change; only diagnostics are added.
- Standard output carries the rewritten roadmap to callers and must stay
  machine-consumable, so warnings belong on standard error.
- The warning needs a stable, namespaced identity that phase 6 can absorb
  into its findings once that renderer exists.

## Options considered

### Option A: fail the edit

Reject any edit whose roadmap contains an inert `Requires` keyword. This widens
the fail-closed boundary from structural integrity to editorial prose: notes
such as `Requires none.` state deliberately that an item depends on nothing,
and refusing the edit would force a reword before an unrelated change can land.

### Option B: report through tracing only

Emit a structured `tracing::warn!` event and rely on the log. The default
`EnvFilter` is `error`, so the warning is invisible unless `RUST_LOG` is set,
and standard error carries no human-readable diagnostic. Tracing is kept as a
structured echo, not as the user-facing channel.

### Option C: validate only

Leave edit commands silent and add a separate validation command. No such
command exists in this item's scope, and a silent edit would leave the clause
undiagnosed until a later phase 6 check. Rejected.

### Option D: collect in the rewrite pass and report on success (chosen)

The dependency rewrite traversal already visits every region a `Requires`
clause can appear in, with the owning item and its source text at hand. It
collects anchorless keywords from the same candidate list it rewrites, the
domain reports them as data, the library exposes them on `RunOutcome`, and the
binary prints one formatted line per warning to standard error after standard
output succeeds.

## Decision outcome / proposed direction

Adopt Option D. A dependency keyword occurrence is a boundary-checked,
case-sensitive `Requires`; it is anchorless when no recorded dependency
candidate and no non-local reference owns it (D1, D16). Malformed tokens such as
`Requires 1.4.0` own their keyword and stay silent until roadmap item 6.1.2
(D2), and clauses whose only tokens cite another document or project stay
silent (D16). Anchorless clauses are collected inside the staged
`rewrite_dependencies` pass (D4), so a failed edit returns `Err` and drops the
diagnostics rather than reporting them beside a failure.

The application maps each domain clause to a `MapspliceWarning` whose display
is the GNU-style line (D6):

```plaintext
<path>:<line>:<column>: warning: <kind> <current>[ (was <original>)]: <message>
```

Warnings are ordered by preamble, post-edit anchor components, line, and column
(D7), reach library callers through `RunOutcome::warnings` (D13), and use
private fields and a `#[non_exhaustive]` `WarningKind` with a namespaced
`code()` (D14). Only edit commands warn, including a replacement that renders
as a no-op; `complete` and `export` do not (D17, D12).

## Known risks and limitations

- The diagnostic format is provisional until phase 6 adopts a shared
  renderer.
- Partially hidden clauses such as `Requires 1.2.1 and **1.2.2**` remain
  silent until roadmap item 1.2.4.
- Warnings are not configurable: there is no suppression flag or cap. Phase 6
  owns output-mode policy and flood control.

## Consequences

- Standard error may carry output after a successful command, so callers must
  not treat any standard-error text as a failure indicator and must not merge
  the two streams.
- `complete` and `export` do not warn (D17, D12), so the same roadmap can be
  silent under one command and diagnosed under another.
- Export already rejects `**Requires**` and records `Requires none.` as a
  clause plus prose, so edit-time warnings diverge from export until phase 6
  unifies validation (D12).
- Phase 6 is expected to absorb `MapspliceWarning` into its findings with
  `warning` severity and the same `mapsplice::dependency::anchorless_clause`
  code, reusing the domain collection rather than rescanning text.

## Architectural rationale

The warning is derived from the traversal that already owns dependency
recognition, not from a second grammar. Collecting it in the staged domain pass
preserves the fail-closed invariant by construction and keeps paths,
formatting, and stream policy at the application boundary, matching the
domain-to-adapter layering documented in the design and developers' guides.
