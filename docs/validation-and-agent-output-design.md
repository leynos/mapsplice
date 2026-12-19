# Validation and agent output design

## Status and scope

- **Status:** design for roadmap phase 6.
- **Scope:** `mapsplice validate`, including filename sequence-number
  uniqueness across a documentation set; miette-style human diagnostics; JSON
  output mode for every command; compact agent context; and a
  roadmap-maintenance agent skill.
- **Audience:** contributors implementing validation and JSON contracts,
  maintainers reviewing CLI compatibility, and agents consuming structured
  roadmap evidence.
- **Precedence:** `docs/roadmap.md` is the source of truth for planned phase 6
  scope; `docs/users-guide.md` remains the source of truth for currently
  released command behaviour; `AGENTS.md` governs quality gates, testing rules,
  and en-GB-oxendict spelling.
- **Out of scope:** ExecPlan renumbering. That is covered by
  [execplan-renumbering-design.md](execplan-renumbering-design.md).

## Problem statement

`mapsplice` can already fail closed while applying edits, but agents need a
read-only way to prove that a roadmap is well formed before they ask for a
mutation. They also need structured output for every command so they can
consume bounded evidence rather than parse human terminal text.

Phase 6 therefore adds two related contracts:

- `mapsplice validate <target>` checks roadmap syntax, dependencies, and links
  without changing the target.
- `--json` turns every command into a strict machine contract with one compact
  JSON success document on stdout, or one JSON diagnostic document on stderr.

Human diagnostics stay rich and localizable. Machine diagnostics stay stable
and non-localized.

Validation also reaches documentation sets that have no test suite of their
own. On 2026-10-13 two Architecture Decision Records both numbered `006`
coexisted on `main` in `leynos/statelet`. Git merges by path, so the disjoint
files never conflicted, and the hosted merge checks did not compare filenames.
The syntax pass therefore generalizes its duplicate-anchor check to a
sequence-number uniqueness check over a documentation set.

## Goals

- Validate the supported roadmap grammar without attempting an edit.
- Detect duplicate sequence numbers in documentation-set filenames without
  editing the documents.
- Report unresolved `Requires` references and malformed dependency tokens.
- Check local Markdown links to files, headings, and fragments.
- Render human diagnostics with source spans, labels, help text, and stable
  codes using the miette diagnostic model.
- Provide JSON success and failure schemas for every subcommand.
- Publish compact agent context describing commands, output modes, mutation
  boundaries, examples, and exit classes.
- Add an agent skill that teaches validate-before-edit and validate-after-edit
  workflows.

## Non-goals

- Fetch remote links during validation.
- Accept arbitrary Markdown outside the roadmap grammar.
- Check sequence-number contiguity, allocation order, or gaps.
- Compare an RFC's preamble number with its filename.
- Enforce task-number uniqueness across different roadmap documents.
- Detect a collision between records of one series split across directories.
  Each directory is an independent set, so this needs an explicit
  multi-directory set declaration, which this design does not define. A
  manifest-based set proposal must be reconciled with this rule before either
  is implemented.
- Renumber documents or update their cross-references automatically.
- Make JSON mode a stream for edit commands.
- Replace human miette diagnostics with JSON-only errors.
- Move domain execution into OrthoConfig.

## Command contract

The new command is:

```console
mapsplice validate [--json] <target>
```

`<target>` names a roadmap file or a documentation directory. A file target
runs the roadmap passes. A directory target discovers documentation sets
recursively below it and runs the filename sequence-number check described in
the validation model; it does not parse member documents as roadmap grammar.

Validation is read-only. It must not call the renderer except when a fixture is
explicitly testing render stability, and it must never emit rewritten Markdown.

Exit classes:

| Code | Class      | Meaning                                                                    |
| ---- | ---------- | -------------------------------------------------------------------------- |
| 0    | success    | No validation findings at `error` severity.                                |
| 1    | validation | Error-severity findings or unrecoverable invalid roadmap state.            |
| 2    | usage      | The command line or configuration is invalid.                              |
| 3    | io         | A target, linked file, directory, or config file is missing or unreadable. |
| 4    | internal   | A model invariant or unexpected bug was hit.                               |

