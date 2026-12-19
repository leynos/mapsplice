//! Generated invariants for pruning replaced definitions.

use proptest::prelude::*;

use super::{
    super::{prune::prune_replaced_definitions, retain_unreplaced_definitions},
    LABELS,
    MAX_DEPTH,
    definition_node,
    definition_strategy,
    nodes_records,
    placed_records,
    records_without_labels,
    selected_labels,
};

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        .. ProptestConfig::default()
    })]

    /// Pruning removes only replaced definitions and keeps the surviving
    /// definitions in source order.
    #[test]
    fn prune_replaced_definitions_preserves_surviving_order(
        spec in definition_strategy(MAX_DEPTH),
        replaced_indices in prop::collection::vec(0usize..LABELS.len(), 0..=LABELS.len()),
    ) {
        let replaced = selected_labels(&replaced_indices);
        let mut next_id = 0;
        let node = definition_node(&spec, &mut next_id);
        let input_records = nodes_records(std::slice::from_ref(&node));
        let (pruned, changed) = prune_replaced_definitions(node, &replaced);
        let output_records = nodes_records(&pruned);
        let had_replaced = input_records
            .iter()
            .any(|record| replaced.contains(&record.label));

        prop_assert_eq!(
            output_records,
            records_without_labels(&input_records, &replaced),
            "pruning must keep surviving definitions in source order"
        );
        prop_assert_eq!(
            changed,
            had_replaced,
            "changed must report whether a replaced definition was removed"
        );
    }

    /// Retaining unreplaced rescued definitions preserves source order and
    /// first-definition binding.
    #[test]
    fn retain_unreplaced_definitions_preserves_order(
        specs in prop::collection::vec(definition_strategy(MAX_DEPTH), 0..=4),
        replaced_indices in prop::collection::vec(0usize..LABELS.len(), 0..=LABELS.len()),
    ) {
        let replaced = selected_labels(&replaced_indices);
        let mut next_id = 0;
        let rescued: Vec<(markdown::mdast::Node, Option<String>)> = specs
            .iter()
            .map(|spec| (definition_node(spec, &mut next_id), None))
            .collect();
        let input_records = placed_records(&rescued);
        let retained = retain_unreplaced_definitions(rescued, &replaced);
        let output_records = placed_records(&retained);

        prop_assert_eq!(
            output_records,
            records_without_labels(&input_records, &replaced),
            "retained definitions must keep source order"
        );
    }
}
