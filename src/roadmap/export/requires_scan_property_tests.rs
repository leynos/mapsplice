//! Generated checks for the clause scanner's masking invariants.
//!
//! The clause boundary is measured in the masked rendering and applied to the
//! real one, so the two renderings must stay byte-identical in length for any
//! label. These properties generate labels across every UTF-8 width and assert
//! that no masking choice can break that equality, and that marker selection
//! tracks position rather than sentinel identity.

use markdown::mdast::{FootnoteReference, Node};
use proptest::prelude::*;

use super::requires_scan::ClauseRender;

/// One representative character per UTF-8 width: 1, 2, 3 and 4 bytes.
const WIDTHS: [&str; 4] = ["r", "\u{e9}", "\u{4e00}", "\u{1f600}"];

/// Build the inline nodes for a run of references separated by spaces.
///
/// The label for each reference is drawn from a rotation of widths, so a run
/// walks all four sentinel tables rather than only the one-byte table. An
/// earlier version used an ASCII-only label, which meant the two-byte table was
/// never reached and a whitespace sentinel planted there went unnoticed.
fn references(count: usize) -> Vec<Node> {
    let mut nodes = Vec::new();
    for index in 0..count {
        if index > 0 {
            nodes.push(Node::Text(markdown::mdast::Text {
                value: " ".to_owned(),
                position: None,
            }));
        }
        let stem = WIDTHS
            .get(index.checked_rem(WIDTHS.len()).unwrap_or(0))
            .copied()
            .unwrap_or("r");
        nodes.push(Node::FootnoteReference(FootnoteReference {
            identifier: format!("{stem}{index}"),
            label: Some(format!("{stem}{index}")),
            position: None,
        }));
    }
    nodes
}

proptest! {
    /// Masking must preserve the rendered byte length for every table index.
    ///
    /// A sentinel that is whitespace, or that changes width, shortens or
    /// lengthens the masked copy and shifts every boundary derived from it.
    /// The reference count spans past the table size, so whitespace and
    /// width-changing entries are reached rather than assumed harmless.
    #[test]
    fn masking_preserves_byte_length_across_the_table(count in 1usize..60) {
        let nodes = references(count);
        let render = ClauseRender::new(&nodes).expect("a reference run must render");
        prop_assert_eq!(
            render.masked.len(),
            render.rendered.len(),
            "masked and rendered lengths must agree for {} references",
            count
        );
    }

    /// Kept markers must be exactly those positioned before the boundary.
    ///
    /// The expected set is derived from each reference's recorded masked
    /// position, never from the number of markers the implementation returned.
    /// Deriving it from `kept.len()` made an earlier version of this property
    /// tautological: it compared the result with its own prefix and could never
    /// fail, so it could not detect a marker admitted from beyond the boundary.
    #[test]
    fn kept_markers_are_exactly_those_before_the_boundary(
        count in 1usize..60,
        offset in 0usize..400,
    ) {
        let nodes = references(count);
        let render = ClauseRender::new(&nodes).expect("a reference run must render");
        let masked = render.trimmed_masked();
        let len = masked.len();

        // Positions are derived by construction, not by asking the
        // implementation. The fixture is `[^label0] [^label1] ...`, and because
        // masking preserves byte length a position in the masked rendering is
        // the same byte offset in the rendered one.
        let mut positions = Vec::new();
        let mut cursor = 0;
        for index in 0..count {
            let stem = WIDTHS
                .get(index.checked_rem(WIDTHS.len()).unwrap_or(0))
                .copied()
                .unwrap_or("r");
            let marker = format!("[^{stem}{index}]");
            positions.push((cursor, marker.clone()));
            // The marker's own byte length, plus one space before the next.
            cursor += marker.len() + 1;
        }
        prop_assert_eq!(
            positions.last().map(|(start, marker)| start + marker.len()),
            Some(cursor.saturating_sub(1)),
            "the constructed layout must end one byte before the trailing space"
        );

        // The boundary is generated as an absolute offset and clamped; the lint
        // suite forbids both float arithmetic and integer division.
        let end = offset.min(len);
        // A marker is located by the position of its first sentinel character,
        // which the two-byte `[^` opener puts two bytes into the marker. The
        // expected set therefore compares `start + 2` against the boundary, not
        // the marker's opening bracket.
        let expected: Vec<String> = positions
            .iter()
            .filter(|(position, _)| position + 2 < end)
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
}
