//! Dependency-clause text scanning for roadmap anchors and external references.
//!
//! One left-to-right scan recognizes every token shape in a `Requires` clause.
//! A document number such as `RFC-0002` is consumed as part of an external
//! reference before the anchor scanner can read `0002` as a malformed anchor,
//! which is what makes external references safe to add. Anchor parsing,
//! validation, and rewriting keep their existing behaviour; external references
//! are recognized and recorded but never rewritten.

use std::ops::Range;

use markdown::mdast::Node;

use super::{
    super::{model::RenumberPlan, parse_anchor},
    dependency_bytes::{byte_at, consume_digits, is_word_start},
    dependency_external::{self, ExternalReference},
};
use crate::roadmap::{
    RoadmapAnchor,
    external_dependency::is_nonlocal_reference_context,
    model::SourceId,
};

/// Return whether a node belongs to a dependency-clause text run.
///
/// Text and hard breaks join directly. A footnote reference adds no text but is
/// included so it does not split the clause; the flattener ignores its label.
pub(super) const fn is_clause_text(node: Option<&Node>) -> bool {
    matches!(
        node,
        Some(Node::Text(_) | Node::Break(_) | Node::FootnoteReference(_))
    )
}

/// Classification for an anchor-shaped candidate in a text value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DependencyReferenceClassification {
    /// Valid anchor appearing in a dependency clause.
    Reference(RoadmapAnchor),
    /// Dependency token that cannot be parsed as a valid anchor.
    InvalidDependencyToken,
    /// Candidate outside a supported dependency context.
    NotDependencyReference,
}

/// The kind of a clause token found in source order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ClauseTokenKind {
    /// A roadmap anchor, valid or malformed.
    Anchor(Option<RoadmapAnchor>),
    /// An external design-document reference.
    External(ExternalReference),
    /// An unsupported range of internal references such as `H4-H5`.
    UnsupportedRange,
}

/// One token found in a dependency clause.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ClauseToken {
    /// Byte range occupied by the token in its source text node.
    pub(crate) range: Range<usize>,
    /// What the token is.
    pub(crate) kind: ClauseTokenKind,
}

/// Dependency-reference rewrite details for one text value.
pub(super) struct DependencyRewriteReport {
    /// Text after eligible anchor rewrites.
    pub(super) value: String,
    /// Number of references whose anchor changed.
    pub(super) rewrite_count: u64,
    /// Valid dependency anchors with no resolvable mapping.
    pub(super) unresolved: Vec<RoadmapAnchor>,
    /// Byte range of the first unresolved candidate in the original value.
    ///
    /// The rewritten value shifts every later offset, so reporters that map a
    /// diagnostic back to source coordinates need this original range.
    pub(super) first_unresolved_range: Option<Range<usize>>,
    /// Byte range of the first unsupported internal-reference range, if any.
    ///
    /// Rewriting must reject a range such as `H4-H5` before publishing an edit,
    /// matching export. Reporters use this range to build the located error.
    pub(super) unsupported_range: Option<Range<usize>>,
}

/// One anchor-like token in a dependency clause.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DependencyCandidate {
    /// Byte range occupied by the token in its source text node.
    pub(crate) range: Range<usize>,
    /// Parsed anchor, or `None` when the token is malformed.
    pub(crate) anchor: Option<RoadmapAnchor>,
}

/// Find valid anchors and malformed anchor-like tokens in dependency clauses.
fn dependency_candidates(value: &str) -> Vec<DependencyCandidate> {
    clause_tokens(value)
        .into_iter()
        .filter_map(|token| match token.kind {
            ClauseTokenKind::Anchor(anchor) => Some(DependencyCandidate {
                range: token.range,
                anchor,
            }),
            ClauseTokenKind::External(_) | ClauseTokenKind::UnsupportedRange => None,
        })
        .collect()
}

/// Scan a value for anchors and external references in source order.
///
/// An external reference is recognized at each offset before an anchor, so its
/// document number is never reported as a malformed anchor token. Both shapes
/// require the same `Requires` clause context. An unsupported range consumes its
/// whole span so its endpoints are not reported as separate references.
pub(crate) fn clause_tokens(value: &str) -> Vec<ClauseToken> {
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < value.len() {
        index = advance_clause(value, index, &mut tokens);
    }
    tokens
}

/// Consume the next clause token or advance one byte, returning the new offset.
fn advance_clause(value: &str, index: usize, tokens: &mut Vec<ClauseToken>) -> usize {
    if let Some(next) = take_external(value, index, tokens) {
        return next;
    }
    take_anchor(value, index, tokens)
}

/// Consume an external token or skipped span, if one starts at `index`.
fn take_external(value: &str, index: usize, tokens: &mut Vec<ClauseToken>) -> Option<usize> {
    match external_token_at(value, index) {
        ExternalAt::Token(token) => {
            let end = token.range.end;
            tokens.push(token);
            Some(end)
        }
        ExternalAt::Skip(end) => Some(end),
        ExternalAt::None => None,
    }
}

