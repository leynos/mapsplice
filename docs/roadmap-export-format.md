# Roadmap JSON export format

An optional phase `0` may precede phase `1`, and must be the unique first
phase. Its descendants and dependency references use ordinary anchors such as
`0.1.2` and `0.1.2.1`. Every number and `requires` entry is a dotted string, so
phase zero exports as `"0"`, its step as `"0.1"`, and its task as `"0.1.2"`.
Steps, tasks and sub-tasks start at one. Leading zeros remain invalid.

Structural edits retain the numbering origin: phases are numbered from zero
when the first phase is zero and from one otherwise. Replacing phase zero
requires a fragment beginning with phase zero, and replacing another phase
cannot introduce phase zero. Inserting before phase zero is an error; inserting
a phase-zero fragment before the first positive phase establishes the origin.
Deleting phase zero leaves the first remaining phase numbered one.

`mapsplice export --format json ROADMAP.md` derives this document from the
canonical Markdown roadmap. The export is a view of the parsed roadmap, not a
second source of truth. `mapsplice export --check EXPORT.json ROADMAP.md`
checks that a committed view is current.

## Versioning

The root `format_version` is `5`. Consumers should check this value before
reading other fields. Any change to the JSON shape or to the meaning of an
existing field requires incrementing `FORMAT_VERSION` and updating this
document. The exporter emits pretty JSON with two-space indentation, fixed
field order, and one final newline.

Version 5 adds the `design_document_requires` array to phase, step, task, and
detail objects, recording dependencies on external design documents such as
RFCs and ADRs. The array is always present and is empty when no external
reference appears. Version 4 added the `external_requires` array to task
objects, recording project-qualified roadmap prerequisites; that array is
distinct from `design_document_requires` and records a different concept.

The version 4 task-level `external_requires` field accepts a direct task bullet
such as `Depends on Tools 6.1, 7.1.1 through 7.2.2 and 8.1.` contributes three
ordered selectors. `project` is an ASCII alias beginning with a letter and
continuing with letters, digits, hyphens or underscores. Each selector also
contains the first anchor in `start` and an inclusive `end` (null for a single
anchor). A mixed clause such as `Requires 1.1.1 and depends on Tools 6.1.`
keeps only `1.1.1` local. The exporter retains external prose. Consumers bind
aliases to repositories and resolve ranges against the selected revision.
Mapsplice performs no network reads. Local rewrites leave external numbers,
archive work citations and RFC or ADR identifiers alone.

Only a complete project-qualified clause is exported. After `Depends on`, a
candidate project name followed by a digit-leading first selector starts that
clause. Ordinary prose such as `Depends on the migration in phase 2.` and an
unqualified numeric phrase such as `Depends on 9.1.` contribute no external
selector. Once a clause starts, an invalid alias or selector fails export with
a diagnostic at the owning task. For example, malformed aliases such as
`2-ortho` and selectors such as `Tools 10.x` are errors rather than silently
omitted prerequisites. During local renumbering, the recognized external
selector list and archive-work citation are preserved as non-local spans.
Scanning resumes after those spans, so a later local anchor in the same
sentence remains eligible for rewriting.

A full stop followed by whitespace ends a complete external selector list. For
example, `Depends on Tools 2.1. It must land first.` exports `Tools 2.1` and
keeps both sentences in the task entry. An invalid first member such as
`Tools 10.x.` and a missing range endpoint still fail export.

A prose introduction ending in a colon immediately before a reference list can
supply its label, including a multi-sentence introduction.

Version 3 adds the `table` field to every entry and exports GFM tables in phase
and step content. A table is one entry whose `table` object carries `header` and
`rows`, and every other entry declares `table: null`. Version 2 exported plain
text literally, so the backslash escapes that exist only to keep a rewritten
roadmap reparsable no longer appeared in exported values. Version 1 escaped
them, so a value such as `Cost (estimate)` arrived as `Cost \(estimate\)`. No
field other than `table` was added, removed or renamed.

