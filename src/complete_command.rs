//! Completion command composition: read, patch, and write one roadmap.
//!
//! Completion stays outside the render-based edit pipeline because it patches
//! the original source bytes. This module owns the filesystem and output-mode
//! decisions for that patch; selection and marker placement stay in the
//! roadmap domain.

use camino::Utf8PathBuf;

use crate::{
    RunOutcome,
    error::Result,
    fs::{read_utf8, rewrite_utf8},
    observability,
    roadmap::{CompletionSelector, complete_item, parse_roadmap},
};

/// Complete one roadmap item or checkbox detail by patching the target text.
///
/// The completion command keeps every byte outside the addressed checkbox and
/// inserted suffix, so it cannot share the render-based edit pipeline. A detail
/// ordinal selects an unnumbered checkbox directly owned by the anchored item.
/// Preview mode always emits the resulting document, including the unchanged
/// roadmap for an already checked item, so a preview redirected to another file
/// is complete even when nothing changed. An in-place completion that changes
/// nothing reports success without a file write, and an actual rewrite records
/// the in-place rewrite metric.
pub(crate) fn run(
    target: &Utf8PathBuf,
    selector: CompletionSelector,
    suffix: Option<&str>,
    in_place: bool,
) -> Result<RunOutcome> {
    let span = tracing::info_span!(
        "run_complete",
        operation = "complete",
        anchor = %selector.anchor,
        detail = ?selector.detail,
        target = %target,
        in_place = in_place
    );
    let _span_guard = span.enter();
    let target_text = read_utf8(target)?;
    let roadmap = parse_roadmap(&target_text)?;
    let completed = complete_item(&roadmap, &target_text, selector, suffix)?;
    if !in_place {
        return Ok(RunOutcome::stdout(completed));
    }
    if completed == target_text {
        return Ok(RunOutcome::silent_success());
    }
    rewrite_utf8(target, &completed)?;
    observability::record_in_place_rewrite();
    Ok(RunOutcome::in_place(target.clone()))
}