This is a deliberate pre-1.0 exit-code break from the current binary, where
non-clap failures collapse to exit code 1. The new taxonomy must be versioned
with the JSON schema and documented in the users' guide before release.

A duplicate anchor or duplicate sequence number is an error-severity finding
and exits with class `validation`. A missing or unsupported target, or a
directory that cannot be read, exits with class `io`; a partial or unreadable
inventory must never be reported as a successful check. Documentation-set
validation adds no exit class.

Human mode writes diagnostics to stderr. Successful human validation may print
a short summary to stdout:

```text
docs/roadmap.md: ok
```

A directory target names the directory:

```text
docs: ok
```

JSON mode writes exactly one success document to stdout and no stderr:

```json
{
  "schema_version": "1",
  "kind": "mapsplice.validation_result",
  "target": "docs/roadmap.md",
  "status": "ok",
  "summary": {
    "error": 0,
    "warning": 0,
    "note": 0
  },
  "findings": []
}
```

`status` is `ok` when there are no findings. It is `findings` when warnings or
notes are present but no error-severity finding exists; this remains exit code
0 so agents can distinguish "valid with advice" from "invalid". Validation
findings at `error` severity, or an invalid roadmap state that cannot be
recovered during validation, map to the validation exit class.

JSON failure writes no stdout and one diagnostic document to stderr:

```json
{
  "schema_version": "1",
  "kind": "mapsplice.diagnostic",
  "exit_class": "validation",
  "diagnostics": [
    {
      "code": "mapsplice::validate::missing_dependency",
      "severity": "error",
      "message": "dependency 8.2.3 does not resolve",
      "path": "docs/roadmap.md",
      "range": {
        "start": { "line": 42, "column": 18 },
        "end": { "line": 42, "column": 23 }
      },
      "help": "remove the dependency or update it to an existing roadmap item"
    }
  ]
}
```

A duplicate sequence number has no text range. Its primary `path` is the first
colliding file in byte-wise sorted path order, and `related` lists the other
claimants:

```json
{
  "code": "mapsplice::validate::duplicate_sequence_number",
  "severity": "error",
  "message": "duplicate ADR sequence number 6 in docs",
  "path": "docs/adr-006-first.md",
  "help": "renumber one ADR and update its cross-references",
  "related": [{ "path": "docs/adr-006-second.md" }]
}
```

`related` is optional and is omitted when there are no related locations. Each
related location has a `path` and may carry a `range` using the same shape as
the primary location. Adding the field does not change `schema_version: "1"`
because it lands before the first schema release.

## Output mode rules

The neighbouring OrthoConfig agent-native design treats `--json` as the
canonical structured-output flag and requires strict byte ownership for stdout
and stderr. `mapsplice` should adopt that contract directly:

- success in JSON mode writes one JSON document to stdout and nothing to
  stderr;
- failure in JSON mode writes no stdout and one JSON diagnostic document to
  stderr;
- human mode may use rich diagnostics on stderr;
- protocol identifiers, finding codes, exit classes, and schema versions are
  not localized;
- subprocess output is forbidden in JSON mode.

The binary must decide JSON mode before clap emits an error. The implementation
should use a lenient pre-scan for `--json` in `argv` and route clap usage
errors through the JSON diagnostic renderer when the flag is present. The
pre-scan must not accept unknown aliases; it only selects the renderer for
errors that happen before normal parsing.

The current binary installs tracing on stderr and reports failures through both
`tracing::error!` and `eprintln!`. JSON mode must replace that behaviour. The
JSON renderer must suppress stderr tracing, route diagnostic logs to a file or
other explicitly configured sink, and keep log previews out of diagnostic JSON.
If JSON output needs to mention that sink, it must use a separately versioned
field containing only sink identifiers or status that consumers can ignore. It
must never emit trace lines beside the JSON document on stderr, and it must not
embed localized trace previews in the main diagnostic payload.

Edit commands need an additional success payload because stdout is already used
for rewritten Markdown in human mode. JSON mode should return metadata and put
the artefact in one of two places:

- in-place edits report `artifact.kind = "target_rewritten"` and the target
  path;
- non-in-place JSON edits require `--output <path>` and report
  `artifact.kind = "written_file"` with the output path and content hash.