A build at the current version reports a committed export from an earlier
version as drift naming the version change when its fields still decode against
the current schema; when decoding fails, the command instead reports an invalid
committed export that names the unsupported version. A version-4 export that
contains items lacks the new `design_document_requires` array and so takes the
invalid-export path, while a document with no items still decodes and takes the
drift path.

## Root and item fields

All arrays retain Markdown source order. Numbers are dotted strings. Checkbox
states are `open` or `done`. Fields are always present, including fields whose
value is `null` or an empty array.

| Object | Fields                                                                                                        |
| ------ | ------------------------------------------------------------------------------------------------------------- |
| Root   | `format_version`, `phases`                                                                                    |
| Phase  | `number`, `title`, `entries`, `requires`, `design_document_requires`, `steps`, `trailing`                     |
| Step   | `number`, `title`, `question`, `entries`, `requires`, `design_document_requires`, `tasks`, `trailing`         |
| Task   | `number`, `title`, `state`, `requires`, `external_requires`, `design_document_requires`, `entries`, `details` |
| Detail | `number`, `title`, `state`, `requires`, `design_document_requires`, `entries`, `details`                      |
| Entry  | `key`, `value`, `entries`, `table`                                                                            |
| Table  | `header`, `rows`                                                                                              |

`question` is the first unlabelled step paragraph, or `null` when there is no
such paragraph. A detail's `number` is its dotted structural sub-task number;
an unnumbered checkbox detail uses `null`. An entry's `key` is a detected
label, or `null` for unlabelled content. `entries` and `details` are ordered
arrays and may be empty.

Phase `entries` represent content before the first step. Phase `trailing`
represents content after the last step. Step `entries` represent content before
its task list other than the question, and step `trailing` represents content
after the task list. Task and detail entries represent their own paragraphs and
non-checkbox bullets. Numbered addendum sub-tasks and nested checkbox bullets
appear in `details` in source order.

## Tables

A GFM table in phase or step content, before or after the task list, exports as
one entry. Its `key` is `null`, its `value` is empty, and its `table` object
holds the rendered cells:

- `header` lists the header cell values in column order.
- `rows` lists body rows, each an array of cell values in column order. The
  exporter normalizes every body row to the header width, so each row has one
  value per header column: a short row is padded with empty strings and cells
  beyond the header width are dropped.

Cells are rendered by the same inline rules as paragraph text, so `**bold**` and
`` `code` `` keep their Markdown delimiters and plain text stays literal.
Whitespace collapses exactly as it does in a `value`. A table contributes no
dependency of its own beyond the anchors its cells contain, which are scanned
like any other content.

A table inside a task body or checkbox detail is unsupported. The exporter
rejects it with a located diagnostic that says so and suggests expressing the
rows as a list, because a list is the supported way to record structured detail
inside a task.

## Text and labels

Text is rendered from supported inline Markdown nodes, preserving code spans,
emphasis and links. Plain text is emitted literally: the backslash escapes
needed to keep a rewritten roadmap reparsable do not appear in the JSON, so `(`,
`_`, `#` and similar characters keep the meaning they have in the source.
Supported formatting nodes still carry their Markdown delimiters, for example
`**bold**` and `` `code` ``. Whitespace runs, including CRLF line endings and
Markdown hard breaks, collapse to one ASCII space; leading and trailing
whitespace is removed. A whitespace change therefore creates no semantic export
drift when it normalizes to the same value, such as reflowing a line or adding
a second space between words. Inserting or removing whitespace between words
changes the exported value, so `AlphaBeta` and `Alpha Beta` are different
exports and the check reports drift. Formatting changes likewise report drift
only when they change the exported value: removing the emphasis from `**bold**`
exports `bold` and the check reports drift. Source formatting that renders
identically is invisible to the check, so `**bold**` and escaped literal
`\*\*bold\*\*` both export as `**bold**`.

