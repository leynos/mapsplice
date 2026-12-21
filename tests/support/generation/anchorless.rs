//! Render the generated anchorless `Requires` bullet.
//!
//! The bullet sits in a task body and names no dependency anchor, so it must
//! survive every edit verbatim while the edit reports it as a warning. Its
//! rendering lives here to keep `generation/mod.rs` under the file-size limit.

use crate::oracle::{ItemId, Model};

/// Body bullet spelling an anchorless `Requires` clause.
///
/// The leading blank line starts a nested list after the preceding body block,
/// and the two-space indent matches the task body's content column regardless
/// of how deeply the task's sub-tasks are indented.
const ANCHORLESS_BULLET: &str = "\n  - Requires none.\n";

/// Return the anchorless bullet when `consumer` is the model's flagged task.
#[must_use]
pub(super) fn render_anchorless(consumer: ItemId, model: &Model) -> Option<&'static str> {
    (model.anchorless == Some(consumer)).then_some(ANCHORLESS_BULLET)
}
