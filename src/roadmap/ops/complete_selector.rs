//! Address for one in-place completion edit.
//!
//! Completion addresses either a task or addendum sub-task itself, or one of
//! the unnumbered checkbox details directly owned by that item. Keeping the
//! anchor and ordinal together avoids threading two related values through
//! every domain helper.

use super::super::RoadmapAnchor;

/// One completion address: an anchor and an optional detail ordinal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CompletionSelector {
    /// Task or addendum sub-task to complete, or to own the detail.
    pub(crate) anchor: RoadmapAnchor,
    /// One-based ordinal of an unnumbered checkbox detail to complete.
    pub(crate) detail: Option<usize>,
}
