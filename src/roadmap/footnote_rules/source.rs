//! Definition source ownership when replacement or list merging splits a tree.
//!
//! Each definition owns its source lines except lines owned by definitions
//! promoted out of it. Positions key duplicate labels independently. Source is
//! the aligned original block, so retained bytes never come from another file.

use std::collections::{BTreeMap, BTreeSet};

use markdown::mdast::Node;

use super::labels::definition_label;
use crate::roadmap::render::{continuation_cut, dedent_definition};

/// Source fragments keyed by the original definition's unique source offset.
#[derive(Default)]
pub(super) struct DefinitionSources(BTreeMap<usize, String>);

/// A projection of one aligned original block into individual definition owners.
struct Projection<'a> {
    /// Block lines with their original terminators.
    lines: Vec<&'a str>,
    /// Document line corresponding to the first block line.
    first_line: usize,
    /// Labels to prune, or None to split every definition.
    replaced: Option<&'a BTreeSet<String>>,
    /// Independent blocks for promoted definitions.
    sources: DefinitionSources,
}

/// One surviving definition, ready to splice into its original ancestor.
struct Survivor {
    /// Document offset of the original opener.
    offset: usize,
    /// Surviving source without its ancestor indentation.
    raw: String,
}

impl DefinitionSources {
    /// Lift all nested definitions into independent source owners.
    pub(super) fn split(root: &Node, source: Option<&str>) -> Self {
        Self::project(root, source, None)
    }

    /// Remove replaced wrappers and keep surviving descendants in source order.
    pub(super) fn prune(root: &Node, source: Option<&str>, replaced: &BTreeSet<String>) -> Self {
        Self::project(root, source, Some(replaced))
    }

    /// Consume the source owned by this exact positioned definition.
    pub(super) fn take(&mut self, node: &Node) -> Option<String> {
        self.0.remove(&node.position()?.start.offset)
    }

    /// Project only positioned source, leaving synthetic nodes to the renderer.
    fn project(root: &Node, source: Option<&str>, replaced: Option<&BTreeSet<String>>) -> Self {
        let Some(position) = root.position() else {
            return Self::default();
        };
        let Some(block) = source else {
            return Self::default();
        };
        let mut projection = Projection {
            lines: block.split_inclusive('\n').collect(),
            first_line: position.start.line,
            replaced,
            sources: Self::default(),
        };
        if replaced.is_some() && !projection.has_replacement(root) {
            return Self::default();
        }
        for part in projection.definition(root) {
            projection.sources.0.insert(part.offset, part.raw);
        }
        projection.sources
    }
}

impl Projection<'_> {
    /// Render each owner from its own original lines, applying descendant edits.
    fn definition(&mut self, node: &Node) -> Vec<Survivor> {
        let children = direct_definitions(node);
        if self.is_replaced(node) {
            return children
                .into_iter()
                .flat_map(|child| self.definition(child))
                .collect();
        }
        let mut edits = Vec::new();
        for child in children {
            if self.replaced.is_some() && !self.has_replacement(child) {
                continue;
            }
            let surviving = self.definition(child);
            let Some((start, end, prefix)) = self.span(child) else {
                return Vec::new();
            };
            let replacement = if self.replaced.is_some() {
                join_survivors(
                    &surviving,
                    prefix,
                    self.lines.get(start).copied().unwrap_or_default(),
                )
            } else {
                self.sources
                    .0
                    .extend(surviving.into_iter().map(|part| (part.offset, part.raw)));
                String::new()
            };
            edits.push((start, end, replacement));
        }
        match (node.position(), self.owner_source(node, edits)) {
            (Some(position), Some(raw)) => vec![Survivor {
                offset: position.start.offset,
                raw,
            }],
            _ => Vec::new(),
        }
    }

    /// Check only the current definition's label.
    fn is_replaced(&self, node: &Node) -> bool {
        self.replaced.is_some_and(|labels| {
            definition_label(node).is_some_and(|label| labels.contains(label))
        })
    }

    /// Avoid re-spelling untouched subtrees when their ancestor changes.
    fn has_replacement(&self, node: &Node) -> bool {
        self.is_replaced(node)
            || node
                .children()
                .is_some_and(|children| children.iter().any(|child| self.has_replacement(child)))
    }

    /// Locate complete source lines and the actual container prefix on the opener.
    fn span(&self, node: &Node) -> Option<(usize, usize, &str)> {
        let position = node.position()?;
        let start = position.start.line.checked_sub(self.first_line)?;
        // The parser can end a definition at column one of the following
        // blank line. The aligned slice stops before that line's contents.
        let end = position
            .end
            .line
            .checked_sub(self.first_line)?
            .checked_add(usize::from(position.end.column != 1))?
            .min(self.lines.len());
        let opener = self.lines.get(start)?;
        let marker = opener.find("[^")?;
        Some((start, end, opener.get(..marker)?))
    }

    /// Apply non-overlapping child edits before stripping enclosing syntax.
    fn owner_source(&self, node: &Node, edits: Vec<(usize, usize, String)>) -> Option<String> {
        let (start, end, prefix) = self.span(node)?;
        let mut raw = String::new();
        let mut next = start;
        let mut markers = Vec::new();
        for (child_start, child_end, replacement) in edits {
            raw.push_str(&self.lines.get(next..child_start)?.concat());
            let opener = self.lines.get(child_start)?;
            match replacement.as_str() {
                "" => markers.push((raw.len(), opener.split_once("[^")?.0)),
                text if child_end < end => raw.extend([text, line_ending(opener)]),
                text => raw.push_str(text),
            }
            next = child_end;
        }
        raw.push_str(&self.lines.get(next..end)?.concat());
        // Work backwards so inserting a marker cannot shift a pending offset.
        for (offset, marker) in markers.into_iter().rev() {
            restore_list_marker(&mut raw, offset, marker);
        }
        let content = raw.strip_prefix(prefix)?;
        Some(
            dedent_definition(content, prefix, 0)
                .trim_end_matches(['\r', '\n'])
                .to_owned(),
        )
    }
}

