//! Domain-owned list-item events built from the Markdown AST.
//!
//! Recognition and partitioning are decisions the proof programme wants to
//! reach. mdast nodes cannot cross that boundary, so the adapter reduces each
//! list item to a [`BlockEvent`] carrying only the fields those decisions use:
//! the item's index, byte spans, checkbox state and the containing list's
//! ordered flag.
//!
//! The mdast traversal and the relation between a node and its event stay
//! adapter-owned. `docs/verification.md` records that boundary as conditional
//! rather than proved; the kernels below trust the fields once
//! [`validate_events`] has checked their ordering, bounds and character
//! alignment against the source.
//!
//! A head span names the opening plain-text node, which is where a structural
//! prefix lives. An item without one is ordinary body content for
//! classification, even if a later paragraph or nested block is numbered.

use markdown::mdast::{List, ListItem, Node, Paragraph, Text};

use crate::roadmap::error::{RoadmapError, RoadmapResult};

/// One list item, reduced to the fields recognition and partitioning use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct BlockEvent {
    /// Position of the item in its containing list.
    pub(super) index: usize,
    /// First byte of the whole item, including its marker.
    pub(super) start: usize,
    /// First byte after the whole item.
    pub(super) end: usize,
    /// First byte of the opening plain-text head, when one exists.
    pub(super) head_start: Option<usize>,
    /// First byte after the opening plain-text head.
    pub(super) head_end: Option<usize>,
    /// Checklist state supplied by the Markdown parser.
    pub(super) checked: Option<bool>,
    /// Whether the containing list is ordered.
    pub(super) ordered: bool,
}

/// Build one event per list item, preserving source order.
#[must_use]
pub(super) fn list_item_events(list: &List) -> Vec<BlockEvent> {
    list.children
        .iter()
        .enumerate()
        .filter_map(|(index, node)| match node {
            Node::ListItem(item) => Some(item_event(index, item, list.ordered)),
            _ => None,
        })
        .collect()
}

/// Reduce one mdast list item to its event.
fn item_event(index: usize, item: &ListItem, ordered: bool) -> BlockEvent {
    let position = item.position.as_ref();
    let head = head_text(item).and_then(|text| text.position.as_ref());
    BlockEvent {
        index,
        start: position.map_or(0, |point| point.start.offset),
        end: position.map_or(0, |point| point.end.offset),
        head_start: head.map(|point| point.start.offset),
        head_end: head.map(|point| point.end.offset),
        checked: item.checked,
        ordered,
    }
}

/// Return the opening paragraph's first text node, when it has one.
fn head_text(item: &ListItem) -> Option<&Text> {
    let Some(Node::Paragraph(Paragraph { children, .. })) = item.children.first() else {
        return None;
    };
    children.first().and_then(|node| match node {
        Node::Text(text) => Some(text),
        _ => None,
    })
}

/// Validate event order, bounds, character alignment and head containment.
///
/// Returns [`RoadmapError::InvalidRoadmap`] when an event lies outside the
/// source, runs backwards, starts before its predecessor, does not land on a
/// UTF-8 character boundary, or has a head span outside its item.
pub(super) fn validate_events(events: &[BlockEvent], source: &str) -> RoadmapResult<()> {
    let mut previous_start = 0usize;
    for event in events {
        validate_event_span(event, source, previous_start)?;
        validate_head_span(event, source)?;
        previous_start = event.start;
    }
    Ok(())
}

/// Validate one event's item span and source order.
fn validate_event_span(
    event: &BlockEvent,
    source: &str,
    previous_start: usize,
) -> RoadmapResult<()> {
    if event.start > event.end {
        return Err(invalid("a list item event must end at or after it starts"));
    }
    if event.end > source.len() {
        return Err(invalid("a list item event must lie within the source"));
    }
    if event.start < previous_start {
        return Err(invalid("list item events must be in source order"));
    }
    if !source.is_char_boundary(event.start) || !source.is_char_boundary(event.end) {
        return Err(invalid(
            "list item event spans must land on UTF-8 character boundaries",
        ));
    }
    Ok(())
}

