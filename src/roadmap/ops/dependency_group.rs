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
    super::source_location::source_location_at,
    dependency_text::{ClauseToken, ClauseTokenKind, clause_tokens, rewrite_text_value},
    dependency_visitor::{CollectedToken, DependencyVisitMode, mode_source_text},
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
            unsupported_range_location,
        } => {
            let report = rewrite_text_value(&text.value, *source, plan);
            // A recorded range exists exactly when the report found an
            // unresolved anchor, so it alone decides whether to report one.
            if unresolved_location.is_none()
                && let Some(range) = report.first_unresolved_range.clone()
            {
                **unresolved_location = source_location_at(text, *source_text, range);
            }
            if unsupported_range_location.is_none()
                && let Some(range) = report.unsupported_range.clone()
            {
                **unsupported_range_location = source_location_at(text, *source_text, range);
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
            let document = *source_text;
            references.extend(
                clause_tokens(&text.value)
                    .into_iter()
                    .map(|token| collected_token(text, document, token)),
            );
        }
    }
}

/// Build a collected token from a clause token, with its source location.
fn collected_token(text: &Text, source_text: Option<&str>, token: ClauseToken) -> CollectedToken {
    let location = source_location_at(text, source_text, token.range);
    match token.kind {
        ClauseTokenKind::Anchor(anchor) => CollectedToken::Anchor { anchor, location },
        ClauseTokenKind::External(external) => CollectedToken::External { external, location },
        ClauseTokenKind::UnsupportedRange => CollectedToken::UnsupportedRange { location },
    }
}

/// A source text node's span in the flattened inline sequence.
struct TextSegment {
    /// Position within the current sibling group.
    index: usize,
    /// Byte range occupied in the flattened text.
    range: Range<usize>,
}

/// Join a group's text into one string, noting where each text node sits.
///
/// A hard break or footnote reference becomes one space, so `1[^n]2026` does
/// not fuse into a token that spans nodes and is dropped.
fn flatten_text_group(nodes: &[Node]) -> (String, Vec<TextSegment>) {
    let mut flattened = String::new();
    let mut segments = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        match node {
            Node::Text(text) => {
                let start = flattened.len();
                flattened.push_str(&text.value);
                segments.push(TextSegment {
                    index,
                    range: start..flattened.len(),
                });
            }
            Node::Break(_) | Node::FootnoteReference(_) => flattened.push(' '),
            _ => {}
        }
    }
    (flattened, segments)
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
    for token in clause_tokens(flattened) {
        match candidate_text_segment(&token.range, segments) {
            Some((segment_index, local_range)) => {
                visitor.record_token(segment_index, local_range, token.kind);
            }
            None => visitor.record_spanning_token(&token, segments),
        }
    }
}

/// Find the text node containing a whole clause token and its local span.
fn candidate_text_segment(
    candidate: &Range<usize>,
    segments: &[TextSegment],
) -> Option<(usize, Range<usize>)> {
    let segment = segments.iter().find(|segment| {
        candidate.start >= segment.range.start && candidate.end <= segment.range.end
    })?;
    Some((
        segment.index,
        candidate.start - segment.range.start..candidate.end - segment.range.start,
    ))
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
    /// The rewrite path only ever moves anchors. External references and
    /// unsupported ranges are left untouched by rewriting and recorded only by
    /// collection, so the two modes cannot diverge on what is preserved.
    fn record_token(
        &mut self,
        segment_index: usize,
        local_range: Range<usize>,
        kind: ClauseTokenKind,
    ) {
        let Some(Node::Text(text)) = self.nodes.get_mut(segment_index) else {
            return;
        };
        let source_text = mode_source_text(self.mode);
        let location = source_location_at(text, source_text, local_range.clone());
        let is_collect = matches!(self.mode, DependencyVisitMode::Collect { .. });
        match kind {
            ClauseTokenKind::Anchor(anchor) if !is_collect => {
                self.record_rewrite(
                    anchor,
                    ReplacementTarget {
                        segment_index,
                        range: local_range,
                    },
                    location,
                );
            }
            ClauseTokenKind::UnsupportedRange if !is_collect => {
                self.record_unsupported_range(location);
            }
            other => self.collect_token(other, location),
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
        if unsupported_range_location.is_none() {
            **unsupported_range_location = location;
        }
    }

    /// Record a clause token whose span crosses a hard break.
    ///
    /// Only collection needs these. Rewriting edits one node's bytes, and no
    /// anchor contains the space a hard break becomes, so an anchor never
    /// spans nodes. Recording the token at the node where it starts keeps a
    /// wrapped external reference, or a wrapped range diagnostic, from being
    /// silently dropped.
    fn record_spanning_token(&mut self, token: &ClauseToken, segments: &[TextSegment]) {
        let Some(segment) = segments
            .iter()
            .find(|segment| segment.range.contains(&token.range.start))
        else {
            return;
        };
        let local_start = token.range.start - segment.range.start;
        let local_end = segment.range.end - segment.range.start;
        // Rewriting edits one node's bytes and never spans a hard break, so an
        // anchor that crosses nodes is not a rewrite target. An unsupported
        // range that crosses a hard break must still be reported, so record its
        // location even in rewrite mode.
        if matches!(self.mode, DependencyVisitMode::Rewrite { .. }) {
            if matches!(token.kind, ClauseTokenKind::UnsupportedRange)
                && let Some(Node::Text(text)) = self.nodes.get(segment.index)
            {
                let location =
                    source_location_at(text, mode_source_text(self.mode), local_start..local_end);
                self.record_unsupported_range(location);
            }
            return;
        }
        self.record_token(segment.index, local_start..local_end, token.kind.clone());
    }

    /// Record a collected token, ignoring it during rewriting.
    fn collect_token(&mut self, kind: ClauseTokenKind, location: Option<SourceLocation>) {
        let DependencyVisitMode::Collect { references, .. } = self.mode else {
            return;
        };
        match kind {
            ClauseTokenKind::Anchor(anchor) => {
                references.push(CollectedToken::Anchor { anchor, location });
            }
            ClauseTokenKind::External(external) => {
                references.push(CollectedToken::External { external, location });
            }
            ClauseTokenKind::UnsupportedRange => {
                references.push(CollectedToken::UnsupportedRange { location });
            }
        }
    }

    /// Resolve one rewrite candidate or retain it as an unresolved dependency.
    fn record_rewrite(
        &mut self,
        candidate_anchor: Option<crate::roadmap::RoadmapAnchor>,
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
