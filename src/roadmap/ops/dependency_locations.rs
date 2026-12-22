//! Batch source-location lookup for grouped dependency text segments.
//!
//! Adjacent text nodes are flattened into one scan, so a candidate or keyword
//! range must be mapped back to the text node that owns it. This module groups
//! those requests by text node and resolves each node's ranges in one alignment
//! pass, avoiding a fresh alignment for every warning.

use std::{collections::BTreeMap, ops::Range};

use markdown::mdast::Node;

use super::super::source_location::{SourceLocation, source_locations_at};

/// Resolve source locations for `(node index, local range)` requests.
pub(super) fn locate_group_ranges(
    nodes: &[Node],
    document: Option<&str>,
    requests: &[(usize, Range<usize>)],
) -> Vec<Option<SourceLocation>> {
    let mut results = vec![None; requests.len()];
    for (node_index, bucket) in group_requests(requests) {
        locate_node_ranges(nodes.get(node_index), bucket, document, &mut results);
    }
    results
}

/// Resolve source locations for optional `(node index, local range)` slots.
///
/// Each result stays keyed by its slot, and only populated placements form the
/// request list, so resolving one placement class cannot shift another's
/// locations.
pub(super) fn locate_group_placements(
    nodes: &[Node],
    document: Option<&str>,
    placements: &[Option<(usize, Range<usize>)>],
) -> Vec<Option<SourceLocation>> {
    let (slots, requests): (Vec<usize>, Vec<(usize, Range<usize>)>) = placements
        .iter()
        .enumerate()
        .filter_map(|(slot, placement)| {
            placement
                .as_ref()
                .map(|candidate| (slot, candidate.clone()))
        })
        .unzip();
    let located = locate_group_ranges(nodes, document, &requests);
    let mut results = vec![None; placements.len()];
    for (slot, location) in slots.into_iter().zip(located) {
        store_group_location(&mut results, slot, location);
    }
    results
}

/// Group requests by their owning node index in request order.
fn group_requests(
    requests: &[(usize, Range<usize>)],
) -> BTreeMap<usize, Vec<(usize, Range<usize>)>> {
    let mut buckets: BTreeMap<usize, Vec<(usize, Range<usize>)>> = BTreeMap::new();
    for (request_index, (node_index, range)) in requests.iter().enumerate() {
        buckets
            .entry(*node_index)
            .or_default()
            .push((request_index, range.clone()));
    }
    buckets
}

/// Resolve one text node's ranges and store each result at its request slot.
fn locate_node_ranges(
    node: Option<&Node>,
    bucket: Vec<(usize, Range<usize>)>,
    document: Option<&str>,
    results: &mut [Option<SourceLocation>],
) {
    let Some(Node::Text(text)) = node else {
        return;
    };
    let ranges: Vec<Range<usize>> = bucket.iter().map(|(_, range)| range.clone()).collect();
    let locations = source_locations_at(text, document, &ranges);
    for ((request_index, _), location) in bucket.into_iter().zip(locations) {
        store_group_location(results, request_index, location);
    }
}

/// Store one resolved location when its result slot exists.
fn store_group_location(
    results: &mut [Option<SourceLocation>],
    request_index: usize,
    location: Option<SourceLocation>,
) {
    if let Some(slot) = results.get_mut(request_index) {
        *slot = location;
    }
}