This keeps
`mapsplice insert --json --output <path> <target> <anchor> <fragment>` compact
and valid JSON while preserving the current human stdout behaviour. For example,
`mapsplice insert --json --output rewritten.md target.md 2 fragment.md` writes
the rewritten roadmap to `rewritten.md` and reports
`artifact.kind = "written_file"` in the JSON success document. A future explicit
`--include-document` mode may embed the rewritten Markdown in JSON for small
files, but it is not the default agent contract.

## Validation model

Validation should use the existing roadmap parser and model rather than a
parallel Markdown checker, but this is not a trivial wrapper around today's
fail-fast parser. The parser error channel must grow a multi-finding mode with
line and column ranges from mdast positions. A fatal syntax error still exits
with class `validation`; when recovery is impossible, the command emits one
fatal syntax finding and stops later passes.

Findings are collected in three passes.

1. **Syntax pass:** parse the roadmap grammar and report unsupported heading
   structure, task-without-step, step-without-phase, malformed anchors, and
   duplicate anchors. For a documentation-set target the same pass checks
   filename sequence numbers instead of parsing document bodies. Both checks
   apply one uniqueness rule at different scopes.
2. **Dependency pass:** inspect `Requires` clauses using the existing
   dependency-reference predicate. Valid unresolved anchors are errors.
   Version-like or invalid dependency tokens are warnings when they appear in a
   dependency context. An edit-time warning for a `Requires` keyword with no
   recognizable anchor already exists from roadmap item 1.2.3 with code
   `mapsplice::dependency::anchorless_clause`; the phase 6 dependency pass
   should report the same condition as a `warning`-severity finding with that
   code, reusing the domain collection rather than rescanning text.
3. **Link pass:** inspect local Markdown links. The document root is the git
   repository root containing the validated file. Relative file paths must stay
   inside that root and resolve from the linking document's directory. Fragment
   links must match generated heading slugs. Remote HTTP and HTTPS links are
   reported as unchecked notes, not fetched.

### Uniqueness rule

An identifier that the syntax pass treats as a set key must be unique within
its declared scope. The rule has two scopes.

- **Roadmap document scope.** Canonical anchors must be unique within one
  roadmap document. Reusing an anchor in a different roadmap document is not a
  finding because a companion roadmap is a separate namespace; this prevents
  false positives where two documents both contain task `1.1.1`. A repeated
  anchor inside one document is `mapsplice::validate::duplicate_anchor` at
  `error` severity. The later occurrence is the primary location and the first
  occurrence is a related location.
- **Documentation-set directory scope.** Filename sequence numbers must be
  unique within each directory set. ADR and RFC sets are separate namespaces,
  so ADR 006 and RFC 0006 do not collide. Compare numbers as decimal values
  after removing leading zeros, so `adr-6-x.md` and `adr-006-y.md` collide. A
  collision is `mapsplice::validate::duplicate_sequence_number` at `error`
  severity. Emit one finding per colliding number per set. The first colliding
  file in byte-wise sorted path order is the primary location; every other
  colliding file is a related location. Omit the range because the finding is
  filename-only. The message names the set kind and number. An ADR finding's
  help text asks the maintainer to renumber one record and update its
  cross-references. Because the directory check does not read document bodies,
  it cannot know which RFCs are published, so an RFC finding's help text points
  to the RFC collision rule in `docs/documentation-style-guide.md` rather than
  naming a repair.

### Documentation-set discovery

`<target>` may name a roadmap file or a documentation directory.

A file target runs the roadmap passes above. A directory target discovers
documentation sets recursively below that directory and runs only the filename
check; it does not parse member documents as roadmap grammar. Validate a
roadmap by naming the file.

- An **ADR set** is the set of regular files directly contained in one
  directory whose names match `adr-<digits>-<slug>.md`.
- An **RFC set** is the set of regular files directly contained in a directory
  named `rfcs` whose names match `<digits>-<slug>.md`. Each `rfcs` directory
  forms its own set, so a nested `rfcs` directory is independent of
  `docs/rfcs/` and does not share its numbers.

