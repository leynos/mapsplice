//! Per-item structural classification for roadmap lists.
//!
//! A checkbox item is structural when its opening source text begins with a
//! canonical anchor prefix; every other item is ordinary body content. Reading
//! source bytes, not the decoded Markdown value, is what keeps escaped and
//! entity-encoded prefixes literal.
//!
//! Classification happens per item rather than per list. That closes the
//! fail-open shape where a list whose first item is an ordinary bullet hides a
//! numbered item later: a step-level or fragment-root list must be wholly
//! structural or wholly ordinary, while a task's nested list may alternate
//! body runs and addendum sub-tasks. At that level the item classification is
//! also the input to [`super::partition`], so every item has exactly one
//! owner.
//!
//! The decision consumes domain-owned [`BlockEvent`]s. The mdast traversal and
//! the relation between a node and its event remain adapter-owned; the event
//! spans are validated against the source before any prefix is read.

use markdown::mdast::List;

use super::{
    SourceText,
    block_events::{BlockEvent, list_item_events, validate_events},
    numbered_prefix::{SourcePrefix, source_prefix_span},
};
use crate::roadmap::{
    anchor_kernel::AnchorParts,
    error::{RoadmapError, RoadmapResult},
    source_location::SourceLocation,
};

/// The shape of a step-level or fragment-root list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ListClass {
    /// Every item is ordinary body content.
    Body,
    /// Every item is a numbered checklist item at the expected level.
    Structural,
}

/// The shape of a fragment's root list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RootListClass {
    /// A list of task-level items.
    Task,
    /// A list of addendum sub-task items.
    SubTask,
    /// A list with no numbered checklist item.
    Body,
}

/// Classify a step-level list as wholly structural tasks or wholly body.
///
/// Returns [`RoadmapError::InvalidRoadmap`] for a malformed prefix, a
/// numbered item at another structural level, an ordered structural list, or a
/// list that mixes numbered tasks with ordinary bullets.
pub(super) fn classify_step_list(list: &List, source: &SourceText) -> RoadmapResult<ListClass> {
    let classes = classify_items(list, source)?;
    let structural = classes.iter().filter(|parts| parts.is_some()).count();
    if structural == 0 {
        return Ok(ListClass::Body);
    }
    if list.ordered {
        return Err(invalid(
            "roadmap task lists must be unordered checklist items",
        ));
    }
    if structural != classes.len() {
        return Err(invalid(
            "roadmap task lists cannot mix numbered checklist items with ordinary bullets",
        ));
    }
    for parts in classes.iter().flatten() {
        match parts.count {
            3 => {}
            4 => return Err(invalid("sub-task list appeared without a parent task")),
            _ => {
                return Err(invalid(
                    "numbered checklist items must use a task-level anchor in a step list",
                ));
            }
        }
    }
    Ok(ListClass::Structural)
}

/// Classify a fragment's root list.
///
/// Returns [`RoadmapError::InvalidRoadmap`] with the mixed-list, ordered-list
/// or wrong-level diagnostic, or `Body` when the list holds no numbered
/// checklist item.
pub(super) fn classify_root_list(list: &List, source: &SourceText) -> RoadmapResult<RootListClass> {
    let classes = classify_items(list, source)?;
    let structural = classes.iter().filter(|parts| parts.is_some()).count();
    if structural == 0 {
        return Ok(RootListClass::Body);
    }
    let level = root_level(&classes)?;
    if list.ordered {
        return Err(unordered_error(level));
    }
    if structural != classes.len() {
        return Err(invalid(
            "fragment lists cannot mix numbered checklist items with ordinary bullets",
        ));
    }
    Ok(level)
}

/// Return the single structural level a fragment list uses.
fn root_level(classes: &[Option<AnchorParts>]) -> RoadmapResult<RootListClass> {
    let mut structural = classes.iter().flatten();
    let Some(first) = structural.next() else {
        return Err(invalid(
            "a fragment list must contain numbered checklist items",
        ));
    };
    let level = match first.count {
        3 => RootListClass::Task,
        4 => RootListClass::SubTask,
        _ => {
            return Err(invalid(
                "a fragment list must contain items from one structural level",
            ));
        }
    };
    if structural.all(|parts| parts.count == first.count) {
        Ok(level)
    } else {
        Err(invalid(
            "a fragment list must contain items from one structural level",
        ))
    }
}

