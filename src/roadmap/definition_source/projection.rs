//! Definition source ownership when replacement or list merging splits a tree.
//!
//! Each definition owns its source lines except lines owned by definitions
//! promoted out of it. Positions key duplicate labels independently. Source is
//! the aligned original block, so retained bytes never come from another file.

use std::collections::{BTreeMap, BTreeSet};

use markdown::mdast::Node;

use super::{continuation_cut, dedent_definition, source_lines};
use crate::roadmap::footnote::definition_label;

/// Source fragments keyed by the original definition's unique source offset.
#[derive(Default)]
pub(in crate::roadmap) struct DefinitionSources(BTreeMap<usize, String>);

/// A projection of one aligned original block into individual definition owners.
struct Projection<'a> {
    /// Block lines with their original terminators.
    lines: Vec<&'a str>,
    /// Document line corresponding to the first block line.
    first_line: usize,
    /// First definition offset on each document line, before any dedentation.
    openers: BTreeMap<usize, usize>,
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
    pub(in crate::roadmap) fn split(root: &Node, source: Option<&str>) -> Self {
        Self::project(root, source, None)
    }

    /// Remove replaced wrappers and keep surviving descendants in source order.
    pub(in crate::roadmap) fn prune(
        root: &Node,
        source: Option<&str>,
        replaced: &BTreeSet<String>,
    ) -> Self {
        Self::project(root, source, Some(replaced))
    }

    /// Consume the source owned by this exact positioned definition.
    pub(in crate::roadmap) fn take(&mut self, node: &Node) -> Option<String> {
        self.0.remove(&node.position()?.start.offset)
    }

    /// Pair a pruned owner with positions in its shortened source block.
    ///
    /// For example, removing the first child shifts every later sibling.
    /// Keep the original inline nodes because their references may resolve
    /// against definitions outside this block.
    pub(in crate::roadmap) fn take_pruned(&mut self, node: &mut Node) -> Option<String> {
        let raw = self.take(node)?;
        let parsed = crate::roadmap::parse::parse_root(&raw).ok()?;
        let [owner] = parsed.children.as_slice() else {
            return None;
        };
        align_definition(node, owner)?;
        Some(raw)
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
            lines: source_lines(block).collect(),
            first_line: position.start.line,
            openers: BTreeMap::new(),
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

impl<'a> Projection<'a> {
    /// Render each owner from its own original lines, applying descendant edits.
    fn definition(&mut self, node: &Node) -> Vec<Survivor> {
        if let Some(position) = node.position() {
            self.openers
                .entry(position.start.line)
                .or_insert(position.start.offset);
        }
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
            let Some(edit) = self.child_edit(node, child) else {
                return Vec::new();
            };
            edits.push(edit);
        }
        match (node.position(), self.owner_source(node, edits)) {
            (Some(position), Some(raw)) => vec![Survivor {
                offset: position.start.offset,
                raw,
            }],
            _ => Vec::new(),
        }
    }

    /// Prepare a child splice while preserving a shared parent opener.
    fn child_edit(&mut self, node: &Node, child: &Node) -> Option<(usize, usize, String)> {
        let surviving = self.definition(child);
        let (start, end, prefix) = self.span(child)?;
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
        // The first child can start on the owner's line. Its positioned
        // prefix already includes the exact owner opener in that case.
        let shared = node.position()?.start.line == child.position()?.start.line;
        let text = if shared && replacement.is_empty() {
            prefix.trim_end_matches([' ', '\t']).to_owned()
        } else {
            replacement
        };
        Some((start, end, text))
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
    fn span(&self, node: &Node) -> Option<(usize, usize, &'a str)> {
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
        let opener = *self.lines.get(start)?;
        // Source may already have been dedented. Offsets relative to the
        // first definition on the same line still identify compact children.
        let first = self.openers.get(&position.start.line)?;
        let delta = position.start.offset.checked_sub(*first)?;
        let marker = opener.find("[^")?.checked_add(delta)?;
        if !opener.get(marker..)?.starts_with("[^") {
            return None;
        }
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
            dedent_definition(content, &owner_indent(prefix), 0)
                .trim_end_matches(['\r', '\n'])
                .to_owned(),
        )
    }
}

/// Match each level by label and occurrence, including duplicate siblings.
fn align_definition(node: &mut Node, owner: &Node) -> Option<()> {
    if definition_label(node)? != definition_label(owner)? {
        return None;
    }
    let mut children = direct_definitions(owner).into_iter();
    align_children(node, &mut children)?;
    if children.next().is_some() {
        return None;
    }
    node.position_set(owner.position().cloned());
    Some(())
}

/// Skip intervening containers just as `direct_definitions` does.
fn align_children<'a>(node: &mut Node, owners: &mut impl Iterator<Item = &'a Node>) -> Option<()> {
    for child in node.children_mut().into_iter().flatten() {
        if matches!(child, Node::FootnoteDefinition(_)) {
            align_definition(child, owners.next()?)?;
        } else {
            align_children(child, owners)?;
        }
    }
    Some(())
}

/// A compact ancestor contributes four continuation columns regardless of
/// label length. Keep preceding list and quote syntax in the container prefix.
fn owner_indent(prefix: &str) -> String {
    let mut parts = prefix.split("[^");
    let mut indent = parts.next().unwrap_or_default().to_owned();
    for _ in parts {
        indent.push_str("    ");
    }
    indent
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
    let ending = line_ending(opener);
    let continuation = continuation_prefix(&owner_indent(prefix));
    let blank = quote_blank(&continuation);
    let separator = format!("{ending}{blank}{ending}");
    let mut rendered = String::new();
    for (index, part) in parts.iter().enumerate() {
        if index != 0 {
            rendered.push_str(&separator);
        }
        let first_prefix = if index == 0 { prefix } else { &continuation };
        append_survivor(&mut rendered, part, first_prefix, &continuation);
    }
    rendered
}

/// Blank lines need the enclosing quote markers but no trailing list padding.
fn quote_blank(continuation: &str) -> &str {
    continuation
        .rfind('>')
        .and_then(|end| continuation.get(..=end))
        .unwrap_or_default()
}

/// Attach the opener once, then use indentation for later paragraphs.
fn append_survivor(rendered: &mut String, part: &Survivor, opener: &str, continuation: &str) {
    for (index, line) in source_lines(&part.raw).enumerate() {
        if line.trim_matches(['\r', '\n']).is_empty() {
            rendered.push_str(quote_blank(continuation));
        } else {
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
    for line in source_lines(tail) {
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
fn line_ending(line: &str) -> &'static str {
    if line.ends_with("\r\n") {
        "\r\n"
    } else if line.ends_with('\r') {
        "\r"
    } else {
        "\n"
    }
}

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
