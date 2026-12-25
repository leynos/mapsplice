//! Generated invariants for rescuing definitions from deleted sections.

use proptest::prelude::*;

use super::{
    super::{
        place_phase_definitions,
        place_rescued_definitions,
        take_phase_definitions,
        take_step_definitions,
    },
    document_records,
    phase_document_strategy,
    phase_records,
    phase_section,
    phase_with_removed_step_strategy,
    roadmap_from,
    test_error,
};
use crate::roadmap::PhaseNumber;

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        .. ProptestConfig::default()
    })]

    /// Rescuing a removed phase keeps every definition and its binding order.
    #[test]
    fn place_phase_definitions_preserves_document_order(
        case in phase_document_strategy(),
    ) {
        let (phases, removed_index) = case;
        let mut document = roadmap_from(&phases)?;
        let before = document_records(&document);
        let mut remaining = std::mem::take(&mut document.phases);
        let mut removed = remaining.remove(removed_index);
        let rescued = take_phase_definitions(&mut removed);
        document.phases = remaining;

        place_phase_definitions(&mut document, removed_index, rescued);

        prop_assert_eq!(
            document_records(&document),
            before,
            "rescued phase definitions must keep the document order"
        );
    }

    /// Rescuing a removed step keeps every definition and its binding order.
    #[test]
    fn place_rescued_definitions_preserves_step_order(
        case in phase_with_removed_step_strategy(),
    ) {
        let (phase_spec, removed_index) = case;
        let phase_number = PhaseNumber::new(1).map_err(test_error)?;
        let mut next_id = 0;
        let mut phase = phase_section(&phase_spec, phase_number, &mut next_id)?;
        let before = phase_records(&phase);
        let mut remaining = std::mem::take(&mut phase.steps);
        let mut removed = remaining.remove(removed_index);
        let rescued = take_step_definitions(&mut removed);
        phase.steps = remaining;

        place_rescued_definitions(&mut phase, removed_index, rescued);

        prop_assert_eq!(
            phase_records(&phase),
            before,
            "rescued step definitions must keep the phase order"
        );
    }
}