/// Return the ordered-list diagnostic for a fragment level.
fn unordered_error(level: RootListClass) -> RoadmapError {
    match level {
        RootListClass::Task => invalid("roadmap task lists must be unordered checklist items"),
        RootListClass::SubTask => {
            invalid("roadmap sub-task lists must be unordered checklist items")
        }
        RootListClass::Body => invalid("roadmap fragments must use unordered checklist items"),
    }
}

/// Classify each item of a task's nested list.
///
/// Ordinary bullets and addendum sub-tasks may alternate. Returns an error for
/// a malformed prefix, a numbered item at task level or another level, an
/// ordered structural list, or a non-item child beside structural items.
pub(super) fn classify_task_child_list(
    list: &List,
    source: &SourceText,
) -> RoadmapResult<Vec<Option<AnchorParts>>> {
    let classes = classify_items(list, source)?;
    if classes.iter().any(Option::is_some) && classes.len() != list.children.len() {
        return Err(invalid(
            "roadmap sub-task lists must contain only list items",
        ));
    }
    if classes.iter().any(Option::is_some) && list.ordered {
        return Err(invalid(
            "roadmap sub-task lists must be unordered checklist items",
        ));
    }
    for parts in classes.iter().flatten() {
        match parts.count {
            4 => {}
            3 => {
                return Err(invalid(
                    "nested roadmap task lists must use sub-task numbers",
                ));
            }
            _ => {
                return Err(invalid(
                    "numbered checklist items in a task body must use a sub-task anchor",
                ));
            }
        }
    }
    Ok(classes)
}

/// Build and classify every list item, validating the adapter events first.
fn classify_items(list: &List, source: &SourceText) -> RoadmapResult<Vec<Option<AnchorParts>>> {
    let events = list_item_events(list);
    validate_events(&events, source)?;
    events
        .iter()
        .map(|event| classify_event(event, source))
        .collect()
}

/// Classify one item event.
fn classify_event(event: &BlockEvent, source: &SourceText) -> RoadmapResult<Option<AnchorParts>> {
    if event.checked.is_none() {
        return Ok(None);
    }
    let (Some(head_start), Some(head_end)) = (event.head_start, event.head_end) else {
        return Ok(None);
    };
    match source_prefix_span(source, head_start, head_end) {
        Ok(SourcePrefix::None) => Ok(None),
        Ok(SourcePrefix::Numbered { parts, .. }) => Ok(Some(parts)),
        Err(_) => {
            let text = source
                .get(head_start..head_end)
                .unwrap_or("numbered checklist item");
            Err(RoadmapError::InvalidRoadmap {
                message: super::numbered_prefix::zero_component(text).map_or_else(
                    || format!("numbered checklist item `{text}` has a malformed anchor prefix"),
                    |level| {
                        format!("malformed anchor prefix in `{text}`: {level} number 0 is invalid")
                    },
                ),
                location: Some(location_at(source, head_start)),
            })
        }
    }
}

