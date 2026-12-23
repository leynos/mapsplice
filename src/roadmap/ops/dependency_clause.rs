//! Token scanning for dependency clauses, including external references.
//!
//! One left-to-right scan recognizes every token shape in a `Requires` clause.
//! A document number such as `RFC-0002` is consumed as part of an external
//! reference before the anchor scanner can read `0002` as a malformed anchor,
//! which is what makes external references safe to add. Anchor parsing,
//! validation, and rewriting keep their existing behaviour; external references
//! are recognized and recorded but never rewritten.

use std::ops::Range;

use super::{
    dependency_bytes::anchor_candidate_at,
    dependency_external::{self, ExternalReference},
    dependency_text::{DependencyReferenceClassification, DependencyText},
};
use crate::roadmap::RoadmapAnchor;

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

/// Scan a value for anchors and external references in source order.
///
/// An external reference is recognized at each offset before an anchor, so its
/// document number is never reported as a malformed anchor token. Both shapes
/// require the same `Requires` clause context. An unsupported range consumes its
/// whole span so its endpoints are not reported as separate references.
pub(crate) fn clause_tokens(value: &str) -> Vec<ClauseToken> {
    let context = DependencyText::new(value);
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < value.len() {
        index = advance_clause(&context, index, &mut tokens);
    }
    tokens
}

/// Consume the next clause token or advance one byte, returning the new offset.
fn advance_clause(
    value: &DependencyText<'_>,
    index: usize,
    tokens: &mut Vec<ClauseToken>,
) -> usize {
    if let Some(next) = take_external(value, index, tokens) {
        return next;
    }
    take_anchor(value, index, tokens)
}

/// Consume an external token or skipped span, if one starts at `index`.
fn take_external(
    value: &DependencyText<'_>,
    index: usize,
    tokens: &mut Vec<ClauseToken>,
) -> Option<usize> {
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
fn take_anchor(value: &DependencyText<'_>, index: usize, tokens: &mut Vec<ClauseToken>) -> usize {
    match anchor_candidate_at(value.source, index) {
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
/// and yields a [`ClauseTokenKind::UnsupportedRange`] token. Export and
/// rewriting both reject the range. The edit leaves the target unchanged.
fn external_token_at(value: &DependencyText<'_>, index: usize) -> ExternalAt {
    // An unsupported range keeps the offending span so the diagnostic points at
    // `H4-H5`, not at the document that precedes it. A successful reference
    // spans the whole reference from its start.
    let (range, kind) = match dependency_external::scan(value.source, index) {
        Ok(Some(scanned)) => (
            index..scanned.end,
            ClauseTokenKind::External(scanned.reference),
        ),
        Ok(None) => return ExternalAt::None,
        Err(error) => (error.range, ClauseTokenKind::UnsupportedRange),
    };
    if value.is_dependency_context(index) {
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
fn push_anchor_token(
    value: &DependencyText<'_>,
    start: usize,
    end: usize,
    tokens: &mut Vec<ClauseToken>,
) {
    match value.classify_dependency_reference(start, end) {
        DependencyReferenceClassification::Reference { anchor, .. } => tokens.push(ClauseToken {
            range: start..end,
            kind: ClauseTokenKind::Anchor(Some(anchor)),
        }),
        DependencyReferenceClassification::InvalidDependencyToken { .. } => {
            tokens.push(ClauseToken {
                range: start..end,
                kind: ClauseTokenKind::Anchor(None),
            });
        }
        DependencyReferenceClassification::NonlocalReference { .. }
        | DependencyReferenceClassification::NotDependencyReference => {}
    }
}
