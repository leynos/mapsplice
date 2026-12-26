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

pub(crate) use super::dependency_clause::{ClauseToken, ClauseTokenKind, clause_tokens};
use super::{
    super::{model::RenumberPlan, parse_anchor},
    dependency_bytes::ByteCursor,
};
use crate::roadmap::{
    RoadmapAnchor,
    external_dependency::is_nonlocal_reference_context,
    model::SourceId,
};

/// Dependency keyword that introduces a dependency clause.
pub(crate) const DEPENDENCY_KEYWORD: &str = "Requires";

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
pub(super) enum DependencyReferenceClassification {
    /// Valid anchor appearing in a dependency clause.
    Reference {
        /// Parsed dependency anchor.
        anchor: RoadmapAnchor,
        /// Byte offset of the owning keyword in the scanned value.
        keyword: usize,
    },
    /// Dependency token that cannot be parsed as a valid anchor.
    InvalidDependencyToken {
        /// Byte offset of the owning keyword in the scanned value.
        keyword: usize,
    },
    /// Anchor-shaped token in a well-formed clause that cites another
    /// document or project.
    NonlocalReference {
        /// Byte offset of the owning keyword in the scanned value.
        keyword: usize,
    },
    /// Candidate outside a supported dependency context.
    NotDependencyReference,
}

/// Verdict for the text separating a keyword from an anchor candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ClauseSeparator {
    /// Whitespace or colon with no terminator and no non-local citation cue.
    Local,
    /// Well-formed separator that names a non-local document or project cue.
    Nonlocal,
    /// No separator, or a clause terminator intervenes.
    NotClause,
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
    /// Byte ranges of anchorless keywords in the original value.
    pub(super) anchorless_keywords: Vec<Range<usize>>,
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
    /// Byte range of the owning keyword in the scanned text.
    pub(crate) keyword: Range<usize>,
}

/// Find valid anchors and malformed anchor-like tokens in dependency clauses.
pub(crate) fn dependency_candidates(value: &str) -> Vec<DependencyCandidate> {
    let mut candidates = Vec::new();
    DependencyText::new(value).scan_dependency_tokens(|range, classification| {
        let (anchor, keyword) = match classification {
            DependencyReferenceClassification::Reference { anchor, keyword } => {
                (Some(anchor), keyword)
            }
            DependencyReferenceClassification::InvalidDependencyToken { keyword } => {
                (None, keyword)
            }
            DependencyReferenceClassification::NonlocalReference { .. }
            | DependencyReferenceClassification::NotDependencyReference => return,
        };
        candidates.push(DependencyCandidate {
            range,
            anchor,
            keyword: keyword..keyword + DEPENDENCY_KEYWORD.len(),
        });
    });
    candidates
}

/// Find boundary-delimited keywords outside design-document references.
pub(crate) fn dependency_keywords(value: &str) -> Vec<Range<usize>> {
    let context = DependencyText::new(value);
    let ranges = context.external_reference_ranges();
    let mut documents = ranges.iter().peekable();
    value
        .match_indices(DEPENDENCY_KEYWORD)
        .filter(|&(position, _)| {
            while documents.next_if(|range| range.end <= position).is_some() {}
            !documents
                .peek()
                .is_some_and(|range| range.contains(&position))
                && context.is_keyword_boundary(position, DEPENDENCY_KEYWORD.len())
        })
        .map(|(position, _)| position..position + DEPENDENCY_KEYWORD.len())
        .collect()
}

/// Find the keyword occurrences that own a non-local document or project citation.
pub(crate) fn nonlocal_reference_owners(value: &str) -> Vec<Range<usize>> {
    let mut owners = Vec::new();
    DependencyText::new(value).scan_dependency_tokens(|_, classification| {
        if let DependencyReferenceClassification::NonlocalReference { keyword } = classification {
            let range = keyword..keyword + DEPENDENCY_KEYWORD.len();
            if !owners.contains(&range) {
                owners.push(range);
            }
        }
    });
    owners.sort_by_key(|range| range.start);
    owners
}

