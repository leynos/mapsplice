//! A per-byte map of which rendered text the dependency collector scans.
//!
//! Export classification decides where a `Requires` clause ends by scanning the
//! paragraph's rendered text. The collector, however, visits only text and
//! hard-break nodes, and it visits each contiguous run as its own group. This
//! module projects both facts onto the rendered string: which bytes came from
//! scanned nodes, and where the scanned groups begin and end. Classification
//! then recognizes a token or keyword only when it lies in scanned text, and a
//! dependency token only when a `Requires` keyword shares its group — exactly
//! the collector's rule, so the two never disagree.

use std::collections::HashMap;

use markdown::mdast::Node;

use super::dependency_text::dependency_keywords;
use crate::roadmap::{
    error::RoadmapResult,
    render::inline::{FormattingEdge, RenderSegment, render_inline_export_segments},
};

/// A per-byte "the collector scans this" mask over a paragraph's rendered text.
///
/// Offsets match [`crate::roadmap::render::inline::render_text`], which whitespace-collapses and
/// trims the same segments, so a byte range from the classifier's scan indexes
/// this mask directly. A byte is scanned only when every rendered byte that produced it
/// came from a text or hard-break node the collector visits.
///
/// The mask records two facts per byte. `scanned` says whether a clause token
/// may be recognized there. `grouped` says whether the byte stays inside the
/// collector's current text run. The two agree for text and for delimiters but
/// diverge for a footnote reference, which the collector folds into its run as
/// whitespace yet which is citation text no token may be read from.
///
/// Beyond the masks, the struct carries a *projection* of the rendered text in
/// which every footnote-marker byte becomes a space. The projection is the same
/// length as the rendered text, so a token found in it has the same offsets as
/// in the rendered text. Scanning the projection matches the collector, which
/// substitutes whitespace for a footnote: `RFC-0002[^note] G1` is the single
/// reference `RFC-0002` with reference `G1`, not a reference stranded before an
/// opaque marker. Classification then agrees with collection about where the
/// clause ends, without reading a document number out of a citation label.
pub(super) struct ScanMask {
    /// Inner byte bounds of each formatting node mapped to its outer bounds.
    wrappers: HashMap<(usize, usize), (usize, usize)>,
    /// `scanned[i]` is true when rendered byte `i` came from scanned nodes.
    scanned: Vec<bool>,
    /// `grouped[i]` is true when rendered byte `i` continues the collector run.
    grouped: Vec<bool>,
    /// `rendered` with each footnote-marker byte replaced by a space.
    projection: String,
    /// Precomputed run identifiers, indexed by rendered byte offset.
    groups: Vec<Option<usize>>,
    /// `citation[i]` is true where rendered byte `i` is a footnote marker.
    ///
    /// A token may span citation bytes — the projection reads them as the
    /// whitespace the collector substitutes — so the scan filter accepts a byte
    /// that is scanned *or* citation, while still rejecting a delimiter.
    citation: Vec<bool>,
}

/// Match whole formatting nodes, including nested emphasis. Whitespace
/// collapse preserves every non-space character in source order, so only
/// these characters need to be aligned to recover marker offsets.
fn formatting_bounds(
    segments: &[RenderSegment],
    rendered: &str,
) -> HashMap<(usize, usize), (usize, usize)> {
    let mut positions = rendered.char_indices().filter(|(_, c)| !c.is_whitespace());
    let mut stack = Vec::new();
    let mut bounds = HashMap::new();
    for segment in segments {
        let count = segment.text.chars().filter(|c| !c.is_whitespace()).count();
        let first = positions
            .by_ref()
            .take(count)
            .fold(None, |first, (offset, _)| first.or(Some(offset)));
        let (Some(edge), Some(start)) = (segment.edge, first) else {
            continue;
        };
        let end = start + segment.text.len();
        match edge {
            FormattingEdge::Open => stack.push((start, end)),
            FormattingEdge::Close => {
                if let Some((opening, inner)) = stack.pop() {
                    bounds.insert((inner, start), (opening, end));
                }
            }
        }
    }
    bounds
}