Links export as inline links whatever syntax expressed them. A full reference
(`[text][label]`), a collapsed reference (`[text][]`) and a shortcut reference
(`[label]`) each resolve against the document's link reference definitions and
export as `[text](destination)`, with the definition's title when it has one.
The exported value therefore depends on the link's destination, not its syntax:
moving a link between inline and reference form with the same destination
produces no semantic drift. If a label is defined more than once, the first
definition in source order wins, as in CommonMark.

Link reference definitions are excluded from the JSON, exactly as the
document's preamble is, so a definition never contributes an entry or a value.
A reference the parser leaves unresolved is literal text in CommonMark; the
exporter never sees it as a link. Should an unresolved reference ever reach the
adapter, export fails with a source location rather than exporting the label as
content. A definition that is the only child of a nested bullet is removed with
its bullet: a bullet holding nothing but `[note]: docs/note.md` would otherwise
leave an empty item that the strict block grammar cannot represent, even though
the definition itself contributes no value. Only structure that resolution
empties is removed; a bullet that was already empty in the source still fails
the strict block check with a source location.

A leading label is a short phrase of ASCII letters, spaces or hyphens ending in
`:`, or a leading strong-emphasis node containing such a phrase and colon.
Label whitespace is normalized before the label is recognized and stored, so a
label split across a soft or hard line break, or padded with repeated spaces or
tabs, exports identically to its single-line form. The label becomes `key`; the
remaining paragraph text becomes `value`. A following bullet list belongs to an
empty labelled entry, for example `See:`. The document preamble and source file
path are intentionally excluded.

## Dependencies

Each item's `requires` array contains dotted roadmap-anchor strings found in
that item's title and own content. It preserves every anchor level accepted by
the existing `Requires` rewriter, including phases, steps, tasks and structural
sub-tasks. A requirement belongs to the nearest numbered task, structural
sub-task or checkbox detail that contains it. Dependencies are deduplicated in
first-occurrence order. Nested checkbox content belongs to its detail and is
omitted from the parent item's dependency scan.

The exporter uses the same `Requires` candidate scanner as the Markdown
rewriter. It recognizes hard-wrapped clauses, excludes inline and block code,
HTML, link destinations and section references beginning with `§`, and keeps
semicolon and non-numeric period clause boundaries. A malformed anchor-like
token or unresolved roadmap reference is an error with a source line and
column. Nested `Requires` bullets are handled by the same traversal as other
task-body content. A dependency bullet contributes no entry of its own, but its
supported child blocks are exported as entries and unsupported nesting is
rejected with a source location, so no content is silently discarded.

A clause ends at its last recognized token, so prose after that point is
ordinary content and is exported as an entry. For example,
`Requires 1.1.1. Success: keep this.` retains a `Success` entry. Text between
the keyword and the final token remains part of the clause, matching the shared
rewriter's scanner.

### External design documents

A `Requires` clause may also name an external design document, such as an RFC
or an architectural decision record (ADR). An external reference is a document
type, `RFC` or `ADR`, followed by its number. The type match is case-sensitive.
The number follows a hyphen or whitespace and may be zero-padded, so `RFC-0002`
(preferred), `RFC 0002`, `ADR-003`, and `ADR 007` are all accepted; whitespace
may be followed by a hyphen, as in `RFC -0002`, which normalizes to `RFC-0002`.
One or more internal references may follow the number, naming a gate, decision
or section: ASCII letters followed by digits, with or without a hyphen (`G1` or
`G-2`). References are separated by whitespace or a comma, as in
`RFC 0002 G1, G-2`. A document type always begins its own external reference, so
`RFC 0002 G1, ADR 003 H2` names two documents; `ADR 003` is not read as a
reference of the first. A document number or internal reference must be
complete: a dotted citation such as `RFC 1.1.3` is not read as document
`RFC-1`, and `G1.2` is not read as reference `G1`; their text stays prose. When
a document reference and a hyphen-prefixed word meet in one clause, such as
`RFC-0002,task-2.1.1`, documentary context takes precedence: a
letters-then-hyphen prefix followed by dotted digits is treated as documentary
prose when connected to the document only by whitespace, commas, or `and`. An
intervening word such as `the` ends that context, so in
`RFC-0002 and the task-2.1.1` the base anchor scanner sees `2.1.1`. Outside a
document context, `task-2.1.1` keeps the base scanning behaviour and `2.1.1` is
an anchor candidate. Leading punctuation before a document cue does not hide
it, so `(RFC-0002 G-2.1.1)` protects the dotted suffix just as the
unparenthesized form does, and parenthesized dotted citations such as
`(RFC 1.1.3)`, `(ADR-1.1.4)`, `(RFC -1.1.3)`, and `(ADR -1.1.4)` also stay
prose. A trailing comma after the document word ends the cue, so in
`Requires RFC, 2.1.1.` the `2.1.1` remains an anchor and `Requires RFC, 007.`
still fails validation. A document written after a section sigil, such as
`Requires §RFC-0002`, is a section pointer rather than a dependency and
contributes no entry.

