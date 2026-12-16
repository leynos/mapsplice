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

use markdown::mdast::Node;

use super::text::render_text_segments;
use crate::error::Result;

/// The dependency keyword that opens a `Requires` clause.
///
/// Classification and the scan mask share this spelling so a change to the
/// keyword cannot leave them disagreeing about where a clause begins.
pub(super) const REQUIRES_KEYWORD: &str = "Requires";

/// Return whether `text[start..end]` is a whole-word occurrence of `keyword`.
///
/// A keyword only counts when it is not preceded or followed by an ASCII
/// alphanumeric, so `Requires` inside `Required` or `XRequires` is not a clause.
/// Both sides are checked, matching the collector's word-boundary rule.
pub(super) fn is_whole_word(text: &str, start: usize, end: usize) -> bool {
    !text
        .get(..start)
        .and_then(|prefix| prefix.chars().next_back())
        .is_some_and(|character| character.is_ascii_alphanumeric())
        && !text
            .get(end..)
            .and_then(|suffix| suffix.chars().next())
            .is_some_and(|character| character.is_ascii_alphanumeric())
}

/// A per-byte "the collector scans this" mask over a paragraph's rendered text.
///
/// Offsets match [`super::text::render_text`], which whitespace-collapses and
/// trims the same segments, so a byte range from the classifier's scan indexes
/// this mask directly. A byte is scanned only when every rendered byte that produced it
/// came from a text or hard-break node the collector visits.
///
/// The mask records two facts per byte. `scanned` says whether a clause token
/// may be recognized there. `grouped` says whether the byte stays inside the
/// collector's current text run. The two agree for text and for delimiters but
/// diverge for a footnote reference, which the collector folds into its run as
/// whitespace yet which is citation text no token may be read from.
pub(super) struct ScanMask {
    /// `scanned[i]` is true when rendered byte `i` came from scanned nodes.
    scanned: Vec<bool>,
    /// `grouped[i]` is true when rendered byte `i` continues the collector run.
    grouped: Vec<bool>,
}

impl ScanMask {
    /// Build the mask for a paragraph whose rendered text is `rendered`.
    ///
    /// The returned mask indexes `rendered.trim_start()`, because that is the
    /// string the classifier hands to `clause_tokens`. Leading whitespace the
    /// classifier discards is dropped from the mask too, so the two stay in
    /// step.
    pub(super) fn build(nodes: &[Node], rendered: &str) -> Result<Self> {
        let segments = render_text_segments(nodes)?;
        let mut raw = String::new();
        let mut raw_scanned = Vec::new();
        let mut raw_grouped = Vec::new();
        for segment in &segments {
            raw.push_str(&segment.text);
            raw_scanned.extend(std::iter::repeat_n(segment.scanned, segment.text.len()));
            raw_grouped.extend(std::iter::repeat_n(segment.grouped, segment.text.len()));
        }
        let (text, scanned) = collapse_with_mask(&raw, &raw_scanned);
        let (_, grouped) = collapse_with_mask(&raw, &raw_grouped);
        // Mask and classifier text must be identical, or token ranges would
        // point at the wrong bytes. Debug builds catch drift between the two
        // whitespace-collapse implementations.
        debug_assert_eq!(
            text, rendered,
            "segments must render exactly the text classification scans",
        );
        let trimmed_start = rendered.len() - rendered.trim_start().len();
        Ok(Self {
            scanned: scanned.get(trimmed_start..).unwrap_or_default().to_vec(),
            grouped: grouped.get(trimmed_start..).unwrap_or_default().to_vec(),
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

    /// Return the bounds of the collector run that contains `index`.
    ///
    /// The collector visits each contiguous run of text, break, and footnote
    /// nodes as one group, so a token and its `Requires` keyword are only
    /// related when they fall in the same group. This finds the group boundaries
    /// around a byte from the `grouped` mask, which keeps footnote bytes inside
    /// the run even though no token is read from them.
    fn group_bounds(&self, index: usize) -> Option<std::ops::Range<usize>> {
        if !self.grouped.get(index).copied().unwrap_or(false) {
            return None;
        }
        let mut start = index;
        while start > 0 && self.grouped.get(start - 1).copied().unwrap_or(false) {
            start -= 1;
        }
        let mut end = index;
        while self.grouped.get(end).copied().unwrap_or(false) {
            end += 1;
        }
        Some(start..end)
    }

    /// Return the ranges of clause tokens the collector actually records.
    ///
    /// A rendered scan finds token-shaped text anywhere, but the collector only
    /// records a token when its bytes are scanned and a `Requires` keyword shares
    /// its text group. Filtering by scan keeps a document number out of a
    /// footnote label even though the label stays in the group; filtering by
    /// group keeps a reference stranded after formatted text, or one inside a
    /// code span, from being treated as a dependency.
    ///
    /// Keyword offsets are computed once and reused, so a clause with many
    /// references stays linear rather than rescanning the paragraph per token.
    pub(super) fn clause_token_ranges(&self, text: &str) -> Vec<std::ops::Range<usize>> {
        let keywords = self.clause_keyword_offsets(text);
        super::super::ops::clause_tokens(text)
            .into_iter()
            .map(|token| token.range)
            .filter(|range| {
                self.is_scanned(range.clone()) && self.has_leading_keyword(&keywords, range.start)
            })
            .collect()
    }

    /// Return the offsets of `Requires` keywords the collector treats as clauses.
    ///
    /// A keyword only counts at a word boundary and in a scanned group, so a
    /// `Requires` inside a code span is prose rather than a clause boundary.
    pub(super) fn clause_keyword_offsets(&self, text: &str) -> Vec<usize> {
        let mut offsets = Vec::new();
        let mut search = 0;
        while let Some(found) = text
            .get(search..)
            .and_then(|rest| rest.find(REQUIRES_KEYWORD))
        {
            let start = search + found;
            let end = start + REQUIRES_KEYWORD.len();
            if is_whole_word(text, start, end) && self.is_scanned(start..end) {
                offsets.push(start);
            }
            search = end;
        }
        offsets
    }

    /// Return whether one of `keywords` precedes `index` within its scanned group.
    ///
    /// The keyword must come before the token, not merely share its group. A
    /// group such as ` ADR-0003 Requires RFC-0004.` can hold a keyword that
    /// opens a later clause; a token before that keyword belongs to an earlier
    /// clause that the collector never enters, so counting it would export the
    /// token as a dependency while its prose was discarded.
    fn has_leading_keyword(&self, keywords: &[usize], index: usize) -> bool {
        let Some(group) = self.group_bounds(index) else {
            return false;
        };
        keywords
            .iter()
            .any(|&keyword| group.contains(&keyword) && keyword < index)
    }
}

/// Collapse whitespace exactly like [`super::text`] while carrying the mask.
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
