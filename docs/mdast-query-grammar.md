# `mdast-query` grammar feasibility

This appendix records the bounded feasibility decision for sharing a
`macro_rules!` definition between an embedded selector and a runtime selector
parser. It supports the design in
[`execplan-status-design.md`](execplan-status-design.md). The first milestone
status consumer does not depend on a textual query language.

## Decision

Defer the shared-macro experiment. Start with a typed Rust builder and a small
read-only evaluator over the pinned `markdown` 1.0.0 mdast. Keep the evaluator
and selector types usable by the ExecPlan status reader. Add a textual grammar
only when a second real consumer needs it. If that need appears, first build a
standalone parity witness for a deliberately restricted grammar. Do not make
macro expansion part of runtime query execution.

The requested single-source property is possible only for a constrained grammar
with a generator or checked-in generated artefact. A general `macro_rules!`
definition is not a suitable runtime grammar specification. Macro matching
includes arm priority, fragment opacity and edition-sensitive rules.
Reimplementing all those semantics in a runtime parser would couple the
consumer to Rust macro matching. Using a real macro expander at runtime would
bring a compiler-oriented dependency and execution surface into a small
read-only library.

## What token streams preserve

`proc_macro2::TokenStream`[^1] exposes Rust token trees. Delimiters preserve
nested groups, literals remain literal tokens, and punctuation carries
jointness. For a future witness, use `TokenStream::from_str` at runtime. Reject
lexical errors and unmatched delimiters before matching. Use the same group
kinds inside both forms. Only the outer macro invocation delimiter is
immaterial. Treat ordinary comments and whitespace as trivia except where they
break joint punctuation. Reject attributes including desugared doc comments.
Require a joint first punctuation for `>>`. The spelling `> >` differs. A Rust
line comment swallows the rest of `section("Progress") // list_item`. No
matcher can recover an XPath axis or significant CSS spacing from this stream.
Restrict names to enumerated ASCII keywords despite Rust's Unicode identifiers.
Allow Unicode in unsuffixed cooked string literals decoded by one shared string
decoder, including Rust escapes. Reject raw strings, byte strings, suffixes and
other literal forms.

Report the offending token index and group path and retain original source for
excerpts. Enable span locations for runtime ranges where available and test
multibyte offsets. Fall back to the whole input for a locationless lexical
error. Compiler spans and runtime byte ranges need not coincide.

## Why arbitrary macro definitions do not define a runtime grammar

The Rust Reference[^2] supplies a concrete counterexample to lowering a matcher
as ordinary repetition followed by a required terminal.

```rust
macro_rules! select {
    ($($prefix:ident)* $node:ident) => { stringify!($node) };
}

fn main() {
    let _ = select!(list_item);
}
```

A grammar parser with backtracking can take zero prefixes and accept the single
identifier as the node. Rust rejects this invocation at `list_item` with local
ambiguity because both fragments can consume it without lookahead. This blocks
general grammar equivalence even with identical input tokens. Separately,
`(list_item)` and `($name:ident)` overlap. Rust selects the first matching arm
and a transcription error does not retry the second. Opaque forwarded fragments
and recursive helper calls further couple recognition to expansion. For example,
`expr` changed in edition 2024 and cannot be followed freely by selector
punctuation such as `>`.

`macro_railroad::parser::parse`[^3] parses raw macro-definition text and
exposes types for macro rules, matchers, fragments, repetitions and separators.
This can support inspection or diagram generation. It is not a Rust macro
matcher, and its public API does not provide compiler-equivalent arm matching
plus transcription. The `ra_ap_mbe::DeclarativeMacro`[^4] API parses
macro-by-example definitions from rust-analyzer token trees with an edition
callback. Its AST fields are private. Expansion requires a rust-analyzer
`Database`, spans, a call style and call site, and returns an expanded subtree
plus matched arm index. That API is a reference for macro semantics, not a
practical standalone runtime parser dependency.

