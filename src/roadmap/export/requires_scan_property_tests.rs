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

/// Build the inline nodes for a run of references separated by spaces.
///
/// The label for each reference is drawn from a rotation of widths, so a run
/// walks all four sentinel tables rather than only the one-byte table. An
/// earlier version used an ASCII-only label, which meant the two-byte table was
/// never reached and a whitespace sentinel planted there went unnoticed.
fn references(count: usize) -> Vec<Node> {
    // One representative character per UTF-8 width: 1, 2, 3 and 4 bytes.
    const WIDTHS: [&str; 4] = ["r", "\u{e9}", "\u{4e00}", "\u{1f600}"];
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

    /// Kept markers must be a prefix of the full marker list.
    ///
    /// References are emitted in document order, so the markers before any
    /// boundary are necessarily the first `k` of them. Presence-based selection
    /// breaks this: once the table wraps, a marker after the boundary shares a
    /// sentinel with an earlier one and is admitted, producing a gap.
    #[test]
    fn kept_markers_are_a_prefix_of_the_marker_list(count in 1usize..60, offset in 0usize..400) {
        let nodes = references(count);
        let render = ClauseRender::new(&nodes).expect("a reference run must render");
        let all = render.markers_before(render.trimmed_masked().len());
        prop_assert_eq!(all.len(), count, "with the whole string in scope every marker is kept");

        let len = render.trimmed_masked().len();
        // The boundary is generated as an absolute offset and clamped, so no
        // arithmetic is needed at all; the lint suite forbids both float
        // arithmetic and integer division.
        let end = offset.min(len);
        let kept = render.markers_before(end);
        let expected: Vec<String> = all.into_iter().take(kept.len()).collect();
        prop_assert_eq!(
            kept.clone(),
            expected,
            "kept markers must be the first {} of {} at boundary {}",
            kept.len(),
            count,
            end
        );
    }
}
