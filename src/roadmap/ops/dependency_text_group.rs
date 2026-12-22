//! Flattening of adjacent dependency text nodes.
//!
//! Markdown represents a hard line break as its own node, so the dependency
//! visitor joins a run of text, break, and footnote-reference nodes into one
//! whitespace-normalized string before scanning it. This module owns that
//! flattening and the mapping of flattened byte ranges back to the text node
//! that contains them.

use std::ops::Range;

use markdown::mdast::Node;

use super::dependency_text::{DependencyCandidate, dependency_candidates};

/// A source text node's span in the flattened inline sequence.
pub(super) struct TextSegment {
    /// Position within the current sibling group.
    pub(super) index: usize,
    /// Byte range occupied in the flattened text.
    pub(super) range: Range<usize>,
}

/// Join a group's text into one string, noting where each text node sits.
///
/// A break or footnote reference becomes one space, so `1[^n]2026` does not
/// fuse into a token that spans nodes and is dropped.
pub(super) fn flatten_text_group(nodes: &[Node]) -> (String, Vec<TextSegment>) {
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

/// Find the text node containing a whole dependency token and its local span.
pub(super) fn candidate_text_segment(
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

/// One dependency candidate that lies wholly inside a single text node.
pub(super) struct SegmentCandidate {
    /// Scanned candidate carrying its flattened and local byte ranges.
    pub(super) candidate: DependencyCandidate,
    /// Index of the owning text node in the visited sibling group.
    pub(super) segment_index: usize,
    /// Byte range occupied by the candidate in its own text node.
    pub(super) local_range: Range<usize>,
}

/// Dependency tokens that fit wholly inside one text node, alongside their owner.
pub(super) fn collect_group_candidates(
    flattened: &str,
    segments: &[TextSegment],
) -> (Vec<DependencyCandidate>, Vec<SegmentCandidate>) {
    let mut recorded = Vec::new();
    let mut placed = Vec::new();
    for candidate in dependency_candidates(flattened) {
        let Some((segment_index, local_range)) = candidate_text_segment(&candidate.range, segments)
        else {
            continue;
        };
        recorded.push(candidate.clone());
        placed.push(SegmentCandidate {
            candidate,
            segment_index,
            local_range,
        });
    }
    (recorded, placed)
}
