//! Generated checks for the clause scanner's masking invariants.
//!
//! The clause boundary is measured in the masked rendering and applied to the
//! real one, so the two renderings must stay byte-identical in length for any
//! label. These properties generate labels across every UTF-8 width and assert
//! that no masking choice can break that equality, and that marker selection
//! tracks position rather than sentinel identity.

use markdown::mdast::{FootnoteReference, Node};
use proptest::prelude::*;

use super::{
    requires_scan::{ClauseRender, collapse_with_offsets},
    text::collapse_whitespace,
};

/// One representative character per UTF-8 width: 1, 2, 3 and 4 bytes.
const WIDTHS: [&str; 4] = ["r", "\u{e9}", "\u{4e00}", "\u{1f600}"];

/// One width choice beyond the table entries, meaning "rotate every width".
const MIXED: usize = WIDTHS.len();

/// Return the label stem for reference `index` under a width choice.
///
/// Choices `0..WIDTHS.len()` pin every label to one width, so each sentinel
/// table is exercised at *every* table index, including the wraparound past its
/// 24 entries. [`MIXED`] rotates the widths instead, keeping a run whose labels
/// differ as an additional case.
fn stem(choice: usize, index: usize) -> &'static str {
    let width = if choice < WIDTHS.len() {
        choice
    } else {
        index.checked_rem(WIDTHS.len()).unwrap_or(0)
    };
    WIDTHS.get(width).copied().unwrap_or("r")
}

/// Build the inline nodes for a run of references separated by spaces.
///
/// Every label is `stem + index`, so a run of more than 24 references walks a
/// whole sentinel table and then reuses it, which is the case a whitespace or
/// width-changing entry breaks. An earlier version used an ASCII-only label,
/// so the two-byte table was never reached at all.
fn references(count: usize, choice: usize) -> Vec<Node> {
    let mut nodes = Vec::new();
    for index in 0..count {
        if index > 0 {
            nodes.push(Node::Text(markdown::mdast::Text {
                value: " ".to_owned(),
                position: None,
            }));
        }
        let stem = stem(choice, index);
        nodes.push(Node::FootnoteReference(FootnoteReference {
            identifier: format!("{stem}{index}"),
            label: Some(format!("{stem}{index}")),
            position: None,
        }));
    }
    nodes
}

/// Return each marker's constructed start offset in the masked rendering.
///
/// The fixture is `[^label0] [^label1] ...`, and masking preserves byte length,
/// so a position in the masked rendering is the same byte offset in the
/// rendered one. Recording positions here, rather than asking the
/// implementation, is what makes the expectations independent of its answer.
fn marker_positions(count: usize, choice: usize) -> Vec<(usize, String)> {
    let mut positions = Vec::new();
    let mut cursor = 0;
    for index in 0..count {
        let marker = format!("[^{}{index}]", stem(choice, index));
        let start = cursor;
        // The marker's own byte length, plus one space before the next.
        cursor = start + marker.len() + 1;
        positions.push((start, marker));
    }
    positions
}

proptest! {
    /// Masking must preserve the rendered byte length for every table index.
    ///
    /// A sentinel that is whitespace, or that changes width, shortens or
    /// lengthens the masked copy and shifts every boundary derived from it.
    /// The width choice is independent of the reference index, so a uniform run
    /// reaches every table index at every width, including wraparound, and the
    /// mixed run keeps mixed-width labels covered as well.
    #[test]
    fn masking_preserves_byte_length_across_the_table(
        choice in 0usize..=MIXED,
        count in 1usize..60,
    ) {
        let nodes = references(count, choice);
        let render = ClauseRender::new(&nodes).expect("a reference run must render");
        prop_assert_eq!(
            render.masked.len(),
            render.rendered.len(),
            "masked and rendered lengths must agree for {} references at choice {}",
            count,
            choice
        );
    }

    /// Kept markers must be exactly those positioned before the boundary.
    ///
    /// The expected set is derived from each reference's constructed position,
    /// never from the number of markers the implementation returned. Deriving
    /// it from `kept.len()` made an earlier version of this property
    /// tautological: it compared the result with its own prefix and could never
    /// fail, so it could not detect a marker admitted from beyond the boundary.
    #[test]
    fn kept_markers_are_exactly_those_before_the_boundary(
        choice in 0usize..=MIXED,
        count in 1usize..60,
        offset in 0usize..400,
    ) {
        let nodes = references(count, choice);
        let render = ClauseRender::new(&nodes).expect("a reference run must render");
        let masked = render.masked.trim_start();
        let len = masked.len();

        let positions = marker_positions(count, choice);
        prop_assert_eq!(
            positions.last().map(|(start, marker)| start + marker.len()),
            Some(len),
            "the constructed layout must span the whole masked rendering"
        );

        // The boundary is generated as an absolute offset and clamped; the lint
        // suite forbids both float arithmetic and integer division.
        let end = offset.min(len);
        // The renderer reports each marker's opening bracket, so the position
        // that decides membership is where that bracket lands after collapse.
        let expected: Vec<String> = positions
            .iter()
            .filter(|(position, _)| *position < end)
            .map(|(_, marker)| marker.clone())
            .collect();
        prop_assert_eq!(
            render.markers_before(end),
            expected,
            "kept markers must be exactly those before boundary {} of {}",
            end,
            len
        );
    }

    /// Collapsing whitespace with offsets must match plain collapse and keep
    /// each offset on the character it addressed.
    ///
    /// `ClauseRender` maps every marker's raw offset through
    /// `collapse_with_offsets`; leading whitespace, newlines and runs of spaces
    /// must fold to one space without shifting a marker's opening bracket.
    #[test]
    fn collapse_with_offsets_matches_plain_collapse(
        segments in prop::collection::vec(
            (
                "[a-z]{1,4}",
                prop_oneof![
                    Just(" ".to_owned()),
                    Just("\t".to_owned()),
                    Just("\n".to_owned()),
                    Just("  ".to_owned()),
                    Just(" \t\n ".to_owned()),
                ],
            ),
            1..=9,
        ),
    ) {
        let mut raw = String::new();
        let mut offsets = Vec::with_capacity(segments.len());
        for (word, gap) in &segments {
            raw.push_str(gap);
            offsets.push(raw.len());
            raw.push_str(word);
        }
        let (collapsed, positions) = collapse_with_offsets(&raw, &offsets);
        prop_assert_eq!(&collapsed, &collapse_whitespace(&raw));

        let words: Vec<&str> = segments.iter().map(|(word, _)| word.as_str()).collect();
        let expected_text = words.join(" ");
        prop_assert_eq!(&collapsed, &expected_text);

        let mut expected_positions = Vec::with_capacity(words.len());
        let mut cursor = 0;
        for entry in &words {
            expected_positions.push(cursor);
            cursor += entry.len() + 1;
        }
        prop_assert_eq!(positions, expected_positions);
    }
}
