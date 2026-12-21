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
pub(crate) fn preserved_definition(
    node: &Node,
    source: Option<&str>,
    indent: usize,
) -> Option<String> {
    if !matches!(node, Node::FootnoteDefinition(_)) {
        return None;
    }
    let position = node.position()?;
    let document = source?;
    let raw = document.get(position.start.offset..position.end.offset)?;
    let line_start = document
        .get(..position.start.offset)?
        .rfind('\n')
        .map_or(0, |index| index + 1);
    let prefix = document.get(line_start..position.start.offset)?;
    if prefix.bytes().all(|byte| matches!(byte, b' ' | b'\t'))
        && indentation_width(prefix.as_bytes()) == indent
    {
        return Some(format!("{prefix}{raw}"));
    }
    Some(dedent_definition(raw, prefix, indent))
}

/// Remove enclosing list and quote syntax while retaining definition content bytes.
pub(crate) fn dedent_definition(raw: &str, prefix: &str, indent: usize) -> String {
    let parts = ContainerPrefix::parse(prefix.as_bytes());
    let mut rendered = String::new();
    for (index, line) in raw.split_inclusive('\n').enumerate() {
        let content = if index == 0 {
            line.to_owned()
        } else {
            parts.remove(line)
        };
        if !content.trim_matches(['\r', '\n']).is_empty() {
            rendered.push_str(&" ".repeat(indent));
        }
        rendered.push_str(&content);
    }
    rendered
}

/// An ancestor list's indentation or a blockquote marker.
#[derive(Clone, Copy)]
enum PrefixPart {
    /// Number of columns occupied by an ancestor.
    Indent(usize),
    /// One blockquote marker with optional padding.
    Quote,
}

/// Parsed ancestor syntax used only when relocating a definition's source.
struct ContainerPrefix(Vec<PrefixPart>);

impl ContainerPrefix {
    /// Separate quote markers from indentation contributed by other ancestors.
    fn parse(prefix: &[u8]) -> Self {
        let mut parts = Vec::new();
        let mut column = 0;
        for (index, segment) in prefix.split(|byte| *byte == b'>').enumerate() {
            let mut indent = segment;
            if index != 0 {
                parts.push(PrefixPart::Quote);
                column += 1;
            }
            if index != 0
                && let [padding @ (b' ' | b'\t'), rest @ ..] = segment
            {
                column = advance_column(column, *padding);
                indent = rest;
            }
            if !indent.is_empty() {
                let end = indent.iter().copied().fold(column, advance_column);
                parts.push(PrefixPart::Indent(end - column));
                column = end;
            }
        }
        Self(parts)
    }

    /// Strip ancestor syntax independently of its spelling on the opening line.
    ///
    /// A quote marker can omit its following space on a continuation line.
    /// Removing the opening line's byte width would then consume definition
    /// indentation and could detach a later paragraph from its definition.
    fn remove(&self, line: &str) -> String {
        if let Some((bytes, remainder)) = self.continuation_cut(line) {
            return format!(
                "{}{}",
                " ".repeat(remainder),
                line.get(bytes..).unwrap_or_default()
            );
        }
        // Lazy continuations can omit some enclosing markers.
        self.0
            .iter()
            .fold(line.to_owned(), |content, part| match part {
                PrefixPart::Indent(width) => remove_indent_columns(&content, *width),
                PrefixPart::Quote => content
                    .get(quote_prefix_length(content.as_bytes())..)
                    .unwrap_or(&content)
                    .to_owned(),
            })
    }
}

/// Count one quote marker and at most one following space or tab.
fn quote_prefix_length(line: &[u8]) -> usize {
    let spaces = line
        .iter()
        .take(3)
        .take_while(|byte| **byte == b' ')
        .count();
    if line.get(spaces) != Some(&b'>') {
        return 0;
    }
    let end = spaces + 1;
    end + usize::from(matches!(line.get(end), Some(b' ' | b'\t')))
}

/// Advance to the next four-column tab stop or consume one ordinary column.
const fn advance_column(column: usize, byte: u8) -> usize {
    if byte == b'\t' {
        (column + 1).next_multiple_of(4)
    } else {
        column + 1
    }
}

/// Count indentation columns using Markdown's four-column tab stops.
fn indentation_width(prefix: &[u8]) -> usize { prefix.iter().copied().fold(0, advance_column) }

/// Remove container columns, retaining the unconsumed portion of a tab.
fn remove_indent_columns(line: &str, width: usize) -> String {
    let (bytes, column) = indentation_cut(line, 0, width);
    format!(
        "{}{}",
        " ".repeat(column.saturating_sub(width)),
        line.get(bytes..).unwrap_or(line)
    )
}

