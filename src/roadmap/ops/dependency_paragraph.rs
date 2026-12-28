//! Classify a paragraph as a `Requires` clause, prose, or ordinary content.
//!
//! The roadmap domain decides, for every paragraph that follows a task or
//! step, whether it is a dependency clause (and so contributes no prose),
//! ordinary content, or a clause followed by prose that must still be exported.
//! Keeping that decision here separates it from collection and validation
//! work in the domain collector, so each module keeps a single responsibility.

use markdown::mdast::Node;

use super::{
    dependency_projection::ScanMask,
    dependency_text::{DEPENDENCY_KEYWORD, DependencyText},
};
use crate::roadmap::{error::RoadmapResult, render::inline::render_text};

/// How a paragraph relates to a `Requires` dependency clause.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum RequiresParagraph {
    /// The paragraph is ordinary content.
    Content,
    /// The paragraph contains only a dependency clause.
    ClauseOnly,
    /// The paragraph contains a dependency clause followed by prose.
    ClauseWithProse(String),
}

/// Classify a paragraph's dependency clause and any prose that follows it.
///
/// The clause ends at its last recognized token, so prose after that point is
/// ordinary content. Without this split, a paragraph such as
/// `Requires 1.1.1. Success: keep this.` would silently lose its `Success`
/// entry. Text between the keyword and the final token remains part of the
/// clause, matching the shared rewriter's scanner.
///
/// Production code reads the full [`classify_with_provenance`] result; this
/// class-only view exists for the classification unit tests.
#[cfg(test)]
pub(crate) fn classify_paragraph(nodes: &[Node]) -> RoadmapResult<RequiresParagraph> {
    classify_with_provenance(nodes).map(|(paragraph, _strong_label)| paragraph)
}

/// Classify a paragraph and report whether its recovered prose opens with a
/// real `Strong` label.
///
/// The prose may join several fragments, such as
/// `**Success:** keep this.` and `Tail.` from either side of a second clause, so
/// the joined string need not occur contiguously in the source. Deciding label
/// provenance here, from both retained delimiters against the source
/// mask, avoids re-locating the joined text and keeps real bold labels distinct
/// from escaped literal asterisks.
pub(crate) fn classify_with_provenance(nodes: &[Node]) -> RoadmapResult<(RequiresParagraph, bool)> {
    let rendered = render_text(nodes)?;
    let trimmed = rendered.trim_start();
    if opens_with_formatted_keyword(nodes)? {
        // `dependencies` rejects this form; classification only keeps the
        // paragraph from being exported as content on the way to that error.
        return Ok((RequiresParagraph::ClauseOnly, false));
    }
    if !opens_with_plain_keyword(nodes, DEPENDENCY_KEYWORD) {
        return Ok((RequiresParagraph::Content, false));
    }
    let scanned = ScanMask::build(nodes, &rendered)?;
    // The collector scans each contiguous run of text and break nodes as its
    // own group, so a token is a dependency only when a `Requires` keyword sits
    // in the same group. Detecting tokens and keywords the same way keeps
    // classification and collection in agreement: a `Requires` inside a code
    // span, or a reference stranded after formatted text, is prose, not a
    // dependency.
    let keywords = scanned.clause_keyword_offsets();
    let tokens = scanned.clause_token_ranges(trimmed, &keywords);
    // Only a `Requires` that opens the paragraph or that owns a dependency
    // token is a clause boundary. A later `Requires` with no token, such as the
    // word in `Notes: the word Requires means a dependency.`, is ordinary prose
    // and must survive in the export.
    let boundaries = clause_boundary_keywords(&keywords, &tokens);
    // A paragraph may hold more than one `Requires` clause. Each is a
    // dependency, but the text between them is ordinary content that must not
    // be dropped, so multi-clause paragraphs take a region-based path. The far
    // more common single-clause path keeps its existing byte-for-byte
    // behaviour.
    let (prose, strong_label) = if boundaries.len() <= 1 {
        let clause_end = tokens
            .last()
            .map_or(DEPENDENCY_KEYWORD.len(), |token| token.end);
        let start = clause_end + count_leading_trim(trimmed, clause_end);
        let prose = trimmed.get(start..).unwrap_or_default().to_owned();
        let mut label = StrongLabelBounds::default();
        label.observe(true, start, &prose);
        let markers = scanned.projection.markers_in(0, clause_end);
        if markers.is_empty() {
            (prose, label.is_paired(&scanned))
        } else {
            (
                format!("{} {prose}", markers.join(" "))
                    .trim_end()
                    .to_owned(),
                false,
            )
        }
    } else {
        prose_between_clauses(trimmed, &scanned, &boundaries, &tokens)
    };
    Ok((
        if prose.is_empty() {
            RequiresParagraph::ClauseOnly
        } else {
            RequiresParagraph::ClauseWithProse(prose)
        },
        strong_label,
    ))
}

/// Count bytes trimmed by [`starts_prose_after_clause`] from `start`.
fn count_leading_trim(text: &str, start: usize) -> usize {
    let rest = text.get(start..).unwrap_or_default();
    rest.len() - rest.trim_start_matches(starts_prose_after_clause).len()
}

