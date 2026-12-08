//! Order-preserving partition of a task's nested list items.
//!
//! A task's nested list may mix ordinary body bullets and structural addendum
//! sub-tasks. The parser must give every source item exactly one owner, keep
//! source order, and keep each consecutive body run distinct from the
//! structural items around it. This module owns that decision as a pure
//! function over per-item classification flags, so the conservation property
//! can be tested and later proved independently of mdast.
//!
//! The partition is total: every index appears exactly once, in order. It
//! carries no payload, so a caller can materialise items by indexing the
//! original list without risking an index that was dropped or duplicated.

/// The owner of one nested list item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ChildSlot {
    /// An ordinary body item at this index.
    Body(usize),
    /// A structural addendum sub-task at this index.
    SubTask(usize),
}

/// Partitions a list's items by whether each is structural.
///
/// `structural[index]` is true when the item at that index is an addendum
/// sub-task. The returned slots contain every index exactly once, in source
/// order.
#[must_use]
pub(super) fn child_slots(structural: &[bool]) -> Vec<ChildSlot> {
    structural
        .iter()
        .enumerate()
        .map(|(index, is_structural)| {
            if *is_structural {
                ChildSlot::SubTask(index)
            } else {
                ChildSlot::Body(index)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Conservation and order witnesses for the child partition.

    use proptest::prelude::*;

    use super::{ChildSlot, child_slots};

    /// Assert that every index appears exactly once, in order, with the
    /// classification the flags asked for.
    fn assert_conserved(flags: &[bool], slots: &[ChildSlot]) {
        assert_eq!(
            slots.len(),
            flags.len(),
            "every source item must have exactly one owner"
        );
        for (position, slot) in slots.iter().enumerate() {
            let (index, is_structural) = match *slot {
                ChildSlot::Body(index) => (index, false),
                ChildSlot::SubTask(index) => (index, true),
            };
            assert_eq!(
                index, position,
                "the partition must preserve source order without dropping or duplicating an index"
            );
            let is_flagged_structural = *flags
                .get(position)
                .expect("every slot has a classification flag");
            assert_eq!(
                is_structural, is_flagged_structural,
                "each slot's owner must match the item's classification"
            );
        }
    }

    #[test]
    fn empty_all_body_and_all_structural_lists_are_conserved() {
        for flags in [vec![], vec![false; 3], vec![true; 3]] {
            assert_conserved(&flags, &child_slots(&flags));
        }
    }

    #[test]
    fn alternating_body_runs_keep_their_own_indices() {
        let flags = [false, false, true, false, true, true, false];
        let slots = child_slots(&flags);

        assert_conserved(&flags, &slots);
        assert_eq!(
            slots,
            vec![
                ChildSlot::Body(0),
                ChildSlot::Body(1),
                ChildSlot::SubTask(2),
                ChildSlot::Body(3),
                ChildSlot::SubTask(4),
                ChildSlot::SubTask(5),
                ChildSlot::Body(6),
            ],
            "body runs and structural items must keep their exact source positions"
        );
    }

    proptest! {
        #[test]
        fn every_classification_is_conserved(flags in prop::collection::vec(any::<bool>(), 0..64)) {
            let slots = child_slots(&flags);
            prop_assert_eq!(slots.len(), flags.len());
            for (position, slot) in slots.iter().enumerate() {
                let (index, structural) = match *slot {
                    ChildSlot::Body(index) => (index, false),
                    ChildSlot::SubTask(index) => (index, true),
                };
                prop_assert_eq!(index, position);
                let is_flagged_structural = *flags
                    .get(position)
                    .expect("every slot has a classification flag");
                prop_assert_eq!(structural, is_flagged_structural);
            }
        }
    }
}