/// Derive one-based source coordinates for a byte offset.
///
/// Columns are byte columns, matching `markdown` 1.0.0's `Position`. Both LF
/// and a lone CR advance the line; a CRLF pair counts once.
fn location_at(source: &SourceText, offset: usize) -> SourceLocation {
    let bytes = source.as_bytes();
    let limit = offset.min(bytes.len());
    let mut line = 1usize;
    let mut line_start = 0usize;
    let mut index = 0usize;
    while index < limit {
        match bytes.get(index) {
            Some(b'\n') => {
                line += 1;
                line_start = index + 1;
            }
            Some(b'\r') if bytes.get(index + 1) != Some(&b'\n') => {
                line += 1;
                line_start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    SourceLocation {
        line,
        column: limit - line_start + 1,
    }
}

/// Construct a roadmap validation error.
fn invalid(message: &str) -> RoadmapError {
    RoadmapError::InvalidRoadmap {
        message: message.to_owned(),
        location: None,
    }
}

#[cfg(test)]
mod tests {
    //! Classification witnesses, including the `#149` mixed body/addendum
    //! shape and the fail-closed cases the old first-item rule missed.

    use markdown::{ParseOptions, mdast::Node, to_mdast};

    use super::{
        ListClass,
        RootListClass,
        SourceText,
        classify_root_list,
        classify_step_list,
        classify_task_child_list,
    };

    /// Wrap fixture Markdown as the shared source-text type.
    fn source_text(text: &str) -> SourceText { std::sync::Arc::from(text) }

    /// Parse the first list in a document.
    fn first_list(source: &str) -> markdown::mdast::List {
        let Node::Root(root) = to_mdast(source, &ParseOptions::gfm()).expect("source parses")
        else {
            panic!("a document parses into a root node");
        };
        let Some(Node::List(list)) = root.children.into_iter().next() else {
            panic!("the fixture must contain a list");
        };
        list
    }

    #[test]
    fn step_list_with_a_structural_item_after_an_ordinary_bullet_is_rejected() {
        let source = source_text("- Ordinary bullet.\n- [ ] 1.1.1. Task.\n");
        let error = classify_step_list(&first_list(&source), &source)
            .expect_err("a mixed step list must fail closed");

        assert!(
            matches!(error, crate::RoadmapError::InvalidRoadmap { .. }),
            "the classifier must return InvalidRoadmap"
        );
    }

    #[test]
    fn plain_step_list_is_body() {
        let source = source_text("- Ordinary bullet.\n- Another bullet.\n");
        assert_eq!(
            classify_step_list(&first_list(&source), &source).expect("plain list classifies"),
            ListClass::Body,
        );
    }

    #[test]
    fn mixed_task_body_list_keeps_body_and_addendum_items() {
        let source = source_text(concat!(
            "- [ ] 1.1.2. Parent.\n",
            "  - A non-structural body bullet.\n",
            "  - [ ] 1.1.2.1. Sub one.\n",
        ));
        let Node::Root(root) = to_mdast(&source, &ParseOptions::gfm()).expect("source parses")
        else {
            panic!("a document parses into a root node");
        };
        let Some(Node::List(parent)) = root.children.first() else {
            panic!("the fixture must contain a task list");
        };
        let Some(markdown::mdast::Node::ListItem(item)) = parent.children.first() else {
            panic!("the task list must contain an item");
        };
        let Some(Node::List(nested)) = item.children.get(1) else {
            panic!("the task must contain a nested list");
        };

        let classes =
            classify_task_child_list(nested, &source).expect("the #149 shape must classify");
        assert_eq!(classes.len(), 2, "both nested items must be classified");
        let body = classes.first().expect("the body bullet is classified");
        let sub_task = classes.get(1).expect("the addendum is classified");
        assert!(body.is_none(), "the body bullet stays ordinary");
        assert_eq!(
            sub_task.map(|parts| parts.count),
            Some(4),
            "the addendum keeps its sub-task level"
        );
    }

    #[test]
    fn escaped_prefix_in_a_checkbox_item_is_ordinary() {
        let source = source_text("- [ ] 1\\.1\\.1\\. Not a task\n");
        assert_eq!(
            classify_step_list(&first_list(&source), &source).expect("literal prefix classifies"),
            ListClass::Body,
        );
    }

    #[test]
    fn malformed_checkbox_prefix_is_rejected() {
        let source = source_text("- [ ] 01.1.1. Leading zero\n");
        let error = classify_step_list(&first_list(&source), &source)
            .expect_err("a malformed prefix must fail closed");

        assert!(
            matches!(error, crate::RoadmapError::InvalidRoadmap { .. }),
            "the classifier must return InvalidRoadmap"
        );
    }

    #[test]
    fn malformed_prefix_locations_use_byte_columns() {
        let source = source_text("α\r\n  - [ ] 01.1.1. Bad\n");
        let offset = source
            .find('0')
            .expect("the fixture has a malformed prefix");
        let location = super::location_at(&source, offset);

        assert_eq!(location.line, 2, "CRLF advances one line");
        assert_eq!(
            location.column, 9,
            "the column counts the bytes before the prefix on its line"
        );
    }

    #[test]
    fn root_list_detects_task_and_sub_task_levels() {
        let task = source_text("- [ ] 1.1.1. Task.\n");
        let sub_task = source_text("- [ ] 1.1.1.1. Sub-task.\n");
        assert_eq!(
            classify_root_list(&first_list(&task), &task).expect("task root"),
            RootListClass::Task,
        );
        assert_eq!(
            classify_root_list(&first_list(&sub_task), &sub_task).expect("sub-task root"),
            RootListClass::SubTask,
        );
    }
}
