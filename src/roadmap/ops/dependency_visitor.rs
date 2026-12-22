//! Shared dependency traversal for rewrite and export collection.
//!
//! The traversal walks Markdown nodes and hands each run of adjacent text and
//! break nodes to [`visit_text_group`]. Rewriting resolves anchors through a
//! renumber plan and records anchorless keywords for warnings; collection
//! retains every anchor and range but only distinct design-document references
//! for the export adapter. Both share one scanner so they cannot disagree about
//! what a clause contains.

use std::ops::Range;

use markdown::mdast::{Node, Text};

use super::{
    super::{
        RoadmapAnchor,
        model::{RenumberPlan, SourceId},
        source_location::source_locations_at,
    },
    dependency_containers::visit_container_node,
    dependency_external::ExternalReference,
    dependency_group::visit_text_group,
    dependency_text::{ClauseTokenKind, clause_tokens, is_clause_text, rewrite_text_value},
};
use crate::roadmap::{error::RoadmapError, source_location::SourceLocation};

/// One clause token collected during an export traversal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CollectedToken {
    /// A roadmap anchor, valid or malformed.
    Anchor {
        /// Parsed anchor, or `None` for a malformed dependency token.
        anchor: Option<RoadmapAnchor>,
        /// Source location of the text node containing the token.
        location: Option<SourceLocation>,
    },
    /// An external design-document reference.
    External {
        /// Recognized document and internal references.
        external: ExternalReference,
        /// Source location of the reference start.
        location: Option<SourceLocation>,
    },
    /// An unsupported range of internal references such as `H4-H5`.
    UnsupportedRange {
        /// Source location of the range start.
        location: Option<SourceLocation>,
    },
}

/// Select whether the shared dependency visitor rewrites or only collects.
pub(crate) enum DependencyVisitMode<'a> {
    /// Resolve and replace candidates using an existing renumber plan.
    Rewrite {
        /// Source document used for plan resolution.
        source: SourceId,
        /// Document the nodes were parsed from, used to locate diagnostics.
        source_text: Option<&'a str>,
        /// Completed anchor remapping plan.
        plan: &'a RenumberPlan,
        /// Number of changed references accumulated by the traversal.
        rewrite_count: &'a mut u64,
        /// Unresolved anchors accumulated by the traversal.
        unresolved: &'a mut Vec<RoadmapAnchor>,
        /// Location of the first unresolved reference.
        unresolved_location: &'a mut Option<SourceLocation>,
        /// First unsupported internal-reference range error, with an optional location.
        unsupported_range_error: &'a mut Option<RoadmapError>,
        /// Source locations of anchorless keywords found in this rewrite pass.
        anchorless: &'a mut Vec<Option<SourceLocation>>,
    },
    /// Collect tokens and text-node source positions without mutation.
    Collect {
        /// Destination for tokens found during the traversal.
        references: &'a mut Vec<CollectedToken>,
        /// Document the nodes were parsed from, used to locate diagnostics.
        source_text: Option<&'a str>,
        /// Whether nested checkbox items belong to another export item.
        skip_checkbox_items: bool,
    },
}

/// Collect dependency tokens from Markdown nodes without changing them.
///
/// `source_text` is the document the nodes were parsed from. Supplying it keeps
/// a diagnostic on its token when the clause wraps across lines; omitting it
/// falls back to the text node's start.
///
/// Keep the first mention of each document and ordered reference list across
/// the whole item. For example, `RFC 02 G1, RFC-02 G2, RFC-02 G1` yields two
/// requirements, with `G1` before `G2`. Locations do not affect identity.
pub(crate) fn collect_clause_tokens(
    nodes: &[Node],
    source_text: Option<&str>,
    skip_checkbox_items: bool,
) -> Vec<CollectedToken> {
    let mut cloned_nodes = nodes.to_vec();
    let mut references = Vec::new();
    visit_dependency_nodes(
        &mut cloned_nodes,
        &mut DependencyVisitMode::Collect {
            references: &mut references,
            source_text,
            skip_checkbox_items,
        },
    );
    let mut seen = std::collections::HashSet::new();
    references.retain(|token| match token {
        CollectedToken::External { external, .. } => seen.insert(external.clone()),
        CollectedToken::Anchor { .. } | CollectedToken::UnsupportedRange { .. } => true,
    });
    references
}