/// Consume an anchor candidate at `index`, or advance one byte.
fn take_anchor(value: &str, index: usize, tokens: &mut Vec<ClauseToken>) -> usize {
    match anchor_candidate_at(value, index) {
        Some((start, end)) => {
            push_anchor_token(value, start, end, tokens);
            end
        }
        None => index.saturating_add(1),
    }
}

/// Recognize an external reference at `index` when the shape is well formed.
///
/// The cheap lexical scan runs first, so the clause-context search (which walks
/// backwards over the prefix) only runs when a document type is actually
/// present. A recognized range of internal references consumes its whole span
/// and yields a [`ClauseTokenKind::UnsupportedRange`] token, so the export path
/// can reject it while rewriting leaves it untouched.
fn external_token_at(value: &str, index: usize) -> ExternalAt {
    // An unsupported range keeps the offending span so the diagnostic points at
    // `H4-H5`, not at the document that precedes it. A successful reference
    // spans the whole reference from its start.
    let (range, kind) = match dependency_external::scan(value, index) {
        Ok(Some(scanned)) => (
            index..scanned.end,
            ClauseTokenKind::External(scanned.reference),
        ),
        Ok(None) => return ExternalAt::None,
        Err(error) => (error.range, ClauseTokenKind::UnsupportedRange),
    };
    if is_dependency_context(value, index) {
        return ExternalAt::Token(ClauseToken { range, kind });
    }
    // The span is a well-formed external reference but does not sit in a
    // dependency clause, such as `Requires §RFC-0002`. Skip it whole: otherwise
    // the sigil would exclude `RFC` and the scan would then read `0002` as a
    // malformed anchor. A bare `0002` in a clause is still reported.
    ExternalAt::Skip(range.end)
}

/// The result of looking for an external reference at one offset.
enum ExternalAt {
    /// No external reference is present; another token may begin here.
    None,
    /// An external token occupies the value from this offset.
    Token(ClauseToken),
    /// A well-formed external span to consume without reporting a token.
    Skip(usize),
}

/// Push an anchor token when the candidate is a dependency reference.
fn push_anchor_token(value: &str, start: usize, end: usize, tokens: &mut Vec<ClauseToken>) {
    match classify_dependency_reference(value, start, end) {
        DependencyReferenceClassification::Reference(anchor) => tokens.push(ClauseToken {
            range: start..end,
            kind: ClauseTokenKind::Anchor(Some(anchor)),
        }),
        DependencyReferenceClassification::InvalidDependencyToken => tokens.push(ClauseToken {
            range: start..end,
            kind: ClauseTokenKind::Anchor(None),
        }),
        DependencyReferenceClassification::NotDependencyReference => {}
    }
}

/// Rewrite anchor candidates within a text value and report rewrite details.
pub(super) fn rewrite_text_value(
    value: &str,
    source: SourceId,
    plan: &RenumberPlan,
) -> DependencyRewriteReport {
    let mut result = String::with_capacity(value.len());
    let mut rewrite_count = 0;
    let mut unresolved = Vec::new();
    let mut first_unresolved_range = None;
    let mut unsupported_range = None;
    let mut index = 0;

    // Rewriting must reject an unsupported internal-reference range before
    // publishing an edit, matching export. Record the first such range so the
    // caller can fail the edit with a located diagnostic.
    for token in clause_tokens(value) {
        if matches!(token.kind, ClauseTokenKind::UnsupportedRange) {
            unsupported_range.get_or_insert(token.range);
        }
    }

    for candidate in dependency_candidates(value) {
        let start = candidate.range.start;
        let end = candidate.range.end;
        result.push_str(value.get(index..start).unwrap_or_default());
        let token = value.get(start..end).unwrap_or_default();
        if let Some(anchor) = candidate.anchor {
            if let Some(mapped) = plan.resolve_reference(source, anchor) {
                rewrite_count += u64::from(mapped != anchor);
                result.push_str(&mapped.to_string());
            } else {
                unresolved.push(anchor);
                first_unresolved_range.get_or_insert(start..end);
                result.push_str(token);
            }
        } else {
            result.push_str(token);
        }
        index = end;
    }
    result.push_str(value.get(index..).unwrap_or_default());

    DependencyRewriteReport {
        value: result,
        rewrite_count,
        unresolved,
        first_unresolved_range,
        unsupported_range,
    }
}

