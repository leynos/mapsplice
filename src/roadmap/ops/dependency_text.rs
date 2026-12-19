//! Dependency-clause text scanning for roadmap anchor rewrites.

use std::ops::Range;

use markdown::mdast::Node;

use super::super::{model::RenumberPlan, parse_anchor};
use crate::roadmap::{
    RoadmapAnchor,
    external_dependency::is_nonlocal_reference_context,
    model::SourceId,
};

/// Dependency keyword that introduces a dependency clause.
const DEPENDENCY_KEYWORD: &str = "Requires";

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
    scan_dependency_tokens(value, |range, classification| {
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

/// Find every boundary-delimited dependency keyword occurrence in a text value.
pub(crate) fn dependency_keywords(value: &str) -> Vec<Range<usize>> {
    value
        .match_indices(DEPENDENCY_KEYWORD)
        .filter(|&(position, _)| is_keyword_boundary(value, position, DEPENDENCY_KEYWORD.len()))
        .map(|(position, _)| position..position + DEPENDENCY_KEYWORD.len())
        .collect()
}

/// Find the keyword occurrences that own a non-local document or project citation.
pub(crate) fn nonlocal_reference_owners(value: &str) -> Vec<Range<usize>> {
    let mut owners = Vec::new();
    scan_dependency_tokens(value, |_, classification| {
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

    for candidate in recorded {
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
        anchorless_keywords,
    }
}

/// Visit every anchor-shaped candidate with its dependency classification.
fn scan_dependency_tokens(
    value: &str,
    mut visit: impl FnMut(Range<usize>, DependencyReferenceClassification),
) {
    let mut index = 0;
    while let Some((start, end)) = next_anchor_candidate(value, index) {
        visit(start..end, classify_dependency_reference(value, start, end));
        index = end;
    }
}

/// Classify an anchor-shaped candidate by dependency context and anchor validity.
fn classify_dependency_reference(
    value: &str,
    start: usize,
    end: usize,
) -> DependencyReferenceClassification {
    if !has_anchor_candidate_boundaries(value, start, end) || has_section_sigil(value, start) {
        return DependencyReferenceClassification::NotDependencyReference;
    }
    let Some(keyword) = owning_keyword_before(value, start) else {
        return DependencyReferenceClassification::NotDependencyReference;
    };
    let separator = clause_separator(value, keyword + DEPENDENCY_KEYWORD.len(), start);
    match separator {
        ClauseSeparator::NotClause => DependencyReferenceClassification::NotDependencyReference,
        ClauseSeparator::Nonlocal => {
            DependencyReferenceClassification::NonlocalReference { keyword }
        }
        ClauseSeparator::Local => value.get(start..end).map_or(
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

/// Return the latest keyword before a candidate when it is boundary-delimited.
fn owning_keyword_before(value: &str, start: usize) -> Option<usize> {
    let position = latest_keyword_before(value, start, DEPENDENCY_KEYWORD)?;
    is_keyword_boundary(value, position, DEPENDENCY_KEYWORD.len()).then_some(position)
}

/// Return whether the candidate span has standalone anchor boundaries.
fn has_anchor_candidate_boundaries(value: &str, start: usize, end: usize) -> bool {
    let bytes = value.as_bytes();
    bytes
        .get(start)
        .is_some_and(|byte| is_anchor_start(bytes, start, *byte))
        && is_anchor_end(bytes, end)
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

/// Classify the text between a keyword and an anchor candidate as a separator.
fn clause_separator(value: &str, after_keyword: usize, anchor_start: usize) -> ClauseSeparator {
    let Some(between) = value.get(after_keyword..anchor_start) else {
        return ClauseSeparator::NotClause;
    };
    if has_dependency_clause_terminator(between) {
        return ClauseSeparator::NotClause;
    }
    if !between.contains(':') && !between.chars().any(char::is_whitespace) {
        return ClauseSeparator::NotClause;
    }
    if is_nonlocal_reference_context(between) {
        ClauseSeparator::Nonlocal
    } else {
        ClauseSeparator::Local
    }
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

/// Find the next anchor-shaped token with leading and trailing boundaries.
fn next_anchor_candidate(value: &str, start_at: usize) -> Option<(usize, usize)> {
    let bytes = value.as_bytes();
    let mut start = start_at;

    while let Some(byte) = bytes.get(start) {
        if is_anchor_start(bytes, start, *byte) {
            let end = consume_anchor(bytes, start);
            if is_anchor_end(bytes, end) {
                return Some((start, end));
            }
        }
        start += 1;
    }

    None
}

/// Return whether an anchor candidate ends before another alphanumeric byte.
fn is_anchor_end(bytes: &[u8], end: usize) -> bool {
    !bytes.get(end).is_some_and(u8::is_ascii_alphanumeric)
}

/// Return whether a byte can start an anchor candidate.
fn is_anchor_start(bytes: &[u8], start: usize, byte: u8) -> bool {
    byte.is_ascii_digit()
        && !bytes
            .get(start.wrapping_sub(1))
            .is_some_and(u8::is_ascii_alphanumeric)
}

/// Consume a dotted numeric anchor candidate from its starting byte.
fn consume_anchor(bytes: &[u8], start: usize) -> usize {
    let mut end = consume_digits(bytes, start);
    while has_dot_digit(bytes, end) {
        end = consume_digits(bytes, end + 1);
    }
    end
}

/// Consume consecutive ASCII digits.
fn consume_digits(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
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
#[path = "dependency_keyword_tests.rs"]
mod dependency_keyword_tests;

#[cfg(test)]
#[path = "anchorless_enumeration_tests.rs"]
mod anchorless_enumeration_tests;
