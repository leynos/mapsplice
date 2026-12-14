//! Located diagnostics shared by the export adapters.
//!
//! Every export adapter fails closed with a source location, and each one
//! builds the same `InvalidRoadmap` value the same way. Keeping the two
//! constructors here means the location policy is stated once, so a change to
//! how a position becomes a `SourceLocation` cannot drift between the block,
//! detail and table adapters.

use markdown::{mdast::Node, unist::Position};

use crate::{error::MapspliceError, roadmap::source_location::source_location};

/// Build a located diagnostic for an unsupported node.
pub(super) fn invalid_node(node: &Node, message: &str) -> MapspliceError {
    invalid_at(node.position(), message.to_owned())
}

/// Build a located invalid-roadmap diagnostic.
pub(super) fn invalid_at(position: Option<&Position>, message: String) -> MapspliceError {
    MapspliceError::InvalidRoadmap {
        message,
        location: position.map(source_location),
    }
}
