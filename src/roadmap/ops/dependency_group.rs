//! Rewriting and collection over a run of adjacent text and break nodes.
//!
//! Markdown keeps a hard line break in its own node, so a dependency clause that
//! wraps across lines is a run of text and break nodes rather than one node.
//! This module flattens such a run, finds clause tokens in it, and either
//! rewrites the anchors or records every token for export. It was split out of
//! `dependency_visitor.rs` to keep each module below the repository's file-size
//! limit as external-reference collection was added.

use std::ops::Range;

use markdown::mdast::{Node, Text};

use super::{
    super::RoadmapAnchor,
    dependency_locations::locate_group_ranges,
    dependency_text::{
        ClauseToken,
        ClauseTokenKind,
        anchorless_dependency_keywords,
        clause_tokens,
        dependency_candidates,
    },
    dependency_text_group::{TextSegment, candidate_text_segment, flatten_text_group},
    dependency_visitor::{
        DependencyVisitMode,
        collected_token,
        mode_source_text,
        visit_single_text,
    },
};
use crate::roadmap::source_location::SourceLocation;

/// Visit adjacent text and hard-break nodes as one whitespace-normalized run.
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
    record_group_tokens(&mut visitor, &flattened, &segments);
    visitor.apply_replacements();
}

/// Record each clause token found in the flattened run.
///
/// A token inside one text node is recorded there. A token that crosses a hard
/// break, such as `RFC-0002` broken before `G1`, is handed to the collector,
/// which reads the whole flattened span; only rewriting needs whole-node
/// containment, because it edits a single node's bytes.
fn record_group_tokens(
    visitor: &mut TextGroupVisitor<'_, '_, '_>,
    flattened: &str,
    segments: &[TextSegment],
) {
    let mut contained = Vec::new();
    let mut spanning = Vec::new();
    for token in clause_tokens(flattened) {
        match candidate_text_segment(&token.range, segments) {
            Some((segment_index, local_range)) => {
                contained.push((token.kind, segment_index, local_range));
            }
            None => spanning.push(token),
        }
    }

    let mut requests: Vec<(usize, Range<usize>)> = contained
        .iter()
        .map(|(_, segment_index, local_range)| (*segment_index, local_range.clone()))
        .collect();
    let anchorless_placements = if matches!(visitor.mode, DependencyVisitMode::Rewrite { .. }) {
        let recorded: Vec<_> = dependency_candidates(flattened)
            .into_iter()
            .filter(|candidate| candidate_text_segment(&candidate.range, segments).is_some())
            .collect();
        let anchorless = anchorless_dependency_keywords(flattened, &recorded);
        let placements: Vec<Option<(usize, Range<usize>)>> = anchorless
            .iter()
            .map(|keyword| candidate_text_segment(keyword, segments))
            .collect();
        requests.extend(placements.iter().flatten().cloned());
        Some(placements)
    } else {
        None
    };
    let spanning_requests: Vec<Option<(usize, Range<usize>)>> = spanning
        .iter()
        .map(|token| spanning_request(token, segments, visitor.mode))
        .collect();
    requests.extend(spanning_requests.iter().flatten().cloned());

    let mut locations =
        locate_group_ranges(visitor.nodes, mode_source_text(visitor.mode), &requests).into_iter();
    for (kind, segment_index, local_range) in contained {
        let location = locations.next().flatten();
        let target = ReplacementTarget {
            segment_index,
            range: local_range,
        };
        visitor.record_token(target, kind, location);
    }
    if let Some(placements) = anchorless_placements {
        let keyword_locations = placements
            .into_iter()
            .map(|placement| placement.and_then(|_| locations.next().flatten()))
            .collect();
        visitor.record_anchorless_locations(keyword_locations);
    }
    for (token, request) in spanning.into_iter().zip(spanning_requests) {
        let location = request.and_then(|_| locations.next().flatten());
        visitor.record_spanning_token(&token, location);
    }
}

/// Return the location request for a clause token that crosses text nodes.
///
/// Collection records such a token at its starting node. Rewriting edits one
/// node's bytes and never spans a hard break, so only an unsupported range
/// still needs a location so the edit can reject it.
fn spanning_request(
    token: &ClauseToken,
    segments: &[TextSegment],
    mode: &DependencyVisitMode<'_>,
) -> Option<(usize, Range<usize>)> {
    let should_locate = matches!(mode, DependencyVisitMode::Collect { .. })
        || matches!(token.kind, ClauseTokenKind::UnsupportedRange);
    if !should_locate {
        return None;
    }
    let segment = segments
        .iter()
        .find(|segment| segment.range.contains(&token.range.start))?;
    let local_start = token.range.start - segment.range.start;
    let local_end = segment.range.end - segment.range.start;
    Some((segment.index, local_start..local_end))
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
    /// Collect a token or record its rewrite outcome at its source node.
    ///
    /// The rewrite path only moves anchors. External references and
    /// unsupported ranges are left untouched by rewriting and recorded only by
    /// collection, so the two modes cannot diverge on what is preserved.
    fn record_token(
        &mut self,
        target: ReplacementTarget,
        kind: ClauseTokenKind,
        location: Option<SourceLocation>,
    ) {
        if matches!(self.mode, DependencyVisitMode::Rewrite { .. }) {
            match kind {
                ClauseTokenKind::Anchor(anchor) => {
                    self.record_rewrite(anchor, target, location);
                }
                ClauseTokenKind::External(_) => {}
                ClauseTokenKind::UnsupportedRange => self.record_unsupported_range(location),
            }
            return;
        }
        if let DependencyVisitMode::Collect { references, .. } = self.mode {
            references.push(collected_token(kind, location));
        }
    }

    /// Record a token whose span crosses a hard break at its starting node.
    fn record_spanning_token(&mut self, token: &ClauseToken, location: Option<SourceLocation>) {
        if matches!(self.mode, DependencyVisitMode::Rewrite { .. }) {
            if matches!(token.kind, ClauseTokenKind::UnsupportedRange) {
                self.record_unsupported_range(location);
            }
            return;
        }
        if let DependencyVisitMode::Collect { references, .. } = self.mode {
            references.push(collected_token(token.kind.clone(), location));
        }
    }

    /// Record the first unsupported range location during rewriting.
    const fn record_unsupported_range(&mut self, location: Option<SourceLocation>) {
        let DependencyVisitMode::Rewrite {
            unsupported_range_location,
            ..
        } = self.mode
        else {
            return;
        };
        if (**unsupported_range_location).is_none() {
            **unsupported_range_location = location;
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