/// Return the document text a visit mode can use to locate diagnostics.
pub(super) const fn mode_source_text<'a>(mode: &DependencyVisitMode<'a>) -> Option<&'a str> {
    match mode {
        DependencyVisitMode::Rewrite { source_text, .. }
        | DependencyVisitMode::Collect { source_text, .. } => *source_text,
    }
}

/// Visit each Markdown node in order and rewrite eligible text descendants.
///
/// A footnote reference joins the surrounding text run, so `Requires
/// 1.1.1[^note], 1.1.2.` keeps the anchor after the citation. Errors report
/// unresolved dependency anchors from the traversal.
pub(crate) fn visit_dependency_nodes(nodes: &mut [Node], mode: &mut DependencyVisitMode<'_>) {
    // Only adjacent clause nodes can share a run. Every container forms a
    // singleton so its checkbox policy is evaluated independently.
    for group in
        nodes.chunk_by_mut(|left, right| is_clause_text(Some(left)) && is_clause_text(Some(right)))
    {
        if is_clause_text(group.first()) {
            visit_text_group(group, mode);
        } else if let [node] = group
            && !should_skip_checkbox(Some(node), mode)
        {
            visit_container_node(node, mode);
        }
    }
}

/// Skip checked list items when collecting content for their parent item.
const fn should_skip_checkbox(node: Option<&Node>, mode: &DependencyVisitMode<'_>) -> bool {
    matches!(
        (node, mode),
        (
            Some(Node::ListItem(item)),
            DependencyVisitMode::Collect {
                skip_checkbox_items: true,
                ..
            }
        ) if item.checked.is_some()
    )
}

/// Build a collected token from a clause token and its source location.
pub(super) fn collected_token(
    kind: ClauseTokenKind,
    location: Option<SourceLocation>,
) -> CollectedToken {
    match kind {
        ClauseTokenKind::Anchor(anchor) => CollectedToken::Anchor { anchor, location },
        ClauseTokenKind::External(external) => CollectedToken::External { external, location },
        ClauseTokenKind::UnsupportedRange => CollectedToken::UnsupportedRange { location },
    }
}

/// Visit one text node with the same scanner used for mixed hard-break runs.
pub(super) fn visit_single_text(text: &mut Text, mode: &mut DependencyVisitMode<'_>) {
    match mode {
        DependencyVisitMode::Rewrite {
            source,
            source_text,
            plan,
            rewrite_count,
            unresolved,
            unresolved_location,
            unsupported_range_error,
            anchorless,
        } => {
            let report = rewrite_text_value(&text.value, *source, plan);
            let has_unresolved =
                unresolved_location.is_none() && report.first_unresolved_range.is_some();
            let needs_unsupported =
                unsupported_range_error.is_none() && report.unsupported_range.is_some();
            let anchorless_count = report.anchorless_keywords.len();
            let ranges: Vec<_> = report
                .first_unresolved_range
                .iter()
                .filter(|_| has_unresolved)
                .chain(report.anchorless_keywords.iter())
                .chain(
                    report
                        .unsupported_range
                        .iter()
                        .filter(|_| needs_unsupported),
                )
                .cloned()
                .collect();
            let mut locations = source_locations_at(text, *source_text, &ranges).into_iter();
            if has_unresolved {
                **unresolved_location = locations.next().flatten();
            }
            anchorless.extend(locations.by_ref().take(anchorless_count));
            if needs_unsupported {
                **unsupported_range_error =
                    Some(RoadmapError::unsupported_range(locations.next().flatten()));
            }
            unresolved.extend(report.unresolved);
            text.value = report.value;
            **rewrite_count += report.rewrite_count;
        }
        DependencyVisitMode::Collect {
            references,
            source_text,
            ..
        } => {
            let tokens = clause_tokens(&text.value);
            let ranges: Vec<Range<usize>> =
                tokens.iter().map(|token| token.range.clone()).collect();
            let locations = source_locations_at(text, *source_text, &ranges);
            references.extend(
                tokens
                    .into_iter()
                    .zip(locations)
                    .map(|(token, location)| collected_token(token.kind, location)),
            );
        }
    }
}

#[cfg(test)]
#[path = "dependency_visitor_tests.rs"]
mod tests;
