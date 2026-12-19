//! Generated invariants for moving definitions across merged task lists.

use markdown::mdast::Node;
use proptest::prelude::*;

use super::{
    super::move_to_body::{move_definitions_to_body, partition_definitions},
    LABELS,
    MAX_DEPTH,
    StepSpec,
    definition_node,
    definition_strategy,
    nodes_records,
    placed_records,
    records_with_labels,
    records_without_labels,
    selected_labels,
    step_section,
    task_entries,
    task_fragment,
    test_error,
};
use crate::roadmap::{PhaseNumber, StepNumber};

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        .. ProptestConfig::default()
    })]

    /// Moving definitions preserves each destination's source order and the
    /// first definition for every label.
    #[test]
    fn partition_definitions_preserves_destination_order_and_binding(
        specs in prop::collection::vec(definition_strategy(MAX_DEPTH), 0..=4),
        excluded_indices in prop::collection::vec(0usize..LABELS.len(), 0..=LABELS.len()),
    ) {
        let excluded = selected_labels(&excluded_indices);
        let mut next_id = 0;
        let input_nodes: Vec<Node> = specs
            .iter()
            .map(|spec| definition_node(spec, &mut next_id))
            .collect();
        let input_records = nodes_records(&input_nodes);
        let placed = input_nodes.into_iter().map(|node| (node, None)).collect();
        let (body, trailing) = partition_definitions(placed, &excluded);
        let body_records = placed_records(&body);
        let trailing_records = placed_records(&trailing);

        prop_assert_eq!(
            body_records.len() + trailing_records.len(),
            input_records.len(),
            "no definition may be lost or duplicated"
        );
        prop_assert_eq!(
            &body_records,
            &records_without_labels(&input_records, &excluded),
            "body definitions must keep source order"
        );
        prop_assert_eq!(
            &trailing_records,
            &records_with_labels(&input_records, &excluded),
            "trailing definitions must keep source order"
        );
    }

    /// `move_definitions_to_body` preserves destination order when tasks define
    /// a random subset of labels.
    #[test]
    fn move_definitions_to_body_preserves_task_bindings(
        specs in prop::collection::vec(definition_strategy(MAX_DEPTH), 0..=4),
        task_indices in prop::collection::vec(0usize..LABELS.len(), 0..=2),
    ) {
        let excluded = selected_labels(&task_indices);
        let task_labels: Vec<String> = excluded.iter().cloned().collect();
        let tasks = task_entries(&task_fragment(&task_labels))?;
        let step_spec = StepSpec {
            body: Vec::new(),
            trailing: specs.clone(),
        };
        let phase_number = PhaseNumber::new(1).map_err(test_error)?;
        let step_number = StepNumber::new(phase_number, 1).map_err(test_error)?;
        let mut next_id = 0;
        let mut step = step_section(&step_spec, step_number, tasks, &mut next_id);
        let input_records = nodes_records(step.trailing.nodes());

        move_definitions_to_body(&mut step);

        prop_assert_eq!(
            nodes_records(step.body.nodes()),
            records_without_labels(&input_records, &excluded),
            "free definitions must move to the body in source order"
        );
        prop_assert_eq!(
            nodes_records(step.trailing.nodes()),
            records_with_labels(&input_records, &excluded),
            "task-defined labels must stay in trailing in source order"
        );
    }
}