External references may appear anywhere in the clause, before, between, or
after roadmap anchors, with prose around them.
`Requires 14.1.3 and the scope/origin foundation from RFC 0002` records anchor
`14.1.3` and the document `RFC-0002`. An external reference belongs to the same
item as the clause that names it and is recorded in that item's
`design_document_requires` array.

Within a document reference, an internal label such as `Requires-1` does not
start a clause, even when a comma immediately separates it from the next anchor
or document. Outside a document reference, `Requires-1` retains the ordinary
keyword boundary and can trigger an anchorless warning. A project alias takes
precedence in a project-qualified prerequisite. For example,
`Requires Depends on RFC-0002 99.1.` names project `RFC-0002` and selector
`99.1` in `external_requires`.

Each element of `design_document_requires` is an object with a `document`
string and a `refs` array of strings. The document is normalized to the
hyphenated form while keeping the source's zero padding, so both `RFC 0002` and
`RFC-0002` export as `RFC-0002`. Internal references are echoed exactly as
written. Only identical `(document, refs)` pairs are deduplicated, in
first-occurrence order: two mentions of one document with distinct reference
lists, such as `RFC-0002 G1` and `RFC-0002 G2`, stay separate entries so their
grouping survives. External references never resolve against the roadmap and
are never renumbered.

An internal reference range such as `H4-H5`, `H4–H5`, `G1-3`, or `G1–3` is
rejected with a source location, because guessing which references it means
would be unsafe. Name each reference separately instead.

## Footnotes

A GitHub-flavoured Markdown footnote reference (`[^1]`) is citation text, not
structure. The exporter keeps the marker visible in the field that carries it,
so a consumer can tell that a citation exists and can match it against the
source roadmap. For example, `- [ ] 1.1.1. Task.[^1]` exports
`"title": "Task.[^1]"`, and a cited paragraph exports the marker inside its
`value`. A reference is never renumbered or resolved, so it does not appear in
`requires`. A marker written inside a dependency clause stays visible in the
entry that carries the clause's remaining prose:
`Requires 1.1.1.[^note] See source.` yields the `1.1.1` dependency and keeps
`[^note] See source.` in the containing text field, so the citation is not
consumed with the clause. Whitespace runs inside a decoded citation marker
collapse to one space in both clauses and prose.