/// Classify an anchor-shaped candidate by dependency context and anchor validity.
fn classify_dependency_reference(
    value: &str,
    start: usize,
    end: usize,
) -> DependencyReferenceClassification {
    let Some(candidate) = value.get(start..end) else {
        return DependencyReferenceClassification::NotDependencyReference;
    };
    if !has_anchor_candidate_boundaries(value, start, end) || !is_dependency_context(value, start) {
        return DependencyReferenceClassification::NotDependencyReference;
    }
    parse_anchor(candidate).map_or(
        DependencyReferenceClassification::InvalidDependencyToken,
        DependencyReferenceClassification::Reference,
    )
}

/// Return whether the candidate span has standalone anchor boundaries.
fn has_anchor_candidate_boundaries(value: &str, start: usize, end: usize) -> bool {
    let bytes = value.as_bytes();
    bytes
        .get(start)
        .is_some_and(|byte| is_anchor_start(bytes, start, *byte))
        && is_anchor_end(bytes, end)
}

/// Return whether a position is inside a dependency clause and not a section reference.
fn is_dependency_context(value: &str, start: usize) -> bool {
    !has_section_sigil(value, start) && is_dependency_anchor(value, start)
}

/// Return whether the candidate appears in a supported dependency clause.
fn is_dependency_anchor(value: &str, start: usize) -> bool {
    ["Requires"].into_iter().any(|keyword| {
        latest_keyword_before(value, start, keyword).is_some_and(|position| {
            is_keyword_boundary(value, position, keyword.len())
                && has_dependency_clause_separator(value, position + keyword.len(), start)
        })
    })
}

/// Return whether the candidate is immediately preceded by a section sigil.
fn has_section_sigil(value: &str, start: usize) -> bool {
    value
        .get(..start)
        .and_then(|prefix| prefix.chars().next_back())
        .is_some_and(|character| character == '§')
}

/// Find the latest dependency keyword before an anchor candidate.
fn latest_keyword_before(value: &str, start: usize, keyword: &str) -> Option<usize> {
    value
        .get(..start)?
        .rmatch_indices(keyword)
        .next()
        .map(|(position, _)| position)
}

/// Return whether a dependency keyword is bounded as a word.
fn is_keyword_boundary(value: &str, position: usize, length: usize) -> bool {
    let bytes = value.as_bytes();
    !bytes
        .get(position.wrapping_sub(1))
        .is_some_and(u8::is_ascii_alphanumeric)
        && !bytes
            .get(position + length)
            .is_some_and(u8::is_ascii_alphanumeric)
}

/// Return whether text between keyword and anchor still looks like a clause.
fn has_dependency_clause_separator(value: &str, after_keyword: usize, anchor_start: usize) -> bool {
    value
        .get(after_keyword..anchor_start)
        .is_some_and(|between| {
            !has_dependency_clause_terminator(between)
                && !is_nonlocal_reference_context(between)
                && (between.contains(':') || between.chars().any(char::is_whitespace))
        })
}

/// Return whether text contains a dependency-clause terminator.
fn has_dependency_clause_terminator(value: &str) -> bool {
    value.char_indices().any(|(index, character)| {
        character == ';' || (character == '.' && !is_dot_between_digits(value.as_bytes(), index))
    })
}

/// Return whether a dot is part of a dotted numeric token.
fn is_dot_between_digits(bytes: &[u8], index: usize) -> bool {
    bytes
        .get(index.wrapping_sub(1))
        .is_some_and(u8::is_ascii_digit)
        && bytes.get(index + 1).is_some_and(u8::is_ascii_digit)
}

/// Return an anchor candidate that starts exactly at `start`.
fn anchor_candidate_at(value: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = value.as_bytes();
    let byte = byte_at(bytes, start)?;
    if !is_anchor_start(bytes, start, byte) {
        return None;
    }
    let end = consume_anchor(bytes, start);
    is_anchor_end(bytes, end).then_some((start, end))
}

/// Return whether an anchor candidate ends before another alphanumeric byte.
fn is_anchor_end(bytes: &[u8], end: usize) -> bool {
    !bytes.get(end).is_some_and(u8::is_ascii_alphanumeric)
}

/// Return whether a byte can start an anchor candidate.
fn is_anchor_start(bytes: &[u8], start: usize, byte: u8) -> bool {
    byte.is_ascii_digit() && is_word_start(bytes, start)
}

/// Consume a dotted numeric anchor candidate from its starting byte.
fn consume_anchor(bytes: &[u8], start: usize) -> usize {
    let mut end = consume_digits(bytes, start);
    while has_dot_digit(bytes, end) {
        end = consume_digits(bytes, end + 1);
    }
    end
}

/// Return whether a dot is followed by another digit segment.
fn has_dot_digit(bytes: &[u8], dot_index: usize) -> bool {
    matches!(
        (bytes.get(dot_index), bytes.get(dot_index + 1)),
        (Some(b'.'), Some(next)) if next.is_ascii_digit()
    )
}

#[cfg(test)]
#[path = "dependency_text_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dependency_text_scan_tests.rs"]
mod scan_tests;