/// Return whether a leading character is dropped when starting recovered prose.
///
/// Whitespace and the punctuation that commonly terminates a dependency token
/// belong to the clause, not to the prose that follows it.
const fn starts_prose_after_clause(character: char) -> bool {
    character.is_whitespace() || matches!(character, '.' | ',' | ';' | ':')
}

/// Keep the keyword offsets that genuinely begin a dependency clause.
///
/// The paragraph's own leading `Requires` always counts: it is the clause the
/// export was asked to read. A later `Requires` counts only when it owns at least
/// one dependency token before the next keyword; otherwise it is prose that
/// happens to spell the keyword, such as `the word Requires means`, and must not
/// be removed. When no later keyword owns a token, the first keyword is returned
/// so the caller still takes the single-clause path.
fn clause_boundary_keywords(keywords: &[usize], tokens: &[std::ops::Range<usize>]) -> Vec<usize> {
    let mut boundaries = keywords.first().copied().into_iter().collect::<Vec<_>>();
    for &keyword in keywords.iter().skip(1) {
        if owns_dependency_token(keywords, tokens, keyword) {
            boundaries.push(keyword);
        }
    }
    boundaries
}

/// Return whether the clause at `keyword` owns a dependency token.
///
/// A token belongs to the keyword when it starts after this keyword and before
/// the next one, so a token-free keyword between two clauses is not mistaken for
/// a clause of its own.
fn owns_dependency_token(
    keywords: &[usize],
    tokens: &[std::ops::Range<usize>],
    keyword: usize,
) -> bool {
    let next_keyword = keywords
        .iter()
        .copied()
        .find(|&candidate| candidate > keyword)
        .unwrap_or(usize::MAX);
    tokens
        .iter()
        .any(|token| keyword < token.start && token.start < next_keyword)
}

/// Recover the prose that sits between the clauses of a multi-clause paragraph.
///
/// For `Requires RFC-0002. Success: keep this. Requires ADR-0003.` the middle
/// sentence is ordinary content; the clauses are collected as dependencies but
/// the prose between them must be exported, not discarded. Each gap runs from
/// one clause's end to the next clause's keyword, and a final gap covers text
/// after the last clause. Every non-empty gap becomes a prose fragment, joined
/// in order.
fn prose_between_clauses(
    trimmed: &str,
    scanned: &ScanMask,
    keywords: &[usize],
    tokens: &[std::ops::Range<usize>],
) -> (String, bool) {
    let mut ends = clause_ends(keywords, tokens);
    let mut bounds = keyword_gap_bounds(trimmed, keywords);
    for (bound, end) in bounds.iter_mut().zip(ends.iter_mut().skip(1)) {
        absorb_clause_formatting(trimmed, scanned, bound, end);
    }
    let mut prose = String::new();
    let mut label = StrongLabelBounds::default();
    let mut after_open = false;
    for (index, &next_bound) in bounds.iter().enumerate() {
        let start = ends.get(index).copied().unwrap_or(next_bound);
        let keyword = keywords.get(index).copied().unwrap_or(start);
        for marker in scanned.projection.markers_in(keyword, start) {
            append_fragment(&mut prose, &marker, after_open);
            after_open = false;
        }
        let gap = trimmed.get(start..next_bound).unwrap_or_default();
        // Trim the clause-terminating punctuation and whitespace from the
        // fragment's start only; a sentence's own final period is content and
        // must survive, matching the single-clause path.
        let fragment = gap.trim_start_matches(starts_prose_after_clause).trim_end();
        if !fragment.is_empty() {
            let fragment_start = start + count_leading_trim(trimmed, start);
            label.observe(prose.is_empty(), fragment_start, fragment);
            let adjacent = after_open || scanned.closes_formatting(fragment_start);
            append_fragment(&mut prose, fragment, adjacent);
            // The next clause may begin just inside a retained wrapper.
            after_open = scanned.opens_formatting(next_bound);
        }
    }
    (prose, label.is_paired(scanned))
}

/// Source offsets of the first potential label delimiters in retained prose.
/// Clause removal can split the opening and closing stars across fragments.
#[derive(Default)]
struct StrongLabelBounds {
    /// Source byte offset of the leading pair of stars.
    opening: Option<usize>,
    /// Source byte offset of the first subsequent pair in retained text.
    closing: Option<usize>,
}

impl StrongLabelBounds {
    /// Match the first closing stars used by the export label parser, even
    /// when escaped stars precede the real end of the formatting node.
    fn observe(&mut self, first: bool, offset: usize, fragment: &str) {
        let (start, text) = if first {
            let Some(inner) = fragment.strip_prefix("**") else {
                return;
            };
            self.opening = Some(offset);
            (offset + 2, inner)
        } else {
            (offset, fragment)
        };
        if self.opening.is_some() && self.closing.is_none() {
            self.closing = text.find("**").map(|index| start + index);
        }
    }

    /// Require both delimiters to belong to the same Markdown node.
    fn is_paired(&self, scanned: &ScanMask) -> bool {
        self.opening.zip(self.closing).is_some_and(|(open, close)| {
            scanned.enclosing_pair(open + 2, close) == Some((open, close + 2))
        })
    }
}