References are accepted wherever inline text is: phase and step titles and
prose, task titles and bodies, entries, and checkbox details. A definition block
(`[^1]: Background reference.`) is accepted wherever it appears, including
after the last phase, and contributes no export value. Definitions are excluded
from entry mapping, so one can never become an unlabelled step question, and
from both export and rewrite dependency scanning, so citation prose cannot
alter a `requires` array or raise a dangling-anchor error. Their Markdown stays
in the roadmap document. Rewriting commands preserve unchanged definition
source spans byte for byte, including definitions nested inside changed blocks.
Split or pruned definitions retain surviving source lines when available,
adjusting container indentation when promoted. Missing spans use canonical
rendering. Raw reference-style image syntax in surviving definition source is
preserved. See the
[users' guide](users-guide.md#the-roadmap-shape-mapsplice-expects).

Definitions are not exported as a root-level `footnotes` map. Version 3 kept
the existing field set, so adding a definition catalogue would be an additive
shape change requiring a `format_version` bump. A consumer that needs a
definition's cited text must retain the roadmap source path itself, because the
export omits both that path and the definition bodies. This is a recorded
design choice rather than a limitation of the parser: the export renders from
the same `FootnoteDefinition` nodes a future version would serialize.

## Strictness

The exporter rejects unsupported or malformed structures instead of omitting
them. Link reference definitions are excluded rather than rejected: they are
structural metadata that is resolved and then dropped, like the preamble, not
content the exporter must represent. Otherwise, it requires checkboxes on tasks
and details. Task bodies accept paragraphs and unordered bullets, including
numbered structural sub-tasks and checkbox details. Code blocks, HTML, block
quotes, ordered lists, unsupported inline nodes, and malformed numbered
checkbox prefixes fail with a source location, except that a comment-only HTML
block is skipped as described below. A numbered checkbox nested beneath a
checkbox detail has no anchor in the four-level grammar, because only a task
owns addendum sub-tasks, so the parser rejects it with a source location. Phase
and step lists are accepted only beneath an empty labelled paragraph. Phase and
step content also accepts GFM tables, which export as structured entries. A
table inside a task body or checkbox detail fails with a source location that
suggests a list instead. The preamble is parsed for Markdown validity but is
not included in the JSON document; a preamble table is accepted for Markdown
validity but contributes no JSON value, matching the rest of the excluded
preamble.

A bold `Requires` keyword at the start of a paragraph is rejected with a source
location. After a plain opening clause, a complete later clause such as
`**Requires ADR-0003.**` can be collected within its own text run. A thematic
break is accepted in phase and step content, task bodies, nested entries and
checkbox details, but contributes no JSON value. A footnote definition is
likewise accepted in every one of those positions and contributes no JSON value.

An HTML block that consists only of comments is also accepted in those places
and contributes no JSON value. Roadmaps use such comments for tooling
directives, such as `<!-- markdownlint-disable-next-line MD013 -->` before a
link that cannot be wrapped, or section markers such as `<!-- roadmap:end -->`.
The block is skipped only when every non-whitespace byte belongs to a complete
comment: one comment, several adjacent comments, or a multi-line comment. HTML
that renders content, such as `<div>`, and a comment mixed with markup both
keep failing with a source location, so no rendered content is silently
dropped. The rewriting commands continue to preserve every comment byte for
byte. This skip applies to this exporter only; the shared parser, dependency
scanner and renderer are unchanged.

## Example

```json
{
  "format_version": 5,
  "phases": [
    {
      "number": "1",
      "title": "Planning",
      "entries": [
        {
          "key": "Idea",
          "value": "Keep Markdown canonical.",
          "entries": [],
          "table": null
        },
        {
          "key": null,
          "value": "",
          "entries": [],
          "table": {
            "header": [
              "Item",
              "Note"
            ],
            "rows": [
              [
                "A",
                "B"
              ]
            ]
          }
        }
      ],
      "requires": [],
      "design_document_requires": [],
      "steps": [
        {
          "number": "1.1",
          "title": "Export the roadmap",
          "question": "Can downstream tools read the roadmap?",
          "entries": [],
          "requires": [],
          "design_document_requires": [],
          "tasks": [
            {
              "number": "1.1.1",
              "title": "Add deterministic JSON output",
              "state": "open",
              "requires": [],
              "external_requires": [],
              "design_document_requires": [],
              "entries": [],
              "details": [
                {
                  "number": null,
                  "title": "Compare committed output",
                  "state": "open",
                  "requires": [],
                  "design_document_requires": [],
                  "entries": [],
                  "details": []
                }
              ]
            }
          ],
          "trailing": []
        }
      ],
      "trailing": []
    }
  ]
}
```
