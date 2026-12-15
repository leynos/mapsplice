//! Classify a paragraph as a `Requires` clause, prose, or ordinary content.
//!
//! Export rendering has to decide, for every paragraph that follows a task or
//! step, whether it is a dependency clause (and so contributes no prose),
//! ordinary content, or a clause followed by prose that must still be exported.
//! Keeping that decision here separates it from the collection and validation
//! work in [`super::requires`], so each module keeps a single responsibility.

use markdown::mdast::{Node, Paragraph};

use super::text::{entry_from_rendered, paragraph_entry, render_text, render_text_segments};
use crate::error::Result;

/// How a paragraph relates to a `Requires` dependency clause.
#[derive(Debug, Eq, PartialEq)]
pub(super) enum RequiresParagraph {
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
pub(super) fn classify_paragraph(nodes: &[Node]) -> Result<RequiresParagraph> {
    let rendered = render_text(nodes)?;
    let trimmed = rendered.trim_start();
    if opens_with_formatted_keyword(nodes)? {
        // `dependencies` rejects this form; classification only keeps the
        // paragraph from being exported as content on the way to that error.
        return Ok(RequiresParagraph::ClauseOnly);
    }
    if !opens_with_plain_keyword(nodes, "Requires") {
        return Ok(RequiresParagraph::Content);
    }
    let scanned = ScanMask::build(nodes, &rendered)?;
    // A paragraph may hold more than one `Requires` clause. Each is a
    // dependency, but the text between them is ordinary content that must not
    // be dropped, so multi-clause paragraphs take a region-based path. The
    // far more common single-clause path keeps its existing byte-for-byte
    // behaviour.
    let keywords = clause_keyword_offsets(trimmed);
    let prose = if keywords.len() <= 1 {
        let last_token = super::super::ops::clause_tokens(trimmed)
            .into_iter()
            // Collection reads only text nodes, so a token whose rendered bytes
            // fall inside a run the collector never scans (a code span,
            // emphasis delimiters, or a link destination) is not a dependency.
            // Matching on rendered positions, rather than substring membership,
            // keeps classification in step with collection even when identical
            // characters appear in scanned text elsewhere in the paragraph.
            .rfind(|token| scanned.is_scanned(token.range.clone()));
        let clause_end = last_token.map_or("Requires".len(), |token| {
            // A token may begin inside emphasis or a link, such as `**1.1.1**`,
            // where its opening delimiter sits unscanned just before it. Move
            // the clause end back to that delimiter so the whole formatted
            // phrase stays in the prose. The token itself is still collected —
            // the scanner ignores delimiters — but exporting only its trailing
            // marker would leave a dangling `**`. Without such a delimiter the
            // clause simply ends after the token.
            scanned
                .retreat_before_opening_delimiter(token.range.start)
                .unwrap_or(token.range.end)
        });
        trimmed
            .get(clause_end..)
            .unwrap_or_default()
            .trim_start_matches(starts_prose_after_clause)
            .to_owned()
    } else {
        prose_between_clauses(trimmed, &scanned, &keywords)
    };
    Ok(if prose.is_empty() {
        RequiresParagraph::ClauseOnly
    } else {
        RequiresParagraph::ClauseWithProse(prose)
    })
}

/// Return whether a leading character is dropped when starting recovered prose.
///
/// Whitespace and the punctuation that commonly terminates a dependency token
/// belong to the clause, not to the prose that follows it.
const fn starts_prose_after_clause(character: char) -> bool {
    character.is_whitespace() || matches!(character, '.' | ',' | ';' | ':')
}

/// Return the byte offset of every whole-word `Requires` clause keyword.
///
/// A keyword only starts a clause at a word boundary, so `Requires` inside a
/// longer word or a code span is ignored. Callers use the count to tell a
/// single-clause paragraph from a multi-clause one.
fn clause_keyword_offsets(text: &str) -> Vec<usize> {
    const KEYWORD: &str = "Requires";
    let mut offsets = Vec::new();
    let mut search = 0;
    while let Some(found) = text.get(search..).and_then(|rest| rest.find(KEYWORD)) {
        let start = search + found;
        let end = start + KEYWORD.len();
        let precedes_word = text
            .get(..start)
            .and_then(|prefix| prefix.chars().next_back())
            .is_some_and(|character| character.is_ascii_alphanumeric());
        let follows_word = text
            .get(end..)
            .and_then(|suffix| suffix.chars().next())
            .is_some_and(|character| character.is_ascii_alphanumeric());
        if !precedes_word && !follows_word {
            offsets.push(start);
        }
        search = end;
    }
    offsets
}

/// Recover the prose that sits between the clauses of a multi-clause paragraph.
///
/// For `Requires RFC-0002. Success: keep this. Requires ADR-0003.` the middle
/// sentence is ordinary content; the clauses are collected as dependencies but
/// the prose between them must be exported, not discarded. Each gap runs from
/// one clause's end to the next clause's keyword, and a final gap covers text
/// after the last clause. Every non-empty gap becomes a prose fragment, joined
/// in order.
fn prose_between_clauses(trimmed: &str, scanned: &ScanMask, keywords: &[usize]) -> String {
    let token_ranges = super::super::ops::clause_tokens(trimmed)
        .into_iter()
        .filter(|token| scanned.is_scanned(token.range.clone()))
        .map(|token| token.range)
        .collect::<Vec<_>>();
    let ends = clause_ends(keywords, &token_ranges);
    let bounds = keyword_gap_bounds(trimmed, keywords);
    let mut prose = String::new();
    for (index, &next_bound) in bounds.iter().enumerate() {
        let start = ends.get(index).copied().unwrap_or(next_bound);
        let gap = trimmed.get(start..next_bound).unwrap_or_default();
        // Trim the clause-terminating punctuation and whitespace from the
        // fragment's start only; a sentence's own final period is content and
        // must survive, matching the single-clause path.
        let fragment = gap.trim_start_matches(starts_prose_after_clause).trim_end();
        if !fragment.is_empty() {
            if !prose.is_empty() {
                prose.push(' ');
            }
            prose.push_str(fragment);
        }
    }
    prose
}

/// Return the end offset of each clause, pairing each keyword with its tokens.
///
/// A clause always advances past its own `Requires` keyword, so the word is
/// never mistaken for prose. A collected token then extends its owning clause to
/// the token's end, retreating to any opening delimiter that keeps a formatted
/// phrase whole.
fn clause_ends(keywords: &[usize], token_ranges: &[std::ops::Range<usize>]) -> Vec<usize> {
    let mut ends = keywords
        .iter()
        .map(|&keyword| keyword + "Requires".len())
        .collect::<Vec<_>>();
    for range in token_ranges {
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

/// Return the entry a paragraph contributes, or `None` for a dependency clause.
pub(super) fn paragraph_entry_or_clause(
    paragraph: &Paragraph,
) -> Result<Option<(Option<String>, String)>> {
    match classify_paragraph(&paragraph.children)? {
        RequiresParagraph::Content => paragraph_entry(paragraph).map(Some),
        RequiresParagraph::ClauseOnly => Ok(None),
        RequiresParagraph::ClauseWithProse(prose) => Ok(Some(entry_from_rendered(&prose))),
    }
}

/// Return whether the paragraph opens with a bold `Requires` keyword.
///
/// Classification reads the Markdown nodes rather than the rendered prefix.
/// Export rendering emits plain text literally, so escaped source such as
/// `\*\*Requires\*\*` produces the same characters as a bold keyword; a
/// rendered-prefix test would mistake that prose for a dependency clause and
/// drop it from the export without an error. Only whitespace between the
/// paragraph start and the strong node is ignored, matching `trim_start`.
fn opens_with_formatted_keyword(nodes: &[Node]) -> Result<bool> {
    let Some(node) = nodes.iter().find(|node| !is_ignorable_prefix(node)) else {
        return Ok(false);
    };
    let Node::Strong(strong) = node else {
        return Ok(false);
    };
    Ok(render_text(&strong.children)?.trim() == "Requires")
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

/// A per-byte "the collector scans this" mask over a paragraph's rendered text.
///
/// Offsets match [`super::text::render_text`], which whitespace-collapses and
/// trims the same segments, so a byte range from [`classify_paragraph`]'s scan
/// indexes this mask directly. A byte is scanned only when every rendered byte
/// that produced it came from a text or hard-break node the collector visits.
struct ScanMask {
    /// `scanned[i]` is true when rendered byte `i` came from scanned nodes.
    scanned: Vec<bool>,
}

impl ScanMask {
    /// Build the mask for a paragraph whose rendered text is `rendered`.
    ///
    /// The returned mask indexes `rendered.trim_start()`, because that is the
    /// string [`classify_paragraph`] hands to `clause_tokens`. Leading
    /// whitespace the classifier discards is dropped from the mask too, so the
    /// two stay in step.
    fn build(nodes: &[Node], rendered: &str) -> Result<Self> {
        let segments = render_text_segments(nodes)?;
        let mut raw = String::new();
        let mut raw_mask = Vec::new();
        for segment in &segments {
            raw.push_str(&segment.text);
            raw_mask.extend(std::iter::repeat_n(segment.scanned, segment.text.len()));
        }
        let (text, scanned) = collapse_with_mask(&raw, &raw_mask);
        // Mask and classifier text must be identical, or token ranges would
        // point at the wrong bytes. Debug builds catch drift between the two
        // whitespace-collapse implementations.
        debug_assert_eq!(
            text, rendered,
            "segments must render exactly the text classification scans",
        );
        let trimmed_start = rendered.len() - rendered.trim_start().len();
        Ok(Self {
            scanned: scanned.get(trimmed_start..).unwrap_or_default().to_vec(),
        })
    }

    /// Return whether every byte in `range` came from scanned nodes.
    ///
    /// A range that is empty or falls outside the mask is treated as unscanned,
    /// so an out-of-bounds token can never be mistaken for a dependency.
    fn is_scanned(&self, range: std::ops::Range<usize>) -> bool {
        !range.is_empty()
            && self
                .scanned
                .get(range)
                .is_some_and(|slice| slice.iter().all(|scanned| *scanned))
    }

    /// Find the start of the unscanned opening delimiter that precedes `token_start`.
    ///
    /// A token such as `1.1.1` in `**1.1.1**` has its opening `**` just before
    /// it, unscanned and part of the same formatted phrase. Ending the clause at
    /// the token would leave the bare `**` as the first bytes of the prose, so
    /// the caller moves the boundary back to keep the whole phrase together.
    /// Returns `None` when no unscanned bytes precede the token, such as a plain
    /// `1.1.1`, where the scan must simply stop at the token end.
    fn retreat_before_opening_delimiter(&self, token_start: usize) -> Option<usize> {
        let mut start = token_start;
        while start > 0 && self.scanned.get(start - 1).is_some_and(|scanned| !*scanned) {
            start -= 1;
        }
        (start < token_start).then_some(start)
    }
}

/// Collapse whitespace exactly like [`super::text`] while carrying the mask.
///
/// Each whitespace run becomes one space, and leading and trailing whitespace
/// is dropped. A resulting space counts as scanned only when every byte it
/// replaced was scanned.
fn collapse_with_mask(raw: &str, raw_mask: &[bool]) -> (String, Vec<bool>) {
    let mut text = String::new();
    let mut scanned = Vec::new();
    let mut pending_space = None;
    for (index, character) in raw.char_indices() {
        let byte_scanned = raw_mask.get(index).copied().unwrap_or(false);
        if character.is_whitespace() {
            pending_space =
                Some(pending_space.map_or(byte_scanned, |prior: bool| prior && byte_scanned));
            continue;
        }
        if let Some(space_scanned) = pending_space.take()
            && !text.is_empty()
        {
            text.push(' ');
            scanned.push(space_scanned);
        }
        let mut encoded = [0_u8; 4];
        let slice = character.encode_utf8(&mut encoded);
        text.push_str(slice);
        scanned.extend(std::iter::repeat_n(byte_scanned, slice.len()));
    }
    (text, scanned)
}

/// Return whether a rendered value starts with a whole keyword.
fn begins_keyword(value: &str, keyword: &str) -> bool {
    value.strip_prefix(keyword).is_some_and(|remainder| {
        remainder
            .chars()
            .next()
            .is_none_or(|character| !character.is_ascii_alphanumeric())
    })
}
