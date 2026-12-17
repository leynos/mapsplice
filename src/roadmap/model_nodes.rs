//! Edits that move or clear preserved Markdown source.
//!
//! A child module of `model` so it can touch `MarkdownNodes`' private fields. It
//! exists to keep `model.rs` under the 400-line module limit while giving the
//! footnote-preservation code one place to move a node together with its
//! preserved bytes.

use markdown::mdast::Node;

use super::MarkdownNodes;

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

    /// Prepend nodes with their preserved source, keeping their relative order.
    ///
    /// Used when definitions rescued from an earlier section join a later one.
    /// GFM resolves a citation to the *first* definition with its label, so
    /// putting the earlier definitions first keeps every surviving citation
    /// pointing at the content it pointed at before the edit.
    pub(crate) fn prepend_nodes_with_source(&mut self, moved: Vec<(Node, Option<String>)>) {
        let mut nodes = Vec::with_capacity(self.nodes.len() + moved.len());
        let mut blocks = Vec::with_capacity(self.original_blocks.len() + moved.len());
        for (node, source) in moved {
            nodes.push(node);
            blocks.push(source);
        }
        nodes.append(&mut self.nodes);
        blocks.append(&mut self.original_blocks);
        self.nodes = nodes;
        self.original_blocks = blocks;
    }

    /// Append nodes with their preserved source, keeping their relative order.
    ///
    /// Used when definitions rescued from a *later* section join an earlier
    /// one: GFM resolves a citation to the first definition with its label, so
    /// the surviving region's own definitions must keep precedence and the
    /// rescued ones render after them.
    pub(crate) fn append_nodes_with_source(&mut self, moved: Vec<(Node, Option<String>)>) {
        for (node, source) in moved {
            self.push_node_with_source(node, source);
        }
    }

    /// Clear preserved source for blocks that differ from `before`.
    ///
    /// A dependency rewrite mutates only the text nodes carrying a changed
    /// anchor, so every other block in the collection still matches its own
    /// preserved bytes. A blanket invalidation forces those untouched blocks
    /// through the canonical renderer, which re-spells a sibling paragraph that
    /// cites an entity-bearing footnote label, and which cannot express a
    /// sibling definition holding an inline image. Comparing each block with
    /// its snapshot keeps exactly the changed blocks rendering canonically.
    pub(crate) fn clear_changed_original_blocks(&mut self, before: &[Node]) {
        for ((node, source), previous) in self
            .nodes
            .iter()
            .zip(self.original_blocks.iter_mut())
            .zip(before)
        {
            if node != previous {
                *source = None;
            }
        }
    }
}
