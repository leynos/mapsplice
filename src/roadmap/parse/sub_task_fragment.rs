//! Addendum sub-task fragment parsing.

use markdown::mdast::{List, Node};

use super::{ParseContext, SourceText, parse_sub_task_item_unchecked};
use crate::roadmap::{
    SubTaskEntry,
    error::{RoadmapError, RoadmapResult},
    model::SourceId,
};

/// Parse unordered sub-task fragment items without parent-order validation.
pub(super) fn parse_sub_task_fragment_list(
    list: &List,
    source_text: &SourceText,
) -> RoadmapResult<Vec<SubTaskEntry>> {
    let context = ParseContext {
        source: SourceId::Fragment,
        source_text,
    };
    if list.ordered {
        return Err(RoadmapError::InvalidRoadmap {
            message: "roadmap sub-task fragments must be unordered checklist items".to_owned(),
            location: None,
        });
    }

    list.children
        .iter()
        .map(|node| match node {
            Node::ListItem(item) => parse_sub_task_item_unchecked(item, context),
            _ => Err(RoadmapError::InvalidRoadmap {
                message: "roadmap sub-task fragments must contain only list items".to_owned(),
                location: None,
            }),
        })
        .collect()
}
