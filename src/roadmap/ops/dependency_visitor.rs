//! Shared dependency traversal for rewrite and export collection.

use std::ops::Range;

use markdown::mdast::{Node, Text};

use super::{
    super::{
        RoadmapAnchor,
        anchor::zero_component_level,
        model::{RenumberPlan, SourceId},
        source_location::source_locations_at,
    },
    dependency_locations::locate_group_placements,
    dependency_text::{
        DependencyCandidate,
        anchorless_dependency_keywords,
        dependency_candidates,
        rewrite_text_value,
    },
    dependency_text_group::{
        SegmentCandidate,
        TextSegment,
        candidate_text_segment,
        collect_group_candidates,
        flatten_text_group,
    },
    dependency_walker::visit_dependency_nodes,
};
use crate::roadmap::source_location::SourceLocation;

/// A dependency candidate and the Markdown source position of its text node.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CollectedDependency {
    /// Parsed anchor, or `None` for a malformed dependency token.
    pub(crate) anchor: Option<RoadmapAnchor>,
    /// First zero descendant for a malformed token, named by its level.
    pub(crate) zero_component: Option<&'static str>,
    /// Source location of the text node containing the candidate.
    pub(crate) location: Option<SourceLocation>,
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
        /// Source locations of anchorless keywords found in this rewrite pass.
        anchorless: &'a mut Vec<Option<SourceLocation>>,
    },
    /// Collect candidates and text-node source positions without mutation.
    Collect {
        /// Destination for candidates found during the traversal.
        references: &'a mut Vec<CollectedDependency>,
        /// Document the nodes were parsed from, used to locate diagnostics.
        source_text: Option<&'a str>,
        /// Whether nested checkbox items belong to another export item.
        skip_checkbox_items: bool,
    },
}

/// Collect dependency candidates from Markdown nodes without changing them.
///
/// `source_text` is the document the nodes were parsed from. Supplying it keeps
/// a diagnostic on its token when the clause wraps across lines; omitting it
/// falls back to the text node's start.
pub(crate) fn collect_dependencies(
    nodes: &[Node],
    source_text: Option<&str>,
    skip_checkbox_items: bool,
) -> Vec<CollectedDependency> {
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
    references
}

/// Return the document text a visit mode can use to locate diagnostics.
const fn mode_source_text<'a>(mode: &DependencyVisitMode<'a>) -> Option<&'a str> {
    match mode {
        DependencyVisitMode::Rewrite { source_text, .. }
        | DependencyVisitMode::Collect { source_text, .. } => *source_text,
    }
}

/// Skip checked list items when collecting content for their parent item.
pub(super) const fn should_skip_checkbox(
    node: Option<&Node>,
    mode: &DependencyVisitMode<'_>,
) -> bool {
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

/// Visit adjacent text and hard-break nodes as one whitespace-normalized run.
///
/// Markdown represents a hard line break as a separate node, so combining the
/// run keeps dependency clauses consistent with soft-wrapped paragraphs.
pub(super) fn visit_text_group(nodes: &mut [Node], mode: &mut DependencyVisitMode<'_>) {
    if let [Node::Text(text)] = nodes {
        visit_single_text(text, mode);
        return;
    }

    let (flattened, segments) = flatten_text_group(nodes);
    let node_count = nodes.len();
    let mut visitor = TextGroupVisitor {
        nodes,
        replacements: vec![Vec::new(); node_count],
        mode,
    };
    record_group_candidates(&mut visitor, &flattened, &segments);
    visitor.apply_replacements();
}

/// Name a zero component below the phase for a malformed dependency token.
fn malformed_zero_component(
    anchor: Option<&RoadmapAnchor>,
    raw: Option<&str>,
) -> Option<&'static str> {
    if anchor.is_none() {
        raw.and_then(zero_component_level)
    } else {
        None
    }
}

