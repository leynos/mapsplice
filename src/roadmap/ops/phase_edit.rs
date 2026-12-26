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
    footnote_rules::{
        place_phase_definitions,
        remove_phase_and_rescue,
        replacement_phase_labels,
        retain_unreplaced_definitions,
        take_phase_definitions,
    },
    model::PhaseSection,
};

/// Remove one phase by number.
///
/// Standalone footnote definitions in the removed phase survive, so a citation
/// in a surviving phase keeps its source. A definition in a removed step's body
/// or trailing blocks is section-level citation source, and it is rescued
/// especially from the last phase, whose trailing blocks no longer render.
pub(super) fn delete_phase(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
) -> RoadmapResult<()> {
    let index = find_phase_index(roadmap, target)?;
    let rescued = remove_phase_and_rescue(&mut roadmap.phases, index);
    place_phase_definitions(roadmap, index, rescued);
    Ok(())
}

/// Replace one phase with the fragment's phases.
///
/// A definition held by the replaced phase is citation source at phase scope;
/// keep it so a citation in a surviving phase is not orphaned by the
/// replacement. It moves into the first replacement phase, or the following
/// phase when the fragment supplies none.
fn replace_phase(
    roadmap: &mut RoadmapDocument,
    target: PhaseNumber,
    phases: Vec<PhaseSection>,
) -> RoadmapResult<Replacement> {
    let index = find_phase_index(roadmap, target)?;
    let replacement_labels = replacement_phase_labels(&phases);
    // `find_phase_index` proved the phase exists, so the lookup is total here.
    // `map_or_else` rather than `map_or_default` because the latter is still
    // unstable on the pinned lint toolchain.
    let rescued = roadmap
        .phases
        .get_mut(index)
        .map_or_else(Vec::new, take_phase_definitions);
    let retained = retain_unreplaced_definitions(rescued, &replacement_labels);
    let replacement = splice_replacement(
        &mut roadmap.phases,
        index,
        phases,
        ItemPosition::Phase(index),
    );
    place_phase_definitions(roadmap, index, retained);
    Ok(replacement)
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