/// Find definitions owned directly by a definition, traversing intervening containers.
fn direct_definitions(node: &Node) -> Vec<&Node> {
    let mut found = Vec::new();
    if let Some(children) = node.children() {
        for child in children {
            if matches!(child, Node::FootnoteDefinition(_)) {
                found.push(child);
            } else {
                found.extend(direct_definitions(child));
            }
        }
    }
    found
}

/// Keep the wrapper's line endings and indentation when lifting descendants.
fn join_survivors(parts: &[Survivor], prefix: &str, opener: &str) -> String {
    let separator = if opener.ends_with("\r\n") {
        "\r\n\r\n"
    } else {
        "\n\n"
    };
    let continuation = continuation_prefix(prefix);
    let mut rendered = String::new();
    for (index, part) in parts.iter().enumerate() {
        if index != 0 {
            rendered.push_str(separator);
        }
        let first_prefix = if index == 0 { prefix } else { &continuation };
        append_survivor(&mut rendered, part, first_prefix, &continuation);
    }
    rendered
}

/// Attach the opener once, then use indentation for later paragraphs.
fn append_survivor(rendered: &mut String, part: &Survivor, opener: &str, continuation: &str) {
    for (index, line) in part.raw.split_inclusive('\n').enumerate() {
        if !line.trim_matches(['\r', '\n']).is_empty() {
            rendered.push_str(if index == 0 { opener } else { continuation });
        }
        rendered.push_str(line);
    }
}

/// List and checkbox markers belong only on the first line. Quotes and
/// whitespace remain part of the prefix on every continuation.
fn continuation_prefix(prefix: &str) -> String {
    prefix
        .chars()
        .map(|ch| match ch {
            '>' | ' ' | '\t' => ch,
            _ => ' ',
        })
        .collect()
}

/// If the first block of a list item disappears, its marker belongs to the
/// next surviving block in that item. An outdented sibling starts a new item.
fn restore_list_marker(raw: &mut String, offset: usize, marker: &str) {
    let continuation = continuation_prefix(marker);
    if continuation == marker {
        return;
    }
    let Some(tail) = raw.get(offset..) else {
        return;
    };
    let depth = continuation.matches('>').count();
    let mut following = tail;
    for line in tail.split_inclusive('\n') {
        if !is_container_blank(line, depth) {
            break;
        }
        following = following.get(line.len()..).unwrap_or_default();
    }
    if let Some((bytes, remainder)) = continuation_cut(following, &continuation) {
        let end = raw.len() - following.len() + bytes;
        raw.replace_range(offset..end, &format!("{marker}{}", " ".repeat(remainder)));
    }
}

/// A quoted blank may separate two blocks in the same list item.
fn is_container_blank(line: &str, depth: usize) -> bool {
    let content = line.trim_matches([' ', '\t', '\r', '\n']);
    content.is_empty()
        || (content.matches('>').count() == depth
            && content.trim_matches(['>', ' ', '\t']).is_empty())
}

/// Reuse the original line ending at a splice boundary.
fn line_ending(line: &str) -> &'static str { if line.ends_with("\r\n") { "\r\n" } else { "\n" } }

#[cfg(test)]
mod tests {
    //! Source-level checks for list markers moved past removed definitions.

    use rstest::rstest;

    use super::restore_list_marker;

    #[rstest]
    fn non_breaking_space_remains_a_paragraph() {
        let mut raw = String::from("\n      \u{a0}\n\n      Keep.\n");
        restore_list_marker(&mut raw, 0, "    - ");
        assert_eq!(
            raw, "    - \u{a0}\n\n      Keep.\n",
            "the marker belongs on the non-breaking space paragraph"
        );
    }
}