`<digits>` is one or more ASCII decimal digits, and `<slug>` is the non-empty
remainder of the name. Only direct children of the directory belong to its set,
so a record in `docs/archive/` does not compete with one in `docs/`. This
scoping is what keeps independent record series and companion roadmaps from
producing false positives.

Discovery stays inside the git repository root that contains the target, as the
link pass does. It follows a symbolic link only when the link target resolves
inside that root. When no git root contains the target, the target directory
itself is the boundary.

Each directory is identified by its canonical path, and the walk traverses and
reports canonical directories only. It processes a canonical directory once
even when several paths reach it, so reaching an alias first cannot hide or
duplicate a set. Set kind is decided from the canonical directory: an RFC set
requires the canonical directory name `rfcs`, and an ADR set matches member
filenames regardless of any alias. A symbolic link to an ancestor resolves to a
canonical directory that is already known, so the walk skips it instead of
looping.

Findings and member paths use canonical paths, never the alias that reached a
directory. When a git root contains the target, paths are relative to that
root; otherwise they are relative to the parent of the target directory. Both
forms use `/` separators and do not depend on traversal order.

Enumerate directories through the capability helpers in `src/fs.rs` and collect
paths with the recursive sorted-walk pattern used by
`src/roadmap/render_tests.rs`. Sort traversal results before emitting findings,
so output does not depend on directory enumeration order. An unreadable
directory aborts discovery with the io exit class rather than reporting a
partial set as complete.

A duplicate sequence number is recoverable. Discovery continues through the
rest of the tree, and findings from other sets and other documents are still
reported.

Every finding carries:

- a stable `code`;
- a `severity` of `error`, `warning`, or `note`;
- a source path and optional source range;
- a short message;
- optional help text;
- optional related locations, each with a path and an optional source range.

The uniqueness rule uses the stable codes
`mapsplice::validate::duplicate_anchor` and
`mapsplice::validate::duplicate_sequence_number`. Sort findings by path, range
start, and code. A finding without a range sorts before ranged findings at the
same path. Related locations keep the same deterministic order as the primary
locations they accompany.

## Human diagnostics

Miette's `Diagnostic` trait models codes, severity, help, source code, labels,
URLs, and related diagnostics. Its graphical handler renders those diagnostics
with spans, wrapping, colour, and link controls, and exposes a render method
that can be tested in isolation from global state.

`mapsplice` should keep a domain-owned `MapspliceDiagnostic` enum and implement
the miette metadata from that enum. Tests should disable colour, URLs, and
terminal-width variance so snapshots stay deterministic.

Example human diagnostic:

```text
error[mapsplice::validate::missing_dependency]: dependency 8.2.3 does not resolve
  --> docs/roadmap.md:42:18
   |
42 | - [ ] 6.1.2. Check links. Requires 8.2.3.
   |                  ^^^^^ dependency target is missing
   |
   = help: remove the dependency or update it to an existing roadmap item
```

## Agent context

`mapsplice context --json` should emit a compact schema-versioned document:

```json
{
  "schema_version": "1",
  "kind": "mapsplice.agent_context",
  "commands": [
    {
      "path": ["validate"],
      "mutation": "read_only",
      "json": true,
      "exit_classes": ["success", "validation", "usage", "io", "internal"]
    },
    {
      "path": ["append"],
      "mutation": "write",
      "json": true,
      "exit_classes": ["success", "validation", "usage", "io", "internal"]
    },
    {
      "path": ["insert"],
      "mutation": "write",
      "json": true,
      "exit_classes": ["success", "validation", "usage", "io", "internal"]
    },
    {
      "path": ["delete"],
      "mutation": "write",
      "json": true,
      "exit_classes": ["success", "validation", "usage", "io", "internal"]
    },
    {
      "path": ["replace"],
      "mutation": "write",
      "json": true,
      "exit_classes": ["success", "validation", "usage", "io", "internal"]
    }
  ]
}
```

The context should include every edit command, `validate`, and future
maintenance commands. It should describe whether each command mutates files,
whether `--in-place` applies, where JSON success data appears, and which
examples are safe for agents to run.

## Agent skill

The roadmap-maintenance skill should be generated or checked against the agent
context so it does not drift from the CLI. The skill must instruct agents to:

