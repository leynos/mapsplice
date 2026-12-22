//! Phase delete and replace edits that preserve the explicit numbering origin.
//!
//! A phase numbered zero is an origin marker rather than an ordinary slot, so
//! phase replacement validates the fragment before splicing. Step and task
//! edits have no equivalent origin rule and live in `level_edit`.

use super::{
    continuity::{ContinuityPlan, ItemPosition, Replacement, RetiredSubtree, continuity_for},
    level_edit::splice_replacement,
    lookup::{find_phase, find_phase_index},
};
use crate::roadmap::{
    PhaseNumber,
    RoadmapDocument,
    error::{RoadmapError, RoadmapResult},
    model::PhaseSection,
};

/// Remove one phase by number.
pub(super) fn delete_phase(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
) -> RoadmapResult<()> {
    let index = find_phase_index(roadmap, target)?;
    roadmap.phases.remove(index);
    Ok(())
}

/// Replace one phase with the fragment's phases.
fn replace_phase(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
    phases: Vec<PhaseSection>,
) -> RoadmapResult<Replacement> {
    let index = find_phase_index(roadmap, target)?;
    Ok(splice_replacement(
        &mut roadmap.phases,
        index,
        phases,
        ItemPosition::Phase(index),
    ))
}

/// Validate that a phase replacement preserves the explicit zero origin.
///
/// Replacing phase zero must begin with a phase zero fragment so the origin
/// cannot silently become positive. Replacing any other phase must not
/// introduce zero, which is available only by insertion before the first
/// positive phase.
fn validate_phase_replacement(target: PhaseNumber, phases: &[PhaseSection]) -> RoadmapResult<()> {
    let starts_at_zero = phases.first().is_some_and(|phase| phase.number.get() == 0);
    if target.get() == 0 && !starts_at_zero {
        return Err(RoadmapError::InvalidRoadmap {
            message: "replacing phase 0 requires a fragment beginning with phase 0".to_owned(),
            location: None,
        });
    }
    if target.get() != 0 && phases.iter().any(|phase| phase.number.get() == 0) {
        return Err(RoadmapError::InvalidRoadmap {
            message: format!("replacing phase {} cannot introduce phase 0", target.get()),
            location: None,
        });
    }
    Ok(())
}

/// Replace one phase and continue the identities that stay in place.
pub(super) fn replace_phase_with_continuity(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
    phases: Vec<PhaseSection>,
) -> RoadmapResult<ContinuityPlan> {
    validate_phase_replacement(target, &phases)?;
    let retired = RetiredSubtree::phase(find_phase(roadmap, target)?);
    let replacement = replace_phase(roadmap, target, phases)?;
    Ok(continuity_for(roadmap, &retired, replacement))
}
