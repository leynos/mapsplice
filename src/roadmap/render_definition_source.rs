//! Source reuse for citations inside containers changed only by dependency edits.
//!
//! Dependency traversal treats definitions as leaves. List and blockquote
//! descendants therefore retain their original definition nodes, even when a
//! sibling's dependency changes. Top-level definitions may have been split or
//! moved from another document, so their canonical render receives no source.

use markdown::mdast::Node;

/// Restrict document provenance to containers whose definitions remain intact.
pub(super) fn container_source<'a>(node: &Node, source: Option<&'a str>) -> Option<&'a str> {
    matches!(
        node,
        Node::List(_)
            | Node::Blockquote(_)
            | Node::Paragraph(_)
            | Node::Heading(_)
            | Node::Table(_)
    )
    .then_some(source)
    .flatten()
}

/// Reuse an unchanged definition's spelling at its new container indentation.
pub(super) fn preserved_definition(
    node: &Node,
    source: Option<&str>,
    indent: usize,
) -> Option<String> {
    if !matches!(node, Node::FootnoteDefinition(_)) {
        return None;
    }
    let position = node.position()?;
    let raw = source?.get(position.start.offset..position.end.offset)?;
    let padding = position.start.column.saturating_sub(1);
    let mut rendered = String::new();
    for (index, line) in raw.split_inclusive('\n').enumerate() {
        let content = if index == 0 {
            line
        } else {
            remove_indentation(line, padding)
        };
        if !content.trim_matches(['\r', '\n']).is_empty() {
            rendered.push_str(&" ".repeat(indent));
        }
        rendered.push_str(content);
    }
    Some(rendered)
}

/// Remove only indentation contributed by an enclosing Markdown container.
fn remove_indentation(line: &str, width: usize) -> &str {
    let available = line
        .bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t' | b'>'))
        .count();
    line.get(available.min(width)..).unwrap_or(line)
}

#[cfg(test)]
mod tests {
    //! Raw citation source survives canonical rendering of its parent container.

    use markdown::{ParseOptions, to_mdast};
    use rstest::rstest;

    use super::*;

    /// Locate the first nested definition in a parsed Markdown tree.
    fn definition(node: &Node) -> Option<&Node> {
        if matches!(node, Node::FootnoteDefinition(_)) {
            Some(node)
        } else {
            node.children()?.iter().find_map(definition)
        }
    }

    #[rstest]
    #[case::list(
        "- bullet\n\n  [^n]:   first\n      second",
        "[^n]:   first\n    second"
    )]
    #[case::quote("> [^n]:   first\n>     second", "[^n]:   first\n    second")]
    #[case::crlf(
        "- bullet\r\n\r\n  [^n]:   first\r\n      second",
        "[^n]:   first\r\n    second"
    )]
    fn nested_definition_keeps_content_bytes(#[case] source: &str, #[case] expected: &str) {
        let root = to_mdast(source, &ParseOptions::gfm()).expect("source should parse");
        let node = definition(&root).expect("source should contain a definition");
        assert_eq!(
            preserved_definition(node, Some(source), 0).as_deref(),
            Some(expected),
            "container removal must retain definition whitespace and line endings"
        );
    }
}