In `macro_railroad` 0.3.0[^5], `Rule.matcher` exposes a vector with explicit
group, repetition, fragment and terminal variants. `Rule.expansion` is a token
stream. Validate it separately. The manifest requires Rust 1.88, `syn` 3,
`proc-macro2` and `railroad`. `ra_ap_mbe` 0.0.374[^6] requires Rust 1.98, Salsa
and a matched set of exact rust-analyzer releases. Its `parse_macro_rules`,
`err` and `num_rules` support investigation, but `expand` provides neither a
public matcher tree nor a simple capture map. Both minimum versions predate the
project's December 2026 nightly. Neither package has been qualified here. Keep
expansion machinery out of the binary.

## Small witness if a textual grammar is later justified

A feasible restricted definition has arms shaped like the following. The last
argument is a boolean keyword validated by the shared constructor.

```text
(section($s:literal) >> list_item[checked = $b:ident]) => { lower!(desc, $s, $b) };
(section($s:literal) > list) => { lower!(child, $s) };
```

At build time parse only a checked-in, edition-pinned definition. Accept
literal terminals, balanced nested groups and single-token `ident` and
`literal` captures with the lexical checks above. Require disjoint alternatives
after token grouping. Preserve source order. Reject all optional, repeated and
separated patterns initially, including trailing commas. Reject all other
fragments, recursive calls, invalid follow sets and overlapping arms at the
definition span with the rule number and reason. Compile the original
definition with Rust as an additional validity check.

Permit only a fixed action tag and ordered captures in the `lower!` template.
Check arity and types. Generate deterministic match tables from the matcher and
action descriptors from the template. The embedded helper passes token
spellings to the same fallible constructor as the runtime table. For static
rejection of invalid capture values, generate a compile-time validator from
that constructor or use a trusted build-only procedural front end. Ordinary
macro matching alone accepts `checked = maybe`. Compare constructor failure as
rejection, separate from compile failure. Never execute transcribers,
procedural macros or Rust from runtime input. Only the built-in typed evaluator
sees a successful query. Regenerate twice in clean directories and compare
bytes, with no machine paths or timestamps.

On [the Building fixture](examples/execplan-status/building.md) use the direct
Progress policy. Expect the normalized tuple
`(Section("Progress"), Descendant, ListItem, Checked(true))` to select lines 7,
8, 10 and 12, including approval. The child list arm selects the list at line
7. Domain filtering happens later. The escaped spelling `"Pro\x67ress"` must
agree. Reject a trailing comma, appended identifier, wrong bracket or unknown
boolean. Test the ambiguous definition above at grammar compilation separately
from invalid invocations.

The parity corpus should include positive and negative node, section, traversal
and predicate selectors. Add nesting, separators, escaped literals, trailing
tokens, unbalanced groups, comments, Unicode identifiers, unsupported
fragments, overlapping arms and ambiguous repetitions. For every accepted
selector, compare normalized typed trees and evaluator results from the macro
and runtime forms against one real mdast fixture. `trybuild` should cover
compile-pass and compile-fail macro inputs. Golden tests should pin normalized
trees and stable diagnostics. `proptest` should generate valid selectors from
an independent typed generator, serialize them, and compare both front ends. It
should also generate invalid mutations such as removed delimiters, unsupported
attributes and appended tokens, checking rejection agreement.

The property oracle must not be generated from the grammar implementation under
test. Otherwise a shared defect could make the front ends agree incorrectly.
Cap source at 4 KiB before lexing, then cap tokens at 512, group depth at 16
and visits at 65,536. Exercise lexer failure separately since post-lexing
limits cannot protect it. Benchmark short valid selectors and adversarial
deeply nested or long invalid selectors only if parser performance is a
decision factor. Compare equivalent selector sets and include parse plus
evaluation costs. JSON parser benchmarks do not answer this question.

Verus could model a bounded token-tree subset, a separately specified
recognizer and a lowering function. Candidate obligations include that each
accepted token sequence lowers to exactly one well-formed typed query, and that
evaluation respects ordered traversal and visibility policy. It would not prove
Rust lexing, proc-macro span fidelity, the compiler's macro matcher, or that
generated parser code matches an arbitrary `macro_rules!` definition. Those
remain trusted boundaries. Negative controls should mutate a matcher or
lowering rule and show that the correspondence check fails. Any production
proof must be linked to the executable recognizer and evaluator through the
existing verification ledger; it must not claim verification of Markdown
parsing.