/// Record candidates and, only when rewriting, anchorless keywords for one group.
fn record_group_candidates(
    visitor: &mut TextGroupVisitor<'_, '_, '_>,
    flattened: &str,
    segments: &[TextSegment],
) {
    let (recorded, placed) = collect_group_candidates(flattened, segments);
    let candidate_locations = locate_placed_candidates(visitor, &placed);
    record_placed_candidates(visitor, flattened, placed, candidate_locations);
    if matches!(visitor.mode, DependencyVisitMode::Rewrite { .. }) {
        record_anchorless_keywords(visitor, flattened, &recorded, segments);
    }
}

/// Resolve source locations for collected candidates at their text nodes.
fn locate_placed_candidates(
    visitor: &TextGroupVisitor<'_, '_, '_>,
    candidates: &[SegmentCandidate],
) -> Vec<Option<SourceLocation>> {
    let placements: Vec<Option<(usize, Range<usize>)>> = candidates
        .iter()
        .map(|candidate| Some((candidate.segment_index, candidate.local_range.clone())))
        .collect();
    locate_group_placements(visitor.nodes, mode_source_text(visitor.mode), &placements)
}

/// Record resolved candidates that map wholly to individual text nodes.
fn record_placed_candidates(
    visitor: &mut TextGroupVisitor<'_, '_, '_>,
    flattened: &str,
    candidates: Vec<SegmentCandidate>,
    locations: Vec<Option<SourceLocation>>,
) {
    for (candidate, location) in candidates.into_iter().zip(locations) {
        let zero_component = malformed_zero_component(
            candidate.candidate.anchor.as_ref(),
            flattened.get(candidate.candidate.range),
        );
        visitor.record_candidate(
            CollectedDependency {
                anchor: candidate.candidate.anchor,
                zero_component,
                location,
            },
            ReplacementTarget {
                segment_index: candidate.segment_index,
                range: candidate.local_range,
            },
        );
    }
}

/// Resolve and record rewrite-only anchorless keywords in one flattened group.
fn record_anchorless_keywords(
    visitor: &mut TextGroupVisitor<'_, '_, '_>,
    flattened: &str,
    recorded: &[DependencyCandidate],
    segments: &[TextSegment],
) {
    let placements = anchorless_keyword_placements(flattened, recorded, segments);
    let locations =
        locate_group_placements(visitor.nodes, mode_source_text(visitor.mode), &placements);
    visitor.record_anchorless_locations(locations);
}

/// Map anchorless keywords to the text nodes that own them, if any.
fn anchorless_keyword_placements(
    flattened: &str,
    recorded: &[DependencyCandidate],
    segments: &[TextSegment],
) -> Vec<Option<(usize, Range<usize>)>> {
    anchorless_dependency_keywords(flattened, recorded)
        .iter()
        .map(|keyword| candidate_text_segment(keyword, segments))
        .collect()
}

/// Visitor state for a flattened adjacent-text group.
struct TextGroupVisitor<'nodes, 'mode, 'context> {
    /// Mutable Markdown nodes in the adjacent text group being visited.
    nodes: &'nodes mut [Node],
    /// Replacements collected by source node index.
    replacements: Vec<Vec<(Range<usize>, String)>>,
    /// Collector or rewrite policy for this traversal.
    mode: &'mode mut DependencyVisitMode<'context>,
}

/// Source segment and byte range targeted by a dependency rewrite.
struct ReplacementTarget {
    /// Index of the owning text node in the visited group.
    segment_index: usize,
    /// Byte range occupied by the dependency token in that text node.
    range: Range<usize>,
}