- run `mapsplice validate --json` before editing a roadmap;
- prefer `mapsplice` structural edits over hand edits;
- inspect JSON diagnostics by `code` and `exit_class`;
- run validation again after an edit;
- stop for maintainer judgement when diagnostics report ambiguous links,
  duplicate anchors, duplicate sequence numbers, or failed postflight checks.

## Testing strategy

- Unit tests cover finding codes, ranges, dependency classification, and link
  target resolution.
- Behavioural tests cover `validate` success, syntax failure, dependency
  failure, link failure, and mixed finding severities.
- A documentation-set fixture with two `adr-006-*.md` files in one directory
  produces exactly one `duplicate_sequence_number` finding in a JSON golden.
- A primary and companion roadmap that both contain task `1.1.1` produce no
  findings when each is validated as a file target.
- RFC files `0001` and `0003` in `docs/rfcs/` produce no findings, proving that
  gaps are allowed.
- `adr-6-x.md` and `adr-006-y.md` in one directory produce one finding, proving
  that leading zeros do not evade uniqueness.
- ADR 006 and RFC 0006 in sibling sets produce no findings, proving that set
  kinds are independent.
- Three ADR files claiming one number produce one finding whose primary path is
  the byte-wise first path and whose related locations hold both others.
- A symbolic link that resolves to an RFC directory produces the same finding
  whichever path the walk reaches first, and diagnostics use the canonical path
  rather than the alias.
- An alias whose target lies outside the target directory but inside the git
  root reports findings on the canonical path, and an alias to a parent
  directory containing `rfcs` terminates with the same findings as a direct
  walk.
- A symbolic link cycle terminates, and an unreadable directory exits with the
  io class without reporting a partial set as complete.
- Two matching anchors in one roadmap produce a `duplicate_anchor` finding.
- Snapshot tests pin miette human diagnostics with deterministic renderer
  settings.
- JSON golden fixtures pin success and failure schemas for every subcommand.
- CLI tests assert stdout and stderr byte ownership in human and JSON modes.
- CLI tests pin JSON usage errors that happen before clap completes parsing.
- CLI tests prove JSON mode suppresses or redirects tracing stderr output.
- Agent-context fixtures prove that the skill references real commands.
- Property tests cover span ranges, dependency-token classification, link-root
  containment, and JSON state transitions. Rust implementation work should use
  `proptest`; non-Rust ports should use the nearest equivalent such as
  Hypothesis or fast-check.
- Property tests cover documentation-set sequence-number uniqueness. For
  generated ADR and RFC filename sets, each number that is equal after leading
  zeros are removed and occurs in more than one file in one directory yields
  exactly one finding, with the byte-wise first path primary and the remaining
  colliding paths related.
- Any explicit lemma or proof obligation introduced by the implementation must
  have an exhaustive proof, bounded model check, or documented finite-state
  argument before the relevant validator or JSON contract is accepted.

## Rollout

1. Add validation domain types and parsing-only checks.
2. Add the `validate` subcommand in human mode.
3. Add JSON diagnostics and validation-result schemas.
4. Add JSON success summaries for edit commands.
5. Add `context --json` and the agent skill.
6. Update the users' and developers' guides.

## References

- [Agent-native CLI assistance design](https://github.com/leynos/ortho-config/blob/main/docs/agent-native-cli-design.md).
- [miette `Diagnostic` documentation](https://docs.rs/miette/latest/miette/trait.Diagnostic.html).
- [miette `GraphicalReportHandler` documentation](https://docs.rs/miette/latest/miette/struct.GraphicalReportHandler.html).
- [mapsplice issue #150](https://github.com/leynos/mapsplice/issues/150)
  proposes this extension and records the incidents and open scoping questions.
- [statelet #134](https://github.com/leynos/statelet/issues/134) adds the
  per-repository contract that detects duplicate ADR and RFC numbers where the
  records are authored.
- [statelet #133](https://github.com/leynos/statelet/issues/133) requires
  branches to be current before merge, closing the stale-base window that let
  both ADR 006 records land.
- [statelet #135](https://github.com/leynos/statelet/issues/135) records the
  companion-roadmap task-number ambiguity that fixes the per-document anchor
  scope.
