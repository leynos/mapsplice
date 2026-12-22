//! Map domain paragraph classification to exported entries.

use markdown::mdast::Paragraph;

use super::text::{entry_from_rendered, paragraph_entry};
pub(super) use crate::roadmap::ops::RequiresParagraph;
#[cfg(test)]
pub(super) use crate::roadmap::ops::classify_paragraph;
use crate::roadmap::{error::RoadmapResult, ops::classify_with_provenance};

/// Return the entry a paragraph contributes, or `None` for a dependency clause.
pub(super) fn paragraph_entry_or_clause(
    paragraph: &Paragraph,
) -> RoadmapResult<Option<(Option<String>, String)>> {
    match classify_with_provenance(&paragraph.children)? {
        (RequiresParagraph::Content, _) => paragraph_entry(paragraph).map(Some),
        (RequiresParagraph::ClauseOnly, _) => Ok(None),
        (RequiresParagraph::ClauseWithProse(prose), strong_label) => {
            Ok(Some(entry_from_rendered(&prose, strong_label)))
        }
    }
}