/// Join retained citations and prose without separating delimiters from their content.
fn append_fragment(prose: &mut String, fragment: &str, adjacent: bool) {
    if !adjacent && !prose.is_empty() {
        prose.push(' ');
    }
    prose.push_str(fragment);
}

/// Remove paired Markdown delimiters around a complete later clause.
///
/// For `**Requires ADR-003.** Success: keep.`, exclude the opening delimiter
/// from the preceding gap and start the next gap after the closing delimiter.
/// Literal punctuation and formatting around retained prose stay in place.
fn absorb_clause_formatting(text: &str, scanned: &ScanMask, start: &mut usize, end: &mut usize) {
    let mut closing = *end + count_leading_trim(text, *end);
    // Each matched layer moves both boundaries outwards, including mixed
    // nesting such as strikethrough around strong emphasis.
    while let Some((opening, after)) = scanned.enclosing_pair(*start, closing) {
        *start = opening;
        *end = after;
        closing = after;
    }
}

/// Return the end offset of each clause, pairing each keyword with its tokens.
///
/// A clause always advances past its own `Requires` keyword, so the word is
/// never mistaken for prose. A collected token then extends its owning clause to
/// the token's end. The tokens are already group-filtered, so a formatted
/// `Requires` or a stranded reference never reaches this point.
fn clause_ends(keywords: &[usize], tokens: &[std::ops::Range<usize>]) -> Vec<usize> {
    let mut ends = keywords
        .iter()
        .map(|&keyword| keyword + DEPENDENCY_KEYWORD.len())
        .collect::<Vec<_>>();
    for range in tokens {
        let Some(index) = keywords.iter().rposition(|&keyword| keyword <= range.start) else {
            continue;
        };
        if let Some(slot) = ends.get_mut(index) {
            *slot = (*slot).max(range.end);
        }
    }
    ends
}

/// Return the exclusive end bound for each gap: each later keyword, then the end.
fn keyword_gap_bounds(trimmed: &str, keywords: &[usize]) -> Vec<usize> {
    let mut bounds = keywords.iter().skip(1).copied().collect::<Vec<usize>>();
    bounds.push(trimmed.len());
    bounds
}

/// Return whether the paragraph opens with a bold `Requires` keyword.
///
/// Classification reads the Markdown nodes rather than the rendered prefix.
/// Export rendering emits plain text literally, so escaped source such as
/// `\*\*Requires\*\*` produces the same characters as a bold keyword; a
/// rendered-prefix test would mistake that prose for a dependency clause and
/// drop it from the export without an error. Only whitespace between the
/// paragraph start and the strong node is ignored, matching `trim_start`.
fn opens_with_formatted_keyword(nodes: &[Node]) -> RoadmapResult<bool> {
    let Some(node) = nodes.iter().find(|node| !is_ignorable_prefix(node)) else {
        return Ok(false);
    };
    let Node::Strong(strong) = node else {
        return Ok(false);
    };
    Ok(render_text(&strong.children)?.trim() == DEPENDENCY_KEYWORD)
}

/// Return whether a node adds no content before a formatted keyword.
fn is_ignorable_prefix(node: &Node) -> bool {
    match node {
        Node::Text(text) => text.value.trim().is_empty(),
        Node::Break(_) => true,
        _ => false,
    }
}

/// Return whether the leading plain-text run opens with the keyword.
///
/// Only the leading run of text and break nodes is inspected, so a bold
/// keyword is never mistaken for plain text. A formatting node ends the run
/// but keeps the text gathered before it, so a clause followed by formatted
/// prose still opens with the keyword. Leading whitespace is trimmed but not
/// collapsed; the keyword is a single word, so both forms agree.
fn opens_with_plain_keyword(nodes: &[Node], keyword: &str) -> bool {
    begins_keyword(leading_text_run(nodes).trim_start(), keyword)
}

/// Flatten the leading run of text and break nodes, stopping at anything else.
///
/// Text before a formatting node still counts: `Requires 1.1.1. Success:
/// **keep this**.` opens with the plain keyword even though a formatting node
/// appears later in the paragraph.
fn leading_text_run(nodes: &[Node]) -> String {
    let mut leading = String::new();
    for node in nodes {
        if !append_plain_text(node, &mut leading) {
            break;
        }
    }
    leading
}

/// Append one node's contribution to a plain-text run.
///
/// Returns `false` for a node that ends the run.
fn append_plain_text(node: &Node, leading: &mut String) -> bool {
    match node {
        Node::Text(text) => leading.push_str(&text.value),
        Node::Break(_) => leading.push(' '),
        _ => return false,
    }
    true
}

/// Return whether a rendered value starts with a whole keyword.
///
/// The value is already trimmed, so only the trailing boundary can fail; the
/// shared keyword boundary predicate checks it at offset zero.
fn begins_keyword(value: &str, keyword: &str) -> bool {
    value.starts_with(keyword) && DependencyText::new(value).is_keyword_boundary(0, keyword.len())
}