/// Validate one event's optional head span.
fn validate_head_span(event: &BlockEvent, source: &str) -> RoadmapResult<()> {
    let (Some(head_start), Some(head_end)) = (event.head_start, event.head_end) else {
        return if event.head_start == event.head_end {
            Ok(())
        } else {
            Err(invalid("a list item head span must supply both ends"))
        };
    };
    if head_start > head_end {
        return Err(invalid(
            "a list item head span must end at or after it starts",
        ));
    }
    if head_start < event.start || head_end > event.end {
        return Err(invalid("a list item head span must sit inside its item"));
    }
    if !source.is_char_boundary(head_start) || !source.is_char_boundary(head_end) {
        return Err(invalid(
            "a list item head span must land on character boundaries",
        ));
    }
    Ok(())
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
    //! Adapter witnesses for the mdast-to-event relation.

    use markdown::{ParseOptions, mdast::Node, to_mdast};

    use super::{list_item_events, validate_events};

    /// Parse a list and return its events.
    fn events(source: &str) -> (Vec<super::BlockEvent>, markdown::mdast::List) {
        let Node::Root(root) = to_mdast(source, &ParseOptions::gfm()).expect("source parses")
        else {
            panic!("a document parses into a root node");
        };
        let Some(Node::List(list)) = root.children.into_iter().next() else {
            panic!("the fixture must contain a list");
        };
        let events = list_item_events(&list);
        (events, list)
    }

    #[test]
    fn events_cover_every_item_in_source_order() {
        let source = "- [ ] 1.1.1. One\n- [ ] 1.1.2. Two\n";
        let (events, list) = events(source);

        assert_eq!(
            events.len(),
            list.children.len(),
            "every list item must produce exactly one event"
        );
        assert_eq!(
            events.iter().map(|event| event.index).collect::<Vec<_>>(),
            vec![0, 1],
            "event indices must preserve source order"
        );
        let first = events.first().expect("the fixture has a first event");
        let second = events.get(1).expect("the fixture has a second event");
        assert!(first.start < second.start, "event spans must be monotone");
        validate_events(&events, source).expect("adapter events must validate");
    }

    #[test]
    fn a_multibyte_head_span_stays_on_character_boundaries() {
        let source = "- [ ] 1.1.1. Tαsk\n";
        let (events, _list) = events(source);

        let event = events.first().expect("the fixture has one event");
        assert_eq!(
            event.head_start,
            Some(6),
            "the head starts after the checkbox marker"
        );
        assert_eq!(
            event.head_end,
            Some(18),
            "α contributes two bytes to the head end"
        );
        validate_events(&events, source).expect("UTF-8 boundaries must validate");
    }

    /// Build a bare event with the supplied span.
    const fn event(start: usize, end: usize) -> super::BlockEvent {
        super::BlockEvent {
            index: 0,
            start,
            end,
            head_start: None,
            head_end: None,
            checked: None,
            ordered: false,
        }
    }

    #[test]
    fn reversed_and_out_of_order_events_are_rejected() {
        let reversed = event(3, 1);
        let reversed_error =
            validate_events(&[reversed], "abc").expect_err("a reversed event must fail");
        assert!(
            reversed_error
                .to_string()
                .contains("end at or after it starts"),
            "unexpected error: {reversed_error}"
        );

        let out_of_order = [event(2, 3), event(1, 2)];
        let order_error =
            validate_events(&out_of_order, "abc").expect_err("out-of-order events must fail");
        assert!(
            order_error.to_string().contains("source order"),
            "unexpected error: {order_error}"
        );
    }

    #[test]
    fn event_spans_must_land_on_character_boundaries() {
        let source = "aα";
        let error = validate_events(&[event(0, 2)], source)
            .expect_err("an event ending inside a scalar must fail");

        assert!(
            error.to_string().contains("character boundaries"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn head_spans_must_be_ordered_contained_and_aligned() {
        let mut reversed = event(0, 3);
        reversed.head_start = Some(2);
        reversed.head_end = Some(1);
        let head_order_error =
            validate_events(&[reversed], "abc").expect_err("a reversed head span must fail");
        assert!(
            head_order_error.to_string().contains("head span must end"),
            "unexpected error: {head_order_error}"
        );

        let mut outside = event(1, 2);
        outside.head_start = Some(0);
        outside.head_end = Some(2);
        let head_containment_error =
            validate_events(&[outside], "abc").expect_err("a head span outside its item must fail");
        assert!(
            head_containment_error
                .to_string()
                .contains("sit inside its item"),
            "unexpected error: {head_containment_error}"
        );

        let mut partial = event(0, 1);
        partial.head_start = Some(0);
        let head_partial_error =
            validate_events(&[partial], "abc").expect_err("a half head span must fail");
        assert!(
            head_partial_error.to_string().contains("supply both ends"),
            "unexpected error: {head_partial_error}"
        );
    }

    #[test]
    fn a_head_span_outside_its_item_is_rejected() {
        let source = "- [ ] 1.1.1. One\n";
        let (mut events, _list) = events(source);
        let Some(event) = events.first_mut() else {
            panic!("the fixture has one event");
        };
        event.head_start = Some(event.start);
        event.head_end = Some(source.len());

        let error =
            validate_events(&events, source).expect_err("a head span beyond the item must fail");
        assert!(
            error.to_string().contains("sit inside its item"),
            "unexpected error: {error}"
        );
    }
}
