//! Edits that move or clear preserved Markdown source.
//!
//! A child module of `model` so it can touch `MarkdownNodes`' private fields. It
//! exists to keep `model.rs` under the 400-line module limit while giving the
//! footnote-preservation code one place to move a node together with its
//! preserved bytes.

use markdown::mdast::Node;

use super::MarkdownNodes;
use crate::roadmap::footnote::is_footnote_definition;

impl MarkdownNodes {
    /// Take every node with its preserved source, leaving the collection empty.
    ///
    /// Paired so a caller can move nodes between collections without losing
    /// their bytes; see [`Self::push_node_with_source`].
    pub(crate) fn take_nodes_with_source(&mut self) -> Vec<(Node, Option<String>)> {
        let blocks = std::mem::take(&mut self.original_blocks);
        std::mem::take(&mut self.nodes)
            .into_iter()
            .zip(blocks)
            .collect()
    }

    /// Append one node with its already-computed preserved source, as when a
    /// definition moves ahead of a later task list.
    pub(crate) fn push_node_with_source(&mut self, node: Node, source: Option<String>) {
        self.nodes.push(node);
        self.original_blocks.push(source);
    }

    /// Clear preserved source except for footnote definitions.
    ///
    /// A dependency rewrite never descends into a definition, so its bytes are
    /// still valid and must survive a sibling rewrite. Clearing every block
    /// would force the untouched definition through the canonical renderer,
    /// which cannot express all valid definition content, such as an image.
    pub(crate) fn clear_original_blocks_except_definitions(&mut self) {
        for (node, source) in self.nodes.iter().zip(self.original_blocks.iter_mut()) {
            if !is_footnote_definition(node) {
                *source = None;
            }
        }
    }
}
