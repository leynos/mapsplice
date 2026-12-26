# Mapsplice users' guide

An optional phase `0` may precede phase `1`. It must be the unique first phase.
Its descendants and dependency references use ordinary anchors such as `0.1.2`
and `0.1.2.1`. Steps, tasks and sub-tasks start at one. Leading zeros remain
invalid.

Structural edits retain the numbering origin: phases are numbered from zero
when the first phase is zero and from one otherwise. Replacing phase zero
requires a fragment beginning with phase zero, and replacing another phase
cannot introduce phase zero. Inserting before phase zero is an error; inserting
a phase-zero fragment before the first positive phase establishes the origin.
Deleting phase zero leaves the first remaining phase numbered one.

This guide is for `mapsplice` users who need to edit roadmap-shaped Markdown
documents and understand the tool's supported grammar and constraints.
`mapsplice` edits roadmap-shaped Markdown documents by applying one structural
change at a time, then renumbering the affected roadmap items for the
maintainer. It is deliberately narrow: the tool understands a specific roadmap
grammar and will reject documents that drift outside it.

> The upstream OrthoConfig guides imported into this repository are separate.
> If an imported migration guide's `users-guide.md#anchor` link brought you
> here, follow the same anchor in
> [ortho-config-users-guide.md](ortho-config-users-guide.md); for example,
> [use the generated message identifiers](ortho-config-users-guide.md#use-the-generated-message-identifiers)
> and
> [export identifier artefacts](ortho-config-users-guide.md#export-identifier-artefacts-for-tooling).
> The full link mapping is recorded in
> [ortho-config-doc-provenance.md](ortho-config-doc-provenance.md).

## Installation

Install `mapsplice` from the repository root:

```bash
cargo install --path .
```

For one-off local runs during development, use:

```bash
cargo run -- <subcommand> ...
```

## The roadmap shape `mapsplice` expects

`mapsplice` treats a roadmap as four structural levels:

- **Phases** are level-2 headings such as `## 8. Phase title`.
- **Steps** are level-3 headings such as `### 8.2. Step title`.
- **Tasks** are Markdown list items whose first paragraph begins with a number
  such as `- [ ] 8.2.3. Task title`.
- **Addendum sub-tasks** are nested task checklist items whose first paragraph
  begins with a fourth-level number such as `- [ ] 8.2.3.1. Sub-task title`.

Optional document preamble content may appear before the first numbered phase.
Tasks may also contain extra paragraphs or nested bullet lists beneath the
first numbered paragraph. Ordinary nested bullets remain task body Markdown;
numbered nested checklist items that use the fourth-level form are addendum
sub-tasks owned by their parent task. A nested list is invalid if any item
begins with a task-level number, even when other items are ordinary bullets or
fourth-level addenda.

A checkbox detail inside a task body may contain ordinary nested bullets and
paragraphs, but it must not contain a numbered checklist item. Only a task owns
addendum sub-tasks, so a number beneath a checkbox detail has no valid anchor
and the document is rejected at parse time. Keep addendum sub-tasks in the
task's own list instead.

GitHub-flavoured Markdown footnotes are supported. A reference such as `[^1]`
is accepted wherever inline text is — phase and step titles, task titles and
bodies, entries and checkbox details — and a definition such as
`[^1]: Background reference.` is accepted wherever a body block is, including
after the last phase. Definitions are citation material, not roadmap content: a
rewrite preserves their bytes whenever it leaves the containing block
untouched. The JSON export keeps the visible `[^marker]` in the field that
cites it but emits no value for the definition, and neither a reference nor a
definition is scanned for `Requires` anchors. A citation inside a `Requires`
clause stays visible even when the clause's dependency text is removed from the
prose. For example, `Requires 1.1.1.[^note] See source.` keeps its dependency
and its citation marker in the exported text.

A definition never closes its section. One written between two task lists of
the same step leaves both lists in that step. Placement is decided per label: a
definition whose label is not already defined by a task or sub-task body moves
ahead of the merged list so it precedes later tasks and their definitions,
while a definition whose label is already defined by a task or sub-task body
stays after the task list so the earlier definition keeps the citation binding.
A subtree carrying both kinds of label is split so each definition follows its
own rule, and definitions sharing a label stay in source order. A split subtree
promotes its nested definitions to the top level of their destination so copies
extracted from different ancestors keep source order.

Definitions in non-task containers, including lists and block quotes, are
recovered when their step or phase is deleted or replaced, then carried into a
surviving section so citations elsewhere keep their source. Definitions in task
bodies belong to those tasks and leave with them when the task is deleted or
replaced. When the replacement fragment defines the same label, the fragment's
definition wins and the rescued copy is dropped; any nested definition inside
the dropped copy whose own label does not collide takes its place, so a
citation to it keeps its source. If the fragment replaces only a nested
definition inside a rescued outer definition, the nested copy is removed and
the outer definition survives; any non-conflicting definition nested inside the
removed copy takes its place inside the surviving definition, preserving the
original order between surviving duplicate labels.

Rescue moves the footnote itself. If it contains `[guide][manual]`, deleting
the section containing a separate `[manual]: …` link definition removes that
destination. Keep shared link definitions in the preamble or write an inline
link inside the footnote so its destination travels with it.

Byte preservation is tracked per block and nested definition. An unchanged
definition inside a rewritten list keeps its original source bytes. Split or
pruned definitions retain their surviving original source lines, adjusting
container indentation when promoted. Missing source spans use canonical
rendering. Raw reference-style image syntax in surviving definition content is
preserved. Canonical inline text also uses the original source spelling for
footnote references when available.

Anchors on the command line map directly to those levels:

- `8` targets a phase
- `8.2` targets a step
- `8.2.3` targets a task
- `8.2.3.1` targets an addendum sub-task

Fragments supplied to `insert` and `replace` must contain one or more sibling
items at the same level as the target anchor. A task or sub-task fragment
contains exactly one top-level list. Indent a footnote definition inside its
item, or put a standalone definition in the roadmap or a phase or step body. A
standalone definition after the fragment list would be a second root block.

### Anchor and list recognition

An anchor has one to four canonical decimal components. The phase may be zero,
but only as the unique first phase. Every later component must be positive.
Valid examples include `0`, `0.1`, `8.2.3` and `8.2.3.1`. Invalid examples
include `1.0`, `08`, `8.02`, `8.`, `8..2` and `8.2.3.4.5`. A zero step, task,
or sub-task component is rejected with a diagnostic naming that component, such
as `step number 0` or `task number 0`. There are no accepted noncanonical
spellings, and an anchor rendered canonically parses back to the same
components and level. Component values are bounded by `u32`; an overlong digit
run is rejected rather than wrapped.

The parser recognizes a structural prefix from the **original source bytes**,
not from the decoded Markdown text node. A checkbox item whose source begins
with a backslash-escaped or entity-encoded prefix (`1\.1\.1\.` or
`1&#46;1&#46;1&#46;`) is ordinary body text, even though the decoded value
reads like a number. This keeps literal numbering from acquiring a structural
role.

Structural list items must be unordered checklist items. A step-level list that
contains a numbered task item must contain only numbered task items; a
step-level list with no numbered task item is ordinary step body. Items may not
mix structural and non-structural roles at that level, in either order, and a
list that hides a structural item after an ordinary bullet is rejected rather
than preserved as body. The same rule applies to a fragment's root list. A list
nested beneath a task is the one exception: ordinary body bullets and addendum
sub-tasks may share it, and their source order is preserved as alternating body
runs and sub-tasks. That mixed shape is the behaviour pinned by
[#149](https://github.com/leynos/mapsplice/issues/149).

A checkbox item whose source prefix is numeric but malformed, or whose level
does not match its container, is rejected with an `InvalidRoadmap` diagnostic
rather than treated as body text. The separator after the final component must
be a literal dot and space; a tab, line break, or end of the opening text in
that position is malformed. This aligns the parser's structural classification
with the export adapter, which has always rejected such prefixes; checkbox
details inside task bodies remain a separate adapter boundary recorded in the
verification ledger. Non-checkbox bullets remain ordinary body content even
when their text starts with a number.

Sub-task and fragment identities must be unique within their source. A fragment
that repeats an anchor, or a structural list that would produce two items with
the same identity, is rejected instead of allowing a later mapping step to
overwrite one identity silently.

## Command overview

`mapsplice` supports five edit operations and a read-only export:

```text
mapsplice append <target> <file-to-append>
mapsplice insert <target> <anchor> <file-to-insert>
mapsplice insert --after <target> <anchor> <file-to-insert>
mapsplice delete <target> <anchor>
mapsplice replace <target> <anchor> <file-to-replace-with>
mapsplice complete [--suffix <text>] [--detail <n>] <target> <anchor>
mapsplice export [--format json] <target> [--check <export>]
```

By default the rewritten roadmap is written to standard output. Use
`--in-place` or `-i` to rewrite the target file instead.

### Help and diagnostics

Use `mapsplice --help` for the command list or `mapsplice help insert` for help
on one operation. Top-level help begins with the stable usage line
`Usage: mapsplice [OPTIONS] <COMMAND>`. Successful roadmap output and help text
are written to standard output. If a reader closes that output pipe, including
while writing roadmap output or help, `mapsplice` exits successfully. Other
standard-output write failures produce a diagnostic on standard error and an
unsuccessful exit. Invalid command-line input and errors from reading,
validating, or editing roadmap files also produce diagnostics on standard error
and exit unsuccessfully. Successful edit commands may also write non-fatal
warnings to standard error after standard output; see [Warnings](#warnings).
The unreleased help and diagnostic logging changes are listed in the
[0.2.0 migration notes](migrations/0.2.0.md).

### Warnings

Edit commands (`append`, `insert`, `delete`, and `replace`) report a non-fatal
warning on standard error for each `Requires` keyword that governs no
recognizable dependency anchor. The edit still succeeds, exits 0, and writes
the rendered document to standard output or the target exactly as it would
without the warning. `complete` and `export` do not report these warnings.

Each warning is one line in this format:

```plaintext
<path>:<line>:<column>: warning: <kind> <current>[ (was <original>)]: <message>
```

- `<path>` is the target or fragment path as given on the command line.
- `<line>` and `<column>` are the one-based coordinates of the `Requires`
  keyword in that file as it was read, before the edit. After `--in-place` the
  coordinates still name the input file, while `<current>` is the item's number
  after the edit; `(was <original>)` gives the number written in that file when
  renumbering changed it.
- `<kind>` is `phase`, `step`, `task`, or `sub-task`, or `preamble` for text
  outside any item (which has no number).
- `<message>` is `` `Requires` clause has no recognizable dependency anchors ``.

Warnings are ordered preamble first, then by the post-edit anchor's components
compared lexicographically (`1 < 1.1 < 1.1.1 < 1.1.1.1 < 1.1.2 < 1.2 < 2`),
then by line and column. There is one warning per anchorless keyword
occurrence, with no de-duplication. Text in a phase's trailing blocks sorts
with its phase, before the phase's steps.

For example, deleting task `1.1.1` from:

```markdown
- [ ] 1.1.1. First task.
- [ ] 1.1.2. Second task.

  - Requires none.
```

writes the renumbered roadmap to standard output and this line to standard
error:

```text
roadmap.md:10:5: warning: task 1.1.1 (was 1.1.2): `Requires` clause has no recognizable dependency anchors
```

Warnings go to standard error so standard output remains the rewritten roadmap.
Do not merge standard error into standard output (`2>&1`): a warning is not a
failure, and redirecting the merged stream to the target would corrupt the
roadmap. To inspect the warnings without changing a file, preview to a separate
file and leave standard error on the terminal:

```bash
mapsplice delete docs/roadmap.md 1.1.1 > /tmp/roadmap.md
```

### `export`

```bash
mapsplice export --format json docs/roadmap.md
mapsplice export --check docs/roadmap.json docs/roadmap.md
```

`export` reads the canonical Markdown roadmap and writes a deterministic,
versioned JSON representation to standard output. The JSON contains phases,
steps, tasks, checkbox states, dependency references, labelled content, nested
checkbox details, external design-document requirements, project-qualified
prerequisites, and structured GFM tables. Its complete version 5 contract is
documented in the [roadmap export format](roadmap-export-format.md). The
Markdown preamble is excluded. Plain text is exported literally, so characters
such as `(` and `_` appear as written rather than backslash-escaped; formatting
such as `**bold**` keeps its Markdown delimiters, and a footnote reference
keeps its `[^1]` marker in the text that cites it. Reference-style links — full
`[text][label]`, collapsed `[text][]` and shortcut `[label]` — export as inline
`[text](destination)` links resolved from the roadmap's link reference
definitions, and the definitions themselves are excluded. A link therefore
exports the same value however its source spells it, and `--check` reports no
drift when it moves between inline and reference syntax. JSON export rejects
images in exported text, including inline images with explicit destinations.

A GFM table in a phase preamble, in step content before the task list, or in
trailing phase or step content exports as one entry whose `table` field holds
the rendered header and rows. A table inside a task body is unsupported: the
export fails with a located diagnostic and suggests expressing the rows as a
list.

Version 4 exports project-qualified task prerequisites in each task's
`external_requires` array. For example, `Depends on Tools 6.1 through 6.3.`
exports a selector with project `Tools`, start `6.1` and inclusive end `6.3`.
Mapsplice preserves these selectors without looking up another repository or
expanding a range. The consumer binds each alias to a repository and revision.
Local `Requires` rewrites and validation leave foreign-project numbers,
archive-work citations, and RFC or ADR identifiers unchanged. A prose
introduction ending in a colon immediately before a list can label its entries.
`--check` reports changes to `external_requires` as drift. See the
[roadmap export format](roadmap-export-format.md) for the complete field
contract.

Only complete project-qualified clauses create selectors. Ordinary prose and
unqualified numeric text such as `Depends on 9.1.` remain ordinary task text.
Malformed aliases or selector lists in a project-qualified clause produce a
diagnostic at the task that contains the clause. During renumbering, Mapsplice
preserves the foreign selector list and archive-work citations while still
rewriting later local references in the same sentence.

HTML comments have no rendered content and are almost always tooling
directives, such as `<!-- markdownlint-disable-next-line MD013 -->` before a
link that cannot be wrapped, or a `<!-- roadmap:end -->` section marker. A
block that consists only of comments is skipped, exactly as a thematic break
is, and contributes no JSON value. Other HTML keeps failing with a source
location, so no rendered content is dropped silently and the rewriting commands
still preserve every comment byte for byte.

`--format json` is the default. `--check <export>` compares the committed JSON
with a fresh export. An exact match exits 0 without output. A mismatch exits 1
and writes an item-oriented diff and regeneration command to standard error;
unreadable or invalid JSON reports the export path and parse diagnostic. That
standard-error output is a failure diagnostic: unlike the non-fatal warnings
edit commands write on success, `export --check` exits 1 and does not report
anchorless-clause warnings. The diff identifies changed source order as well as
fields, additions and removals. The command never writes either input file and
ignores `--in-place` and its configuration defaults. Exporting without
`--check` exits 0 with JSON on standard output; parse, schema, I/O and drift
errors exit 1.

The same operation is available to library callers through `run_request` with
`CommandKind::Export { format, check }`. A request without `check` returns a
`RunOutcome` whose `stdout` holds the rendered JSON and whose `written_path` is
`None`. A request with `check` returns a silent success when the committed
export matches, and otherwise fails with
`MapspliceError::Export(ExportError::Drift)`, whose `differences` field carries
the same item-oriented report as the CLI. An unreadable or schema-invalid
committed export fails with
`MapspliceError::Export(ExportError::InvalidCommitted)`, and a serialization
failure with `MapspliceError::Export(ExportError::Serialization)`. A source
read failure surfaces as `MapspliceError::Io`, because it belongs to the
caller-supplied reader rather than the export contract. Library callers supply
the roadmap path in the request; the export orchestration reads it through the
same UTF-8 reader as the edit commands.

Roadmap diagnostics now carry source coordinates.
`RoadmapError::InvalidRoadmap` and `RoadmapError::DanglingDependency` expose an
`Option<SourceLocation>`, and their `Display` output starts with
`line N, column M:` when the parser knows the position. The reported position
names the offending token in the original Markdown, even when a `Requires`
clause wraps onto a continuation line or an item is indented, because the
diagnostic resolves against the parsed document rather than the normalized
text. Code that matches either variant exhaustively must account for the new
field. Domain entry points such as `parse_roadmap`, `parse_fragment`, and
`apply_command` return `RoadmapResult`; command-level callers see the same
failure as `MapspliceError::Roadmap(RoadmapError::Variant)`.

Export activity is summed in the process-local `MetricsSnapshot` returned by
`metrics_snapshot()`. `export_attempts` counts export invocations;
`export_emitted` counts a render without `--check`; `export_matches` counts a
`--check` run whose bytes equal the committed file; `export_drifts` counts a
`--check` run rejected with `ExportError::Drift`, including formatting-only
byte drift; and `export_failures` counts every other error. Drift is never
counted as a failure. The counters describe the current process only, so a
restart resets them.

## Worked example

Start with a target roadmap:

```markdown
## 1. Phase one

### 1.1. Step one

- [ ] 1.1.1. First task.

## 2. Phase two

### 2.1. Step two

- [ ] 2.1.1. Second task. Requires 2.1.1.
```

Create a fragment containing one or more sibling items. This fragment adds a
new phase:

```markdown
## 9. Inserted phase

### 9.1. Added step

- [ ] 9.1.1. Added task. Requires 9.1.1.
```

Insert the fragment before phase 2:

```bash
mapsplice insert target.md 2 fragment.md
```

The result will:

- insert the new phase before the original phase 2
- renumber the inserted phase to `2`
- renumber the original phase 2 to `3`
- rewrite dependency prose such as `Requires 2.1.1.` to `Requires 3.1.1.`

Only local `Requires` dependency references are rewritten. Project-qualified
prerequisites and RFC or ADR citations do not name local dependencies and are
left unchanged. Archive-work citations are also preserved. A `Requires` clause
is recognized in task or sub-task text, including hard-wrapped lines, and at
the start of a nested task or sub-task body bullet item. Whitespace and
Markdown hard breaks between the keyword and anchors, and between anchors in
one clause, do not change the references that are found.

An anchorless `Requires` keyword — one that governs no recognized anchor — is
reported as a warning on standard error, and the edit still succeeds (see
[Warnings](#warnings)). This includes `Requires none.`, `Requires: TBD`, a bare
`Requires` or `Requires.` at the end of a paragraph, `Requires §1.2`,
`Requires-1.2`, `Requires v1.2`, `Requires none1.2`, a table cell
`| Requires |`, a keyword whose number sits in a different inline group
(``**Requires** 1.2.1``, ``Requires `1.2.1` ``, ``Requires [1.2.1](#x)``), and
`Requires none; see 1.2.1` (the semicolon ends the clause). Lowercase
`requires`, `PreRequires`, `Requirements`, and any keyword inside inline code,
fenced code, HTML, a link destination, or a footnote definition are not
dependency text and do not warn.

An internal label in a recognized document reference does not start another
clause. For example, `Requires RFC-0002 Requires-2.` produces no warning.
Standalone `Requires-2.` still warns.

To fix an anchorless warning, make the dependency recognizable or make clear
that the clause is deliberate. If a number is meant to be a dependency but sits
in a different inline group, move it into the same plain-text run as the
keyword (for example `Requires 1.2.1.`). If the keyword is prose rather than a
dependency, reword the clause or wrap the keyword in inline code: the scanner
treats no keyword inside inline code as dependency text. Never un-quote a
deliberately quoted number just to silence a warning; inline code is how a
number stays outside the dependency grammar. Clauses whose only tokens are
malformed dependency tokens such as `Requires 1.4.0` remain silent until
roadmap item 6.1.2. Clauses whose only tokens cite another document or project
(`Requires RFC 9110.`, `Requires archive work 2.1.1.`) are silent by design. A
clause that hides some anchors behind emphasis, inline code, or a link label
(`Requires 1.2.1 and **1.2.2**`) owns one recognized anchor and stays silent
until roadmap item 1.2.4.

A numeric range such as `Requires 1.1.1-1.1.3.` is not a supported clause form,
but it is not ignored either. A hyphen is not an anchor character, so the
scanner reads the two endpoints as two separate anchors and rewrites each one
on its own item's behalf. The range is never expanded: a clause naming two
anchors keeps exactly two anchors, however many items the range spanned.
Deleting `1.1.2` from a roadmap requiring `1.1.1-1.1.3` therefore yields
`Requires 1.1.1-1.1.2.`, while deleting an endpoint fails the edit as a
dangling dependency.

A clause may also name an external design document, such as an RFC or an ADR.
Write the type, `RFC` or `ADR` (matched case-sensitively), then the number,
with a hyphen (`RFC-0002`) or a space, optionally followed by a hyphen
(`RFC 0002`, `RFC -0002`). Zero padding is kept, so `ADR 007` and `ADR-007`
both name ADR 7. One or more internal references may follow the number, naming
a gate, decision or section: letters followed by digits, with or without a
hyphen (`G1` or `G-2`), separated by spaces or commas. External references may
appear anywhere in the clause, before, between, or after roadmap anchors, with
prose around them, as in
`Requires 1.1.1 and the scope foundation from RFC 0002`. They never resolve
against the roadmap, are never renumbered, and edits preserve their reference
text. A rewrite may normalize whitespace in the containing summary, as it does
for other rendered prose. A range of internal references such as `H4-H5` is
rejected by `export` and rewriting edits rather than guessed at; name each
reference separately instead. The document number and each internal reference
must be complete: a dotted citation such as `RFC 1.1.3` is not read as `RFC-1`,
and `G1.2` is not read as `G1`; their text stays ordinary prose. When a
document reference and a hyphen-prefixed word meet in one clause, such as
`RFC-0002,task-2.1.1`, documentary context takes precedence: a letters-then-
hyphen prefix followed by dotted digits is prose when connected to the document
only by whitespace, commas, or `and`. An intervening word such as `the` ends
that context, so `RFC-0002 and the task-2.1.1` lets the base anchor scanner see
`2.1.1`. Outside a document context, `task-2.1.1` still scans `2.1.1` as
before. Leading punctuation before a reference does not hide its context:
`(RFC-0002 G-2.1.1)` protects the dotted suffix just as the unparenthesized
form does, and parenthesized dotted citations such as `(RFC 1.1.3)`,
`(ADR-1.1.4)`, `(RFC -1.1.3)`, and `(ADR -1.1.4)` also stay prose. A trailing
comma after the document word ends the cue, so in `Requires RFC, 2.1.1.` the
`2.1.1` remains an anchor and `Requires RFC, 007.` still fails validation.
Footnote references are transparent to this scan: their labels are never read
as anchors or document references, and a citation marker remains visible in
exported text even when it falls inside a removed dependency span.

Dependency references follow the item, not the number. Inserting items shifts
the anchors of everything after the insertion point while leaving every
existing item's identity intact, so a clause that required `1.1.1` before the
insert still names whichever item that was, now carrying its new anchor.

Replacement edits an item in place when it can. Replacing one phase, step,
task, or addendum sub-task with exactly one fragment item that carries the
addressed anchor continues the addressed identity, so a surviving clause keeps
naming that item rather than failing as dangling. Checking a task off is the
common case; its identity survives because the replacement occupies the same
structural position and anchor, not because its text is unchanged. When the
replacement keeps the addressed number, the clause's text is unchanged too.
Renumbering can still move the item: replacing `1.1.3` in a step that holds only
`1.1.1` and `1.1.3` gives the replacement `1.1.2`, so the clause is rewritten
to the new number. It keeps the dependency either way.

For example, checking off a depended-upon task uses a fragment holding only:

```markdown
- [x] 1.1.2. Depended-upon task.
```

The dependant below keeps its clause pointing at `1.1.2`:

```markdown
- [ ] 1.1.3. Dependent task.
  - Requires 1.1.2.
```

Replacing an item with the identical item is a no-op when rendering would
otherwise change only line terminators: the command exits successfully, preview
emits the target's own bytes, and in-place mode leaves the file untouched. A
no-op therefore keeps the source's line terminators exactly, including CRLF and
a missing final terminator. A target whose content the renderer would change is
still normalized, because a no-op never skips a required formatter
normalization.

Source bytes are preserved only for items the splice does not re-render. The
addressed item, a parent whose content changed, and headings are emitted
canonically with LF. Replacing a sub-task therefore re-emits a clause in its
parent task's summary even when the clause's anchor does not change. A task
item that keeps its source also keeps an interior CRLF terminator. The final
newline of the rendered document is always LF, as [Output modes](#output-modes)
describes.

A replacement retires the addressed identity when it cannot be read as an edit
of that item: it supplies several sibling items, or one item whose anchor
differs from the addressed anchor. Delete retires its item too. A retired
identity is gone, so any surviving clause that still required it makes the
operation fail with a dangling-dependency error rather than silently
re-pointing the consumer at a replacement item that inherited the old number.
Nothing is written in any failing case, including in place, so the target is
left byte-identical.

Incidental numeric text is preserved: section references (`§2.1`), semantic
versions (`1.4.0`), ordered-list numbering, and numbers inside code examples
are all left exactly as written.

## Command details

### `append`

```bash
mapsplice append <target> <file-to-append>
```

`append` is phase-only in the current release. The fragment file must contain
one or more phases, and those phases are appended to the end of the target
roadmap. A fragment containing phase `0` is rejected because phase zero must be
the first phase.

When the target roadmap is gate-clean, `append` preserves untouched existing
task lists byte-for-byte, including deliberate blank lines and nested body
spacing. Task lists are regenerated only when the operation changes that list,
for example by renumbering, replacing, deleting, inserting tasks, or rewriting
dependency text inside the list.

### `insert`

```bash
mapsplice insert <target> <anchor> <file-to-insert>
mapsplice insert --after <target> <anchor> <file-to-insert>
```

`insert` places sibling content before the addressed anchor by default. Pass
`--after` to place the fragment after the anchor instead. Inserting before
phase zero is rejected because no phase can precede it. Inserting a fragment
beginning with phase zero before the first positive phase of a roadmap without
phase zero establishes that origin; inserting a phase-zero fragment anywhere
else is rejected.

Task-level inserts preserve unchanged task source byte-for-byte, including
continuation-line indentation.

Examples:

```bash
mapsplice insert docs/roadmap.md 8 new-phase.md
mapsplice insert --after docs/roadmap.md 8.2.3 new-task.md
```

During a structural splice, unchanged target tasks and addendum sub-tasks
retain their exact source wrapping and indentation, including required blank
separators around nested bodies. Exact source is reused only while it remains
formatter-stable. Here, `formatter-stable` means that ordered or nested list
markers and code-fence delimiters remain stable; instability in either causes
canonical rendering. Changes to an item's own number or text,
dependency-related content, or structural descendants invalidate that source,
so the item may be rendered canonically.

### `delete`

```bash
mapsplice delete <target> <anchor>
```

`delete` removes exactly one addressed phase, step, or task. Any later items at
the same or deeper levels are renumbered as needed. Deleting phase zero removes
the zero origin, so the remaining phases compact from one.

Task-level deletes preserve unchanged surviving task source byte-for-byte,
including continuation-line indentation.

Canonical output can include `<!-- mapsplice: preserve body list boundary -->`
when a deleted addendum leaves same-kind body lists that must remain distinct.
The marker remains stable while its task remains in the roadmap. Adjacent tight
bullet-list runs merge into one list when the separating addendum is removed.

### `replace`

```bash
mapsplice replace <target> <anchor> <file-to-replace-with>
```

`replace` removes the addressed item and splices in one or more sibling items
from the fragment file. Replacing a phase with multiple phases is supported,
provided the fragment itself contains phases. Replacing phase zero requires a
fragment beginning with phase zero; replacing any other phase cannot introduce
phase zero.

Task-level replacements preserve unchanged sibling task source byte-for-byte,
including continuation-line indentation and interior line terminators; only the
document's final newline is normalized.

Replacing a single item with one fragment item that carries the same anchor is
an in-place edit: the addressed item's identity continues and dependency
references to it keep resolving. When the replacement keeps the addressed
number, those references also keep their text; when renumbering moves the item,
they are rewritten to its new number. A replacement that changes the anchor or
supplies several sibling items retires the addressed identity, as the
dependency-reference section describes.

Canonical output can include `<!-- mapsplice: preserve body list boundary -->`
when replacement output must keep same-kind body lists distinct. The marker
remains stable while its task remains in the roadmap. Adjacent tight
bullet-list runs merge into one list when the separating addendum is removed.

Inserted or replaced tasks, and tasks whose number or dependency reference
changes, or whose sub-task content is edited, are rendered canonically.

### `complete`

```bash
mapsplice complete docs/roadmap.md 1.3.1
mapsplice --in-place complete docs/roadmap.md 1.3.1
mapsplice --in-place complete --suffix "— done" docs/roadmap.md 1.3.1
mapsplice --in-place complete --detail 1 docs/roadmap.md 1.3.1
```

`complete` checks off exactly one addressed task (`8.2.3`) or addendum sub-task
(`8.2.3.1`). Phases and steps have no checkbox, so those anchors are rejected
with a typed error. Unlike the structural edits, `complete` takes no fragment
file and never validates or rewrites `Requires` references, so a task can be
checked off whatever other tasks depend on it.

Task and addendum bodies may carry unnumbered checkbox details: follow-on
obligations written as nested `- [ ]` bullets and exported with `number: null`.
`--detail N` completes the Nth such detail directly owned by the anchored item,
counting from 1 in Markdown source order. This matches the detail's position
among the item's unnumbered `details` in the export. The `details` array also
lists numbered addendum sub-tasks, in source order, so filter it to the entries
with `number: null` before counting; the raw array index is the ordinal only
when the item has no numbered addenda. Numbered addendum sub-tasks are not
unnumbered details and keep their anchor selector, and a checkbox nested
beneath another detail belongs to that detail rather than to the anchored item.

Only the selected detail's marker changes; the parent's checkbox, numbering,
wrapping, `Requires` references, and any nested bullets or paragraphs stay
byte-for-byte. The done marker follows the same placement rules as a task
title. Completing an already ticked detail is a no-op. A zero or out-of-range
ordinal fails with `MapspliceError::Roadmap(RoadmapError::DetailOutOfRange)`,
whose message states how many unnumbered details the item directly owns and
locates the item in the source. An item with no unnumbered details therefore
reports a count of zero.

The edit is a source patch, not a re-render: the only bytes that change are the
addressed item's `- [ ]` marker, which becomes `- [x]`, and the optional done
marker. When that marker carries its own terminal punctuation, the title's
punctuation is kept and the marker's is dropped where the title has
punctuation; where it has none, the marker keeps its own, as described below.
Title text and wrapping, continuation lines, nested bullets, `Requires`
references, and every number in the document are otherwise preserved
byte-for-byte, and nothing is renumbered. The default mode prints the patched
roadmap to standard output; `--in-place` rewrites the target.

A done marker is appended to the end of the item's title, after any wrapped
title lines and before its nested bullets. Terminal punctuation stays terminal:
`--suffix "— done"` turns `1.1.1. Finish the scope.` into
`1.1.1. Finish the scope — done.`, not `1.1.1. Finish the scope. — done`.
Terminal punctuation written as a character reference counts as the punctuation
it renders as, so `Finish&#46;` becomes `Finish — done&#46;`, not
`Finish&#46; — done`. Closing emphasis, strong, and strike markers stay after
the suffix, so `**Finish the scope.**` becomes `**Finish the scope — done.**`.
Literal constructs are the exception: the suffix follows a closing backtick or
a link, so `` `foo` `` becomes `` `foo` — done `` and `[foo](url)` becomes
`[foo](url) — done`, rather than changing the construct's content. A suffix
that carries its own terminal punctuation keeps the title's where the title has
one, dropping its own so the sentence still ends the way the author wrote it:
`--suffix "done."` still gives `1.1.1. Finish the scope done.`, while
`Is it ready?` gains `done?` rather than `done.`. When the title has no
terminal punctuation the suffix keeps its own, so `Finish` with
`--suffix "done."` becomes `Finish done.` A suffix that itself ends with inline
markers is placed after the title's closing markers instead, so the two spans
stay separate: with `--suffix "**done**"`, `**Finish the scope**` becomes
`**Finish the scope** **done**`. A title without closing markers keeps the
usual placement, so `Finish the scope.` becomes `Finish the scope **done**.`
with `--suffix "**done**"`. Two combinations have no placement that keeps both
the title's bytes and its terminal punctuation intact, so they fail with an
unsafe-edit error instead of rewriting the title: a marker-ending suffix on a
punctuated title that ends with closing markers, and a punctuated suffix whose
punctuation sits inside a link or code span. The suffix is inline title text,
so a leading `#` or list marker is inserted literally rather than being read as
block syntax. When the suffix would push the title's last line past 80 columns,
only the suffix words move onto continuation lines indented to the title's
content column; no existing title line is joined or split. If a line would end
with a literal backslash where the suffix wraps, whether that backslash ends
the title or a suffix word, the inserted break is preceded by one additional
backslash so the original character stays literal. A suffix that itself ends
with a literal backslash is paired the same way before the punctuation, closing
marker, or line ending that follows it; nothing follows at the very end of a
document, so no pairing is needed there. A line already at the column limit
cannot take the extra character, and completion then fails rather than changing
the title. For the same reason, a suffix word that cannot fit even on a fresh
continuation line is rejected rather than written past the limit. Provided the
title's existing wrapping already satisfies `make check-fmt`, completion keeps
the title formatter-stable: the inserted break follows the formatter's own
80-column reflow, so `make fmt` makes no further change and `make check-fmt`
still passes. The suffix is configured by `--suffix`,
`MAPSPLICE_CMDS_COMPLETE_SUFFIX`, or a `[cmds.complete]` table (see
[Complete `suffix` and `detail`](#complete-suffix-and-detail)); it is trimmed,
an empty value selects no marker, and a value containing a line break is
rejected.

Completing an item that is already `- [x]` changes nothing: no byte of the
title is rewritten and no done marker is added, even when one is configured and
the title does not carry it. In the default preview mode the unchanged roadmap
is still printed, so redirecting standard output to another file yields a
complete document rather than an empty one. Never redirect onto the target
itself: the shell truncates that file before `mapsplice` reads it, whatever the
command would print. Use `--in-place` for same-file updates; a no-op run exits
0 without touching the target. A suffix is therefore never added twice.

Library callers use `CommandKind::Complete { anchor, suffix, detail }`, where
`detail: Option<usize>` is the one-based unnumbered-detail selector. A
successful completion returns the patched document on `RunOutcome::stdout`, or
`RunOutcome::written_path` in place. Previewing an already-completed item
returns the unchanged document on `RunOutcome::stdout`; only an in-place no-op
returns a silent success. Because these are command-level calls, a phase or
step anchor fails with
`MapspliceError::Roadmap(RoadmapError::UnsupportedAnchorLevel)`, an absent
detail ordinal fails with
`MapspliceError::Roadmap(RoadmapError::DetailOutOfRange)`, and an edit that
cannot be proven safe fails with
`MapspliceError::Roadmap(RoadmapError::UnsafeCompletionEdit)`. A direct domain
API call returns the bare `RoadmapError` variant instead; see
[the command overview](#command-overview).

## Output modes

The default mode writes the updated roadmap to standard output:

```bash
mapsplice replace docs/roadmap.md 8 replacement.md > rewritten.md
```

Non-empty rendered roadmaps end in exactly one final newline. That newline is
LF even when the source used CRLF. Interior terminators follow the source for
items the edit preserves and are LF for items rendered canonically. A second
`mapsplice` render of conformant output does not add another final newline. A
replacement whose rendered content equals the target's is not emitted as a
render: preview uses the target's source bytes and in-place mode writes
nothing, so the original terminators, including a missing final newline,
survive.

Use in-place mode when the target should be rewritten directly:

```bash
mapsplice --in-place delete docs/roadmap.md 8
```

When `--in-place` is used, `mapsplice` rewrites the target and does not emit
the roadmap body on standard output.

If validation fails in `--in-place` mode, the target file is left unchanged and
no roadmap body is emitted on standard output.

## Configuration

Required inputs such as target paths, anchors, and fragment paths remain
command-line arguments. Configuration only supplies optional defaults for the
global `in_place` setting, the `insert` command's `after` setting, and the
`complete` command's `suffix` and `detail` settings.

Boolean configuration values use `true` or `false`.

Discovery in this guide is specified for Unix-like systems. For the `insert` and
`complete` settings, OrthoConfig's platform rules apply on Windows: v0.12.0
treats only `Path::is_absolute()` as complete, so a drive-less rooted `HOME`
such as `\users\alice` is skipped in favour of `USERPROFILE` or the platform
fallback, and a drive-relative path is skipped. The global `in_place` path is
read by `mapsplice` itself and does not use those home-directory rules.
`mapsplice` has no Windows CI and makes no Windows-specific discovery promise
beyond these upstream rules.

### Global `in_place`

`in_place` controls whether successful edits rewrite the target file directly.
It defaults to `false`, so `mapsplice` writes the updated roadmap to standard
output unless another source enables in-place mode.

Set the file default with a top-level TOML key:

```toml
in_place = true
```

On Unix-like systems, `mapsplice` searches these files for global defaults, in
increasing precedence order:

1. `$XDG_CONFIG_HOME/mapsplice/config.toml`, when `XDG_CONFIG_HOME` is set and
   is valid Unicode.
2. `./.mapsplice.toml` in the current working directory.

The environment variable is:

```bash
MAPSPLICE_IN_PLACE=true
```

Final precedence for `in_place` is:

1. `--in-place` or `-i`, which can only force `true`.
2. `MAPSPLICE_IN_PLACE`.
3. Local `./.mapsplice.toml`.
4. XDG `$XDG_CONFIG_HOME/mapsplice/config.toml`.
5. Default `false`.

There is no command-line flag that forces `in_place = false`; use
`MAPSPLICE_IN_PLACE=false` when a file default should be disabled for one
process.

### Insert `after`

`after` controls whether `mapsplice insert` places the fragment after the
anchor. It defaults to before-anchor insertion, matching
`mapsplice insert <target> <anchor> <file-to-insert>` without `--after`.

Set the file default under the insert command table:

```toml
[cmds.insert]
after = true
```

On Unix-like systems, `mapsplice` searches these files for `insert` defaults,
in increasing precedence order:

1. `~/.mapsplice.toml`.
2. `$XDG_CONFIG_HOME/mapsplice/config.toml`, when present.
3. `./.mapsplice.toml` in the current working directory.

The environment variable is:

```bash
MAPSPLICE_CMDS_INSERT_AFTER=true
```

Final precedence for `after` is:

1. `--after`.
2. `MAPSPLICE_CMDS_INSERT_AFTER`.
3. Local `./.mapsplice.toml`.
4. XDG `$XDG_CONFIG_HOME/mapsplice/config.toml`.
5. Home `~/.mapsplice.toml`.
6. Default before-anchor insertion.

The command-line flag can only force `after = true`. There is no command-line
flag that forces `after = false`; use `MAPSPLICE_CMDS_INSERT_AFTER=false` when
a file default should be disabled for one process.

### Complete `suffix` and `detail`

`suffix` is the text `mapsplice complete` appends to the completed item's
title. It defaults to no suffix, so completion only changes `[ ]` to `[x]`.

`detail` is the one-based ordinal of an unnumbered checkbox detail to complete
instead of the anchored item. It defaults to no detail selector, so `complete`
addresses the anchored item itself.

Set the file defaults under the complete command table:

```toml
[cmds.complete]
suffix = "— done"
detail = 1
```

`mapsplice` searches the same three files for `complete` defaults, in
increasing precedence order:

1. `~/.mapsplice.toml`.
2. `$XDG_CONFIG_HOME/mapsplice/config.toml`, when present.
3. `./.mapsplice.toml` in the current working directory.

The environment variables are:

```bash
MAPSPLICE_CMDS_COMPLETE_SUFFIX='— done'
MAPSPLICE_CMDS_COMPLETE_DETAIL=1
```

Final precedence for `suffix` is:

1. `--suffix <text>`.
2. `MAPSPLICE_CMDS_COMPLETE_SUFFIX`.
3. Local `./.mapsplice.toml`.
4. XDG `$XDG_CONFIG_HOME/mapsplice/config.toml`.
5. Home `~/.mapsplice.toml`.
6. Default no suffix.

`detail` uses the same chain, substituting `--detail <n>` and
`MAPSPLICE_CMDS_COMPLETE_DETAIL`, with a default of no detail selector. The
selector is validated when the command runs, so a configured zero or an ordinal
past the item's unnumbered details fails with the same typed error as a
command-line value.

A configured `detail` cannot be cleared from the command line: `--detail` takes
only a one-based ordinal, and `0` is rejected at run time. With
`[cmds.complete] detail = 1` (or `MAPSPLICE_CMDS_COMPLETE_DETAIL=1`) in effect,
`complete <target> <anchor>` addresses detail 1 rather than the anchored item.
To complete the anchored item itself, remove the `detail` selector from every
effective configuration source for that run; changing it to another ordinal
only selects a different detail.

The suffix is trimmed, and an empty suffix selects no marker. An explicitly
empty environment value therefore suppresses a file default rather than falling
back to it. A suffix containing a line break is rejected with a configuration
error, because the insertion happens inside one Markdown paragraph.

### Shared configuration files

The files read for `after` and `suffix` may name a parent with `extends`. A
relative parent path is resolved from the file that declares it, and the parent
is merged before the child, so the child overrides only the keys it restates. A
single chain may name at most 64 files, including the file `mapsplice` loads. A
deeper chain fails with a configuration error naming the limit rather than
being followed further.

The global `in_place` discovery reads only the named
`$XDG_CONFIG_HOME/mapsplice/config.toml` or `./.mapsplice.toml`; it does not
follow `extends`. See
[Share settings between files](ortho-config-users-guide.md#share-settings-between-files)
for the upstream rules.

## Validation rules and failure cases

`mapsplice` will fail fast when:

- the target roadmap does not follow the supported phase/step/task grammar
- a fragment starts at the wrong structural level for the requested anchor
- a structural list mixes numbered and ordinary items at step level or at a
  fragment root
- a checkbox item carries a malformed numeric prefix, or a valid anchor at the
  wrong structural level for its container
- a fragment repeats a structural anchor, or a document would produce two items
  with the same identity in one source
- a component below the phase is zero, or any component has a leading zero,
  is empty, is not decimal digits, or does not fit in `u32`
- phase zero is not the first phase, appears more than once, or a replacement
  changes which phase owns the zero origin
- a step appears before the first phase
- a task list appears without a containing step
- a `complete` anchor names a phase or step, which has no checkbox
- a `complete --detail` ordinal is zero or exceeds the item's unnumbered detail
  count
- unsupported heading structure appears inside the roadmap body
- canonical Markdown rendering encounters inline HTML or a reference-style
  link or image. Inline images with an explicit destination are supported
- a valid `Requires` dependency reference cannot be resolved to a roadmap item
  after a structural edit; `complete` does not validate dependencies

Warnings are non-fatal: an edit-time warning such as an anchorless `Requires`
clause is written to standard error while the edit still succeeds with exit
status 0 and normal output (see [Warnings](#warnings)).

This strictness is intentional. The tool is designed to produce predictable
roadmap edits, not to guess what a malformed document might have meant.

## Compatibility and migration

### Anchorless `Requires` warnings

Successful `append`, `insert`, `delete`, and `replace` runs now write a warning
to standard error for each `Requires` keyword with no recognizable anchor (see
[Warnings](#warnings)). Standard output, the rendered document, and the exit
status are unchanged, and `complete` and `export` do not warn. Scripts must use
the exit status to determine success or failure and must not treat any
standard-error text as failure. A warning line contains the `: warning:`
marker, with optional line and column coordinates before it, so scripts that
inspect warnings should match that marker or keep the two streams separate.
There is no suppression flag.

### Nested task-body `Requires` clauses

A `Requires` clause written as a bullet in a task's body is now recognized.
Previously only inline clauses and plain continuation clauses were scanned, so
a clause in a body bullet was silently ignored during renumbering and
dangling-dependency validation. Two faults followed from that silence, and both
are fixed:

- **Insertion could re-point a consumer.** Inserting before a prerequisite
  renumbered the consumer to the anchor the prerequisite vacated, so a clause
  that was never scanned kept its old text and the consumer ended up depending
  on whichever unrelated item inherited that number. A rewritten clause now
  names its prerequisite's own new anchor.
- **Deletion could produce a self-dependency.** Deleting a still-required
  prerequisite left the surviving consumer naming the anchor the deleted item
  used to hold, which now resolved to the consumer itself. In in-place mode
  that invalid result was written to disk.

**Upgrading may surface new failures.** An edit that would strand a surviving
consumer is now rejected with a dangling-dependency error *before* anything is
written, and in in-place mode the original file is left byte-identical. A
`delete` or `replace` that previously appeared to succeed while writing an
invalid roadmap will now fail instead. The failure is the correct outcome — the
roadmap it used to write did not satisfy its own `Requires` clauses — but a
script that ignored the exit status and relied on the write will need updating.

No other behaviour changes. Section references such as `§2.1`, version numbers,
ordered-list numbering, and fenced code examples keep their bytes.

### Parser recognition and identity rules

Structural recognition now reads the original source bytes. A checkbox item
whose source spells its prefix with a backslash escape or a character reference
is ordinary body text; previously the decoded text value could make it
structural. If you relied on escaped numbering to create a task or addendum,
write the prefix literally instead.

A step-level or fragment-root list that mixes numbered checklist items with
ordinary bullets is now rejected. Previously the decision depended on the first
item alone, so a list whose structural item came later could be preserved as
body and its numbering silently ignored. Keep structural items in a list of
their own, or make the whole list ordinary, and the document parses again. A
task's nested list still accepts the mixed body-bullet/addendum shape.

A checkbox item with a malformed numeric prefix, such as `01.2.3. Detail`, or
with a valid anchor at the wrong level for its container, is now rejected at
parse time. The export adapter already rejected these shapes at structural
boundaries, and the parser now fails closed there instead of preserving the
item as body; checkbox details inside task bodies remain a separate adapter
boundary recorded in the verification ledger.

Renumbering now rejects two items that claim the same old identity in one
source instead of letting the later mapping overwrite the earlier one. Library
callers that apply several edits to one in-memory document keep working: a
successful edit re-anchors every surviving identity to its current number, so
the next edit starts from the committed numbering. The identity rebase happens
only after the staged edit and its dependency rewrite succeed; a failed edit
leaves the input document unchanged.

The public `TaskEntry.body` field has been removed. Read the ordered body runs
through `TaskEntry::body_children()`; writing or reordering them still goes
through the model's own mutation methods.

## Contributing

Maintainer workflows and repository gates are documented in the
[contributing guide](contributing.md).

### Build standard

Development Make targets (`make test`, `make lint`, `make typecheck` and the
debug build) use the parallel `rustc` frontend (`-Zthreads=8`). On supported
Linux targets they use the repository's target-aware Clang wrappers with
`mold`. Install `clang` with your system package manager if needed, then run
`make install-build-tools` to install the pinned Rust components and, on
supported Linux hosts, `mold` and `ld.mold` 2.41.0. macOS keeps its platform
linker because the pinned linker is installed only on Linux. LLVM is the
default codegen backend. The release and Whitaker routes pin LLVM explicitly.
Development routes inherit `CARGO_PROFILE_DEV_CODEGEN_BACKEND` and
`CARGO_PROFILE_TEST_CODEGEN_BACKEND` from the environment, so unset them to
keep LLVM. See [ADR 001](adrs/adr-0001-rust-build-standard.md).

Pass additional Rust policy flags to Make through `RUST_FLAGS`. Make assigns
each recipe's `RUSTFLAGS` from that variable and the selected route flags; it
does not retain inherited `RUSTFLAGS`. It filters development-owned flags from
inherited `CARGO_ENCODED_RUSTFLAGS` before composing the selected route.
Coverage assigns its own flags and selects LLVM for instrumentation.
`make release` selects the LLVM release profile and omits the development
frontend and `mold` flags, so it uses the platform linker. A bare
`cargo build --release` uses discovered configuration unless an environment
flag source is assigned, for example `RUSTFLAGS="" cargo build --release`.

## Imported OrthoConfig guide index

The imported OrthoConfig migration guides keep their original
`users-guide.md#anchor` links. Those links resolve to this guide, so each
anchor below forwards to the matching section of the imported library guide.

### Use the generated message identifiers

[Open the imported section](ortho-config-users-guide.md#use-the-generated-message-identifiers).

### Export identifier artefacts for tooling

[Open the imported section](ortho-config-users-guide.md#export-identifier-artefacts-for-tooling).

### Switch a boolean off from the command line

[Open the imported section](ortho-config-users-guide.md#switch-a-boolean-off-from-the-command-line).

### Switch between named profiles

[Open the imported section](ortho-config-users-guide.md#switch-between-named-profiles).

### Declare how a command renders its output

[Open the imported section](ortho-config-users-guide.md#declare-how-a-command-renders-its-output).

### Collect bridge-cache metrics

[Open the imported section](ortho-config-users-guide.md#collect-bridge-cache-metrics).

### Run test subprocesses under a deadline

[Open the imported section](ortho-config-users-guide.md#run-test-subprocesses-under-a-deadline).

### Resolve discovery and merging without process state

[Open the imported section](ortho-config-users-guide.md#resolve-discovery-and-merging-without-process-state).

### Use one environment and inject the working directory

[Open the imported section](ortho-config-users-guide.md#use-one-environment-and-inject-the-working-directory).

### Merge nested environment variables

[Open the imported section](ortho-config-users-guide.md#merge-nested-environment-variables).

### Build the first layered CLI

[Open the imported section](ortho-config-users-guide.md#build-the-first-layered-cli).

### Recover from missing required values

[Open the imported section](ortho-config-users-guide.md#recover-from-missing-required-values).

### Report requirements inside nested types

[Open the imported section](ortho-config-users-guide.md#report-requirements-inside-nested-types).

### Give each subcommand its own settings

[Open the imported section](ortho-config-users-guide.md#give-each-subcommand-its-own-settings).

### Inject sources into a subcommand

[Open the imported section](ortho-config-users-guide.md#inject-sources-into-a-subcommand).

### Handle every `load_first` outcome

[Open the imported section](ortho-config-users-guide.md#handle-every-load_first-outcome).

### Test discovery without changing the process environment

[Open the imported section](ortho-config-users-guide.md#test-discovery-without-changing-the-process-environment).

### Keep profile values out of generated documentation

[Open the imported section](ortho-config-users-guide.md#keep-profile-values-out-of-generated-documentation).

### Choose locales

[Open the imported section](ortho-config-users-guide.md#choose-locales).

### Give one environment field its own value parser

[Open the imported section](ortho-config-users-guide.md#give-one-environment-field-its-own-value-parser).

### Declare structured output and exit classes

[Open the imported section](ortho-config-users-guide.md#declare-structured-output-and-exit-classes).

### Validate skill manifests against commands

[Open the imported section](ortho-config-users-guide.md#validate-skill-manifests-against-commands).

### Derive-based template

[Open the imported section](ortho-config-users-guide.md#derive-based-template).

### Remove Unicode isolation marks from localized output

[Open the imported section](ortho-config-users-guide.md#remove-unicode-isolation-marks-from-localized-output).

### Agent-native policy checking

[Open the imported section](ortho-config-users-guide.md#agent-native-policy-checking).

### Cargo external-subcommand entry points

[Open the imported section](ortho-config-users-guide.md#cargo-external-subcommand-entry-points).

### Choose the file-discovery source

[Open the imported section](ortho-config-users-guide.md#choose-the-file-discovery-source).

### Control which configuration files become layers

[Open the imported section](ortho-config-users-guide.md#control-which-configuration-files-become-layers).

### Declare behaviour metadata for agents

[Open the imported section](ortho-config-users-guide.md#declare-behaviour-metadata-for-agents).