/// Match a list continuation by column after any enclosing quote markers.
///
/// # Parameters
///
/// - `line` starts at the first surviving source line, including indentation.
/// - `prefix` is the opener with list markers replaced by spaces.
///
/// # Returns
///
/// The byte count to remove and the number of spaces to restore for a tab
/// crossing the target column. Returns `None` if the enclosing quote prefix
/// is missing or the indentation falls short. For example, a tab and two spaces
/// match a six-space prefix and yield `Some((3, 0))`.
pub(crate) fn continuation_cut(line: &str, prefix: &str) -> Option<(usize, usize)> {
    ContainerPrefix::parse(prefix.as_bytes()).continuation_cut(line)
}

impl ContainerPrefix {
    /// Match each ancestor at the current source column.
    fn continuation_cut(&self, line: &str) -> Option<(usize, usize)> {
        let mut bytes = 0;
        let mut column = 0;
        let mut remainder = 0;
        for &part in &self.0 {
            let tail = line.get(bytes..)?;
            match part {
                PrefixPart::Indent(width) => {
                    let target = column + width;
                    let (consumed, end) = indentation_cut(tail, column, target);
                    remainder = end.checked_sub(target)?;
                    column = end;
                    bytes += consumed;
                }
                PrefixPart::Quote => {
                    let length = quote_prefix_length(tail.as_bytes());
                    (length > 0).then_some(())?;
                    column = tail
                        .as_bytes()
                        .get(..length)?
                        .iter()
                        .copied()
                        .fold(column, advance_column);
                    bytes += length;
                    remainder = 0;
                }
            }
        }
        Some((bytes, remainder))
    }
}

/// Consume horizontal whitespace until the target column or the first content byte.
fn indentation_cut(line: &str, mut column: usize, width: usize) -> (usize, usize) {
    let mut bytes = 0;
    for byte in line.bytes() {
        if column >= width || !matches!(byte, b' ' | b'\t') {
            break;
        }
        column = advance_column(column, byte);
        bytes += 1;
    }
    (bytes, column)
}

#[cfg(test)]
mod tests {
    //! Raw citation source survives canonical rendering of its parent container.

    use markdown::{ParseOptions, to_mdast};
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case("    >  \t")]
    #[case("    >   ")]
    fn quoted_list_padding_ends_at_column_eight(#[case] prefix: &str) {
        let line = format!("{prefix}Keep.");
        assert_eq!(
            continuation_cut(&line, prefix),
            Some((8, 0)),
            "count padding from the quote's actual column"
        );
        assert_eq!(
            dedent_definition(&format!("First.\n{line}"), prefix, 0),
            "First.\nKeep.",
            "remove only container columns"
        );
    }

    #[rstest]
    #[case("\t  text", Some((3, 0)))]
    #[case("\t\ttext", Some((2, 2)))]
    #[case("\t text", None)]
    fn list_continuation_respects_tab_stops(
        #[case] line: &str,
        #[case] expected: Option<(usize, usize)>,
    ) {
        assert_eq!(
            continuation_cut(line, "      "),
            expected,
            "expected six columns before {line:?}"
        );
    }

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
    #[case::varying_quotes("> > [^n]: first\n>>\n>>     second", "[^n]: first\n\n    second")]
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
        let reparsed = to_mdast(expected, &ParseOptions::gfm()).expect("definition should reparse");
        let restored = definition(&reparsed).expect("rendering must retain the definition");
        assert_eq!(
            restored.children().map(Vec::len),
            node.children().map(Vec::len),
            "every continuation block must remain inside its definition"
        );
    }

    #[test]
    fn varying_quote_prefixes_keep_the_continuation_in_the_rendered_definition() {
        let source = "> > [^n]: first\n>>\n>>     second";
        let root = to_mdast(source, &ParseOptions::gfm()).expect("quoted definition should parse");
        let quote = root
            .children()
            .and_then(|nodes| nodes.first())
            .expect("a quote should exist");
        let rendered = crate::roadmap::render::render_block_in(quote, 0, Some(source))
            .expect("a quoted definition should render");
        let reparsed =
            to_mdast(&rendered, &ParseOptions::gfm()).expect("rendered quote should parse");
        let restored = definition(&reparsed).expect("definition should survive rendering");
        assert_eq!(
            restored.children().map(Vec::len),
            Some(2),
            "both paragraphs must remain in the nested footnote definition: {rendered:?}"
        );
    }
}