## Alternatives and costs

| Option                         | Grammar ownership                             | Main trade-off                                                                                                                                     |
| ------------------------------ | --------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| Typed Rust builder             | Rust type/API surface                         | No runtime string grammar and no additional dependencies.                                                                                          |
| `peg`[^7]                      | One PEG grammar can produce a runtime parser  | Straightforward recognition and diagnostics, but a macro front end would be a second grammar unless shared.                                        |
| `chumsky`[^8] with `logos`[^9] | Runtime parser plus separate lexer            | Composable parser and lexer; neither makes a Rust macro grammar single-sourced.                                                                    |
| `syn::parse`[^10]              | Rust syntax/token parsing                     | Useful for parsing Rust-shaped embedded syntax; it does not expose a `macro_rules!` definition as a standalone runtime grammar.                    |
| `unsynn`[^11] or `parsel`[^12] | Rust token syntax via parser abstractions     | Can reduce token parser boilerplate; both front ends can call the same token parser after runtime tokenization.                                    |
| `macro_railroad` matcher AST   | Parses macro definition text                  | Exposes matcher structure for inspection; does not provide compiler-equivalent matching or semantic actions.                                       |
| `ra_ap_mbe`                    | rust-analyzer macro-by-example implementation | Closest semantic reference, with rust-analyzer database, token, edition and span dependencies that are disproportionate for runtime query parsing. |

`logos` supplies tokenization, not grammar recognition, so it only makes sense
as part of a complete parser option. `indextree`[^13] and `ego_tree`[^14]
provide tree-storage and traversal APIs, not a query grammar. They are useful
comparisons for representation and ordered traversal, while the `markdown`
crate already supplies the input AST for this design.

A procedural front end and runtime caller can share one ordinary parser crate
using `syn`, `unsynn` or `parsel`. A PEG or bare `chumsky` parser can likewise
serve both if both receive equivalent input, for example a string literal
payload. Reprinting token streams loses trivia. Logos plus Chumsky adds token
definitions and a second diagnostic boundary. These approaches share a parser
but do not derive it from a declarative matcher.

For a new heading-depth predicate the builder adds one typed operation and
tests. A shared parser adds one production and checked conversion. Logos may
also need a numeric token. The restricted generator additionally needs a
permitted action, regeneration and both parity suites. Independent macro and
runtime grammars require two edits and can silently diverge. Prefer the builder
on this maintenance evidence. It adds no parser or build dependency. No speed
advantage is assumed. Before adoption compare locked normal and build
dependency trees, minimum supported Rust version (MSRV), clean build and
one-production incremental timings on the pinned toolchain with cache state
recorded. Warm compile fixtures offline before timed tests.

[^1]: [`proc_macro2::TokenStream`](https://docs.rs/proc-macro2/latest/proc_macro2/struct.TokenStream.html)

[^2]: [Rust Reference](https://doc.rust-lang.org/reference/macros-by-example.html)

[^3]: [`macro_railroad::parser`](https://docs.rs/macro_railroad/latest/macro_railroad/parser/)

[^4]: [`ra_ap_mbe::DeclarativeMacro`](https://docs.rs/ra_ap_mbe/latest/ra_ap_mbe/struct.DeclarativeMacro.html)

[^5]: [macro_railroad 0.3.0](https://docs.rs/crate/macro_railroad/0.3.0/source/Cargo.toml)

[^6]: [ra_ap_mbe 0.0.374](https://docs.rs/crate/ra_ap_mbe/0.0.374/source/Cargo.toml)

[^7]: [`peg`](https://docs.rs/peg/)

[^8]: [`chumsky`](https://docs.rs/chumsky/)

[^9]: [`logos`](https://docs.rs/logos/)

[^10]: [`syn::parse`](https://docs.rs/syn/latest/syn/parse/)

[^11]: [`unsynn`](https://docs.rs/unsynn/)

[^12]: [`parsel`](https://docs.rs/parsel/)

[^13]: [`indextree`](https://docs.rs/indextree/)

[^14]: [`ego-tree`](https://docs.rs/ego-tree/)