impl TextGroupVisitor<'_, '_, '_> {
    /// Collect a candidate or record its rewrite outcome at its source node.
    fn record_candidate(&mut self, candidate: CollectedDependency, target: ReplacementTarget) {
        match self.mode {
            DependencyVisitMode::Rewrite { .. } => {
                self.record_rewrite(candidate.anchor, target, candidate.location);
            }
            DependencyVisitMode::Collect { references, .. } => {
                references.push(candidate);
            }
        }
    }

    /// Resolve one rewrite candidate or retain it as an unresolved dependency.
    fn record_rewrite(
        &mut self,
        candidate_anchor: Option<RoadmapAnchor>,
        target: ReplacementTarget,
        location: Option<SourceLocation>,
    ) {
        let DependencyVisitMode::Rewrite {
            source,
            plan,
            rewrite_count,
            unresolved,
            unresolved_location,
            ..
        } = self.mode
        else {
            return;
        };
        let Some(anchor) = candidate_anchor else {
            return;
        };
        if let Some(mapped) = plan.resolve_reference(*source, anchor) {
            **rewrite_count += u64::from(mapped != anchor);
            if mapped != anchor
                && let Some(replacement_group) = self.replacements.get_mut(target.segment_index)
            {
                replacement_group.push((target.range, mapped.to_string()));
            }
        } else {
            unresolved.push(anchor);
            if (**unresolved_location).is_none() {
                **unresolved_location = location;
            }
        }
    }

    /// Record source locations for anchorless keywords in a flattened group.
    fn record_anchorless_locations(&mut self, locations: Vec<Option<SourceLocation>>) {
        if let DependencyVisitMode::Rewrite { anchorless, .. } = self.mode {
            anchorless.extend(locations);
        }
    }

    /// Apply collected replacements from right to left in each source segment.
    fn apply_replacements(&mut self) {
        for (index, ranges) in self.replacements.iter_mut().enumerate() {
            if let Some(Node::Text(text)) = self.nodes.get_mut(index) {
                apply_text_replacements(text, ranges);
            }
        }
    }
}

/// Apply one text node's replacements from right to left.
fn apply_text_replacements(text: &mut Text, replacements: &mut Vec<(Range<usize>, String)>) {
    replacements.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, replacement) in replacements.drain(..) {
        text.value.replace_range(range, &replacement);
    }
}

/// Visit one text node with the same scanner used for mixed hard-break runs.
fn visit_single_text(text: &mut Text, mode: &mut DependencyVisitMode<'_>) {
    match mode {
        DependencyVisitMode::Rewrite {
            source,
            source_text,
            plan,
            rewrite_count,
            unresolved,
            unresolved_location,
            anchorless,
        } => {
            let report = rewrite_text_value(&text.value, *source, plan);
            // A recorded range exists exactly when the report found an
            // unresolved anchor, so it alone decides whether to report one.
            let has_unresolved =
                unresolved_location.is_none() && report.first_unresolved_range.is_some();
            let mut ranges =
                Vec::with_capacity(report.anchorless_keywords.len() + usize::from(has_unresolved));
            if has_unresolved && let Some(range) = report.first_unresolved_range.as_ref() {
                ranges.push(range.clone());
            }
            ranges.extend(report.anchorless_keywords.iter().cloned());
            let mut locations = source_locations_at(text, *source_text, &ranges).into_iter();
            if has_unresolved {
                **unresolved_location = locations.next().flatten();
            }
            anchorless.extend(locations);
            unresolved.extend(report.unresolved);
            text.value = report.value;
            **rewrite_count += report.rewrite_count;
        }
        DependencyVisitMode::Collect {
            references,
            source_text,
            ..
        } => {
            let candidates = dependency_candidates(&text.value);
            let ranges: Vec<Range<usize>> = candidates
                .iter()
                .map(|candidate| candidate.range.clone())
                .collect();
            let locations = source_locations_at(text, *source_text, &ranges);
            references.extend(candidates.into_iter().zip(locations).map(
                |(candidate, location)| {
                    let zero_component = malformed_zero_component(
                        candidate.anchor.as_ref(),
                        text.value.get(candidate.range),
                    );
                    CollectedDependency {
                        anchor: candidate.anchor,
                        zero_component,
                        location,
                    }
                },
            ));
        }
    }
}

#[cfg(test)]
#[path = "dependency_visitor_tests.rs"]
mod tests;