impl ScanMask {
    /// Expand only a complete node's contents to include its paired markers.
    pub(super) fn enclosing_pair(&self, left: usize, right: usize) -> Option<(usize, usize)> {
        self.wrappers.get(&(left, right)).copied()
    }

    /// Build the mask for a paragraph whose rendered text is `rendered`.
    ///
    /// The returned mask indexes `rendered.trim_start()`, because that is the
    /// string the classifier hands to `clause_tokens`. Leading whitespace the
    /// classifier discards is dropped from the mask too, so the two stay in
    /// step.
    pub(super) fn build(nodes: &[Node], rendered: &str) -> RoadmapResult<Self> {
        let segments = render_inline_export_segments(nodes)?;
        let mut raw = String::new();
        let mut raw_scanned = Vec::new();
        let mut raw_grouped = Vec::new();
        let mut raw_citation = Vec::new();
        for segment in &segments {
            raw.push_str(&segment.text);
            raw_scanned.extend(std::iter::repeat_n(segment.scanned, segment.text.len()));
            raw_grouped.extend(std::iter::repeat_n(segment.grouped, segment.text.len()));
            // A footnote marker is unscanned but still inside its run; that
            // pair is what marks citation bytes, distinct from a delimiter,
            // which is unscanned and ends the run.
            let is_citation = !segment.scanned && segment.grouped;
            raw_citation.extend(std::iter::repeat_n(is_citation, segment.text.len()));
        }
        let (text, scanned) = collapse_with_mask(&raw, &raw_scanned);
        let (_, collapsed_groups) = collapse_with_mask(&raw, &raw_grouped);
        let (_, collapsed_citation) = collapse_with_mask(&raw, &raw_citation);
        // Mask and classifier text must be identical, or token ranges would
        // point at the wrong bytes. Debug builds catch drift between the two
        // whitespace-collapse implementations.
        debug_assert_eq!(
            text, rendered,
            "segments must render exactly the text classification scans",
        );
        let trimmed_start = rendered.len() - rendered.trim_start().len();
        // Replace every citation byte in the collapsed text with a space of the
        // same byte length, so the projection has the rendered offsets while
        // reading a footnote as whitespace the way the collector does. The
        // projection is trimmed like `rendered.trim_start()`, matching the
        // string the classifier hands to `clause_token_ranges`.
        let mut citation = collapsed_citation
            .get(trimmed_start..)
            .unwrap_or_default()
            .to_vec();
        citation.resize(rendered.len().saturating_sub(trimmed_start), false);
        let projection = blank_citation(rendered.trim_start(), &citation);
        let grouped = collapsed_groups
            .get(trimmed_start..)
            .unwrap_or_default()
            .to_vec();
        let mut group = 0;
        let mut previous = false;
        let groups = grouped
            .iter()
            .map(|&flag| {
                if flag && !previous {
                    group += 1;
                }
                previous = flag;
                flag.then_some(group)
            })
            .collect();
        Ok(Self {
            wrappers: formatting_bounds(&segments, rendered.trim_start()),
            scanned: scanned.get(trimmed_start..).unwrap_or_default().to_vec(),
            grouped,
            groups,
            projection,
            citation,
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

    /// Return whether every byte in `range` is scanned text or a citation.
    ///
    /// A token found in the projection may span footnote-marker bytes, which
    /// read as whitespace there but are not scanned. Accepting them lets
    /// `RFC-0002[^note] G1` stay one reference. A delimiter or code-span byte is
    /// neither scanned nor citation, so it is still rejected and cannot
    /// contribute to a dependency.
    fn is_token_text(&self, range: std::ops::Range<usize>) -> bool {
        if range.is_empty() {
            return false;
        }
        let start = range.start;
        let end = range.end;
        (start..end).all(|index| {
            self.scanned.get(index).copied().unwrap_or(false)
                || self.citation.get(index).copied().unwrap_or(false)
        })
    }

    /// Return whether every byte in `range` came from an unscanned delimiter.
    ///
    /// A real `Strong` node renders its `**` markers as masked delimiter runs,
    /// while escaped source renders them as literal text inside a scanned run.
    /// The two are visually identical after rendering, so this provenance is the
    /// only way to tell a real bold label from literal asterisks. A footnote is
    /// unscanned but still grouped, so it is excluded here: it is citation text,
    /// never a delimiter.
    pub(super) fn is_delimiter(&self, range: std::ops::Range<usize>) -> bool {
        !range.is_empty()
            && self.scanned.get(range.clone()).is_some_and(|slice| {
                slice.iter().all(|scanned| !*scanned)
                    && self
                        .grouped
                        .get(range)
                        .is_some_and(|grouped| grouped.iter().all(|flag| !*flag))
            })
    }

    /// Return the ranges of clause tokens the collector actually records.
    ///
    /// Tokens are found in the projection, where a footnote reads as a space,
    /// so a reference list on the far side of a citation is one reference, just
    /// as the collector sees it, rather than a reference stranded before an
    /// opaque marker. The projection keeps the rendered offsets, so the ranges
    /// index the rendered text directly.
    ///
    /// The collector only records a token when its bytes are scanned and a
    /// `Requires` keyword shares its text group. Filtering by scan keeps a
    /// document number out of a footnote label even though the label stays in
    /// the group; filtering by group keeps a reference stranded after formatted
    /// text, or one inside a code span, from being treated as a dependency.
    ///
    /// Keyword offsets are computed once and reused, so a clause with many
    /// references stays linear rather than rescanning the paragraph per token.
    pub(super) fn clause_token_ranges(
        &self,
        text: &str,
        keywords: &[usize],
    ) -> Vec<std::ops::Range<usize>> {
        debug_assert_eq!(
            text.len(),
            self.projection.len(),
            "projection must keep the rendered offsets",
        );
        super::clause_tokens(&self.projection)
            .into_iter()
            .map(|token| token.range)
            .filter(|range| {
                self.is_token_text(range.clone()) && self.has_leading_keyword(keywords, range.start)
            })
            .collect()
    }

    /// Return the offsets of `Requires` keywords the collector treats as clauses.
    ///
    /// A keyword only counts at a word boundary and in a scanned group, so a
    /// `Requires` inside a code span is prose rather than a clause boundary.
    pub(super) fn clause_keyword_offsets(&self, text: &str) -> Vec<usize> {
        dependency_keywords(text)
            .into_iter()
            .filter(|range| self.is_scanned(range.clone()))
            .map(|range| range.start)
            .collect()
    }

    /// Return whether one of `keywords` precedes `index` within its scanned group.
    ///
    /// The keyword must come before the token, not merely share its group. A
    /// group such as ` ADR-0003 Requires RFC-0004.` can hold a keyword that
    /// opens a later clause; a token before that keyword belongs to an earlier
    /// clause that the collector never enters, so counting it would export the
    /// token as a dependency while its prose was discarded.
    fn has_leading_keyword(&self, keywords: &[usize], index: usize) -> bool {
        let Some(group) = self.groups.get(index).copied().flatten() else {
            return false;
        };
        let earlier = keywords.partition_point(|&keyword| keyword < index);
        earlier
            .checked_sub(1)
            .and_then(|position| keywords.get(position))
            .is_some_and(|&offset| self.groups.get(offset).copied().flatten() == Some(group))
    }
}

/// Replace every byte flagged in `citation` with a space of the same length.
///
/// The result has the same byte offsets as `text`, so a token found in it
/// indexes `text` unchanged. It must only be called with `text` and a mask of
/// equal length; a mismatch leaves the extra bytes untouched.
fn blank_citation(text: &str, citation: &[bool]) -> String {
    let mut blanked = String::with_capacity(text.len());
    for (index, character) in text.char_indices() {
        if citation.get(index).copied().unwrap_or(false) {
            // Preserve byte length for multibyte characters so later offsets
            // still line up; a marker's bytes are ASCII, but this stays total.
            for _ in 0..character.len_utf8() {
                blanked.push(' ');
            }
        } else {
            blanked.push(character);
        }
    }
    blanked
}

/// Collapse whitespace exactly like [`crate::roadmap::render::inline::render_text`] while carrying
/// the mask.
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
