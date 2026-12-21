//! GFM footnote definition placement and rescue policy.
//!
//! This module owns the rules that keep a citation bound to its source after a
//! roadmap edit. `move_to_body.rs` moves standalone definitions across merged
//! task lists, `rescue.rs` carries definitions out of deleted or replaced
//! sections, `prune.rs` removes definitions replaced by a fragment, and
//! `labels.rs` reads the normalized labels GFM uses for first-definition-wins
//! precedence.

mod labels;
mod move_to_body;
mod prune;
mod rescue;
mod source;

#[cfg(test)]
mod property_tests;

pub(super) use move_to_body::move_definitions_to_body;
pub(super) use rescue::{
    place_phase_definitions,
    place_rescued_definitions,
    remove_phase_and_rescue,
    remove_step_and_rescue,
    replacement_phase_labels,
    replacement_step_labels,
    retain_unreplaced_definitions,
    take_phase_definitions,
    take_step_definitions,
};
