//! Edit outcomes reported by the staged roadmap operation pipeline.
//!
//! The domain reports anchorless dependency clauses as data, leaving file
//! paths and diagnostic formatting to the application boundary.

use super::super::{
    RoadmapAnchor,
    model::ItemIdentity,
    preservation_events::PreservationReport,
    source_location::SourceLocation,
};

/// A `Requires` keyword that owns no recognized dependency token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AnchorlessClause {
    /// Containing item's identity, or `None` for the preamble.
    pub(crate) identity: Option<ItemIdentity>,
    /// Containing item's number after the edit, or `None` for the preamble.
    pub(crate) current: Option<RoadmapAnchor>,
    /// Keyword position in the item's own source document, when known.
    pub(crate) location: Option<SourceLocation>,
}

/// Outcome of one successful staged edit.
#[derive(Debug, Default)]
pub(crate) struct EditReport {
    /// Dependency references whose anchor changed.
    pub(crate) dependency_rewrites: u64,
    /// Source-preservation outcomes for observability.
    pub(crate) preservation: PreservationReport,
    /// Anchorless `Requires` keywords, in the D7 order.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "read by the EP-M4 warning mapping")
    )]
    pub(crate) anchorless: Vec<AnchorlessClause>,
}

impl EditReport {
    /// Assemble an edit outcome from the rewrite pass and preservation report.
    pub(crate) const fn new(
        dependency_rewrites: u64,
        preservation: PreservationReport,
        anchorless: Vec<AnchorlessClause>,
    ) -> Self {
        Self {
            dependency_rewrites,
            preservation,
            anchorless,
        }
    }
}
