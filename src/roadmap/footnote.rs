//! GFM footnote definitions as roadmap-transparent content.
//!
//! A footnote definition (`[^1]: Background reference.`) is citation material,
//! not roadmap structure. It carries no anchor, so it can neither be addressed
//! by an edit nor contribute to the exported document. Treating it as content
//! would also make a cited sentence look like a `Requires` clause or an
//! unlabelled step question, so every adapter that reads roadmap content asks
//! this module before it looks at a block.
//!
//! The definition itself stays in the parsed document as preserved Markdown, so
//! F1 content preservation keeps it byte-exact at the position the author wrote
//! it, including after the last phase.
//!
//! Presence is decided by node kind alone. The `markdown` crate only produces
//! `FootnoteDefinition` for a definition the GFM extension recognized in the
//! document content type, and the roadmap parser then keeps it as a body block;
//! there is no decoded-text spelling that could masquerade as one.

use markdown::mdast::Node;

/// Return whether a block is a footnote definition rather than roadmap content.
///
/// # Examples
///
/// ```rust
/// # use mapsplice::doctest_support::is_footnote_definition;
/// use markdown::{ParseOptions, mdast::Node, to_mdast};
///
/// let tree = to_mdast("[^1]: Note.\n", &ParseOptions::gfm())?;
/// let Node::Root(root) = &tree else {
///     unreachable!("markdown documents parse into root nodes");
/// };
/// let definition = root
///     .children
///     .first()
///     .expect("root should contain the definition");
///
/// assert!(
///     is_footnote_definition(definition),
///     "a parsed `[^1]:` block must classify as a footnote definition"
/// );
/// # Ok::<(), markdown::message::Message>(())
/// ```
#[must_use]
pub const fn is_footnote_definition(node: &Node) -> bool {
    matches!(node, Node::FootnoteDefinition(_))
}

/// Return the normalized label a definition node declares, if it declares one.
///
/// `identifier` is the case-folded, whitespace-collapsed form GFM uses to match
/// a definition to its citations, so it is the right key for asking whether two
/// definitions would compete for the same citation.
pub(super) const fn definition_label(node: &Node) -> Option<&str> {
    match node {
        Node::FootnoteDefinition(definition) => Some(definition.identifier.as_str()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for definition recognition.

    use markdown::{ParseOptions, mdast::Node, to_mdast};

    use super::is_footnote_definition;

    /// Parse a document and return its top-level nodes.
    fn blocks(source: &str) -> Vec<Node> {
        match to_mdast(source, &ParseOptions::gfm()).expect("fixture should parse") {
            Node::Root(root) => root.children,
            other => vec![other],
        }
    }

    #[test]
    fn definition_is_recognized_and_other_blocks_are_not() {
        let nodes = blocks("Paragraph.\n\n[^1]: Note.\n\n- item\n");

        let recognized = nodes.iter().map(is_footnote_definition).collect::<Vec<_>>();

        assert_eq!(
            recognized,
            vec![false, true, false],
            "only the definition block may be treated as citation material"
        );
    }
}