/// Find keyword occurrences that own no recognized dependency token.
pub(crate) fn anchorless_dependency_keywords(
    value: &str,
    recorded: &[DependencyCandidate],
) -> Vec<Range<usize>> {
    let nonlocal = nonlocal_reference_owners(value);
    dependency_keywords(value)
        .into_iter()
        .filter(|keyword| {
            !recorded
                .iter()
                .any(|candidate| candidate.keyword == *keyword)
                && !nonlocal.contains(keyword)
        })
        .collect()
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
    let mut index = 0;
    let recorded = dependency_candidates(value);
    let anchorless_keywords = anchorless_dependency_keywords(value, &recorded);
    let tokens = clause_tokens(value);
    let unsupported_range = tokens
        .iter()
        .find(|token| matches!(token.kind, ClauseTokenKind::UnsupportedRange))
        .map(|token| token.range.clone());

    // Copy gaps verbatim, including external spans and malformed candidates.
    for candidate in tokens {
        let ClauseTokenKind::Anchor(Some(anchor)) = candidate.kind else {
            continue;
        };
        let start = candidate.range.start;
        let end = candidate.range.end;
        result.push_str(value.get(index..start).unwrap_or_default());
        if let Some(mapped) = plan.resolve_reference(source, anchor) {
            rewrite_count += u64::from(mapped != anchor);
            result.push_str(&mapped.to_string());
        } else {
            unresolved.push(anchor);
            first_unresolved_range.get_or_insert(start..end);
            result.push_str(value.get(start..end).unwrap_or_default());
        }
        index = end;
    }
    result.push_str(value.get(index..).unwrap_or_default());

    DependencyRewriteReport {
        value: result,
        rewrite_count,
        unresolved,
        first_unresolved_range,
        anchorless_keywords,
        unsupported_range,
    }
}

impl DependencyText<'_> {
    /// Visit every anchor-shaped candidate with its dependency classification.
    fn scan_dependency_tokens(
        &self,
        mut visit: impl FnMut(Range<usize>, DependencyReferenceClassification),
    ) {
        let mut index = 0;
        while let Some((start, end)) = self.next_anchor_candidate(index) {
            visit(start..end, self.classify_dependency_reference(start, end));
            index = end;
        }
    }

    /// Classify an anchor-shaped candidate by dependency context and anchor validity.
    pub(super) fn classify_dependency_reference(
        &self,
        start: usize,
        end: usize,
    ) -> DependencyReferenceClassification {
        if !self.has_anchor_candidate_boundaries(start, end) || self.has_section_sigil(start) {
            return DependencyReferenceClassification::NotDependencyReference;
        }
        let Some(keyword) = self.owning_keyword_before(start) else {
            return DependencyReferenceClassification::NotDependencyReference;
        };
        let separator = self.clause_separator(keyword + DEPENDENCY_KEYWORD.len(), start);
        match separator {
            ClauseSeparator::NotClause => DependencyReferenceClassification::NotDependencyReference,
            ClauseSeparator::Nonlocal => {
                DependencyReferenceClassification::NonlocalReference { keyword }
            }
            ClauseSeparator::Local => self.source.get(start..end).map_or(
                DependencyReferenceClassification::NotDependencyReference,
                |candidate| {
                    parse_anchor(candidate).map_or(
                        DependencyReferenceClassification::InvalidDependencyToken { keyword },
                        |anchor| DependencyReferenceClassification::Reference { anchor, keyword },
                    )
                },
            ),
        }
    }
}

/// Borrowed clause source used by the private context and boundary grammar.
pub(super) struct DependencyText<'a> {
    /// Original text, including any document labels.
    pub(super) source: &'a str,
    /// Compute protected spans at most once per scan, only for ambiguous labels.
    documents: std::cell::OnceCell<Vec<Range<usize>>>,
}

impl<'a> DependencyText<'a> {
    /// Start a scan with no document boundaries computed yet.
    pub(super) const fn new(source: &'a str) -> Self {
        Self {
            source,
            documents: std::cell::OnceCell::new(),
        }
    }
}

#[path = "dependency_text_context.rs"]
mod context;

#[cfg(test)]
#[path = "dependency_text_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dependency_text_scan_tests.rs"]
mod scan_tests;

#[cfg(test)]
#[path = "dependency_keyword_tests.rs"]
mod dependency_keyword_tests;

#[cfg(test)]
#[path = "anchorless_enumeration_tests.rs"]
mod anchorless_enumeration_tests;
