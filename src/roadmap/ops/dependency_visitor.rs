//! Shared dependency traversal for rewrite and export collection.
//!
//! The traversal walks Markdown nodes and hands each run of adjacent text and
//! break nodes to [`visit_text_group`]. Rewriting resolves anchors through a
//! renumber plan; collection records every clause token, including external
//! design-document references, for the export adapter. Both share one scanner so
//! they cannot disagree about what a clause contains.

use markdown::mdast::Node;

use super::{
    super::{
        RoadmapAnchor,
        model::{RenumberPlan, SourceId},
    },
    dependency_external::ExternalReference,
    dependency_group::visit_text_group,
    dependency_text::is_clause_text,
};
use crate::roadmap::source_location::SourceLocation;

/// One clause token collected during an export traversal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CollectedToken {
    /// A roadmap anchor, valid or malformed.
    Anchor {
        /// Parsed anchor, or `None` for a malformed dependency token.
        anchor: Option<RoadmapAnchor>,
        /// Source location of the text node containing the token.
        location: Option<SourceLocation>,
    },
    /// An external design-document reference.
    External {
        /// Recognized document and internal references.
        external: ExternalReference,
        /// Source location of the reference start.
        location: Option<SourceLocation>,
    },
    /// An unsupported range of internal references such as `H4-H5`.
    UnsupportedRange {
        /// Source location of the range start.
        location: Option<SourceLocation>,
    },
}

/// Select whether the shared dependency visitor rewrites or only collects.
pub(crate) enum DependencyVisitMode<'a> {
    /// Resolve and replace candidates using an existing renumber plan.
    Rewrite {
        /// Source document used for plan resolution.
        source: SourceId,
        /// Document the nodes were parsed from, used to locate diagnostics.
        source_text: Option<&'a str>,
        /// Completed anchor remapping plan.
        plan: &'a RenumberPlan,
        /// Number of changed references accumulated by the traversal.
        rewrite_count: &'a mut u64,
        /// Unresolved anchors accumulated by the traversal.
        unresolved: &'a mut Vec<RoadmapAnchor>,
        /// Location of the first unresolved reference.
        unresolved_location: &'a mut Option<SourceLocation>,
        /// Location of the first unsupported internal-reference range.
        unsupported_range_location: &'a mut Option<SourceLocation>,
    },
    /// Collect tokens and text-node source positions without mutation.
    Collect {
        /// Destination for tokens found during the traversal.
        references: &'a mut Vec<CollectedToken>,
        /// Document the nodes were parsed from, used to locate diagnostics.
        source_text: Option<&'a str>,
        /// Whether nested checkbox items belong to another export item.
        skip_checkbox_items: bool,
    },
}

/// Collect dependency tokens from Markdown nodes without changing them.
///
/// `source_text` is the document the nodes were parsed from. Supplying it keeps
/// a diagnostic on its token when the clause wraps across lines; omitting it
/// falls back to the text node's start.
pub(crate) fn collect_clause_tokens(
    nodes: &[Node],
    source_text: Option<&str>,
    skip_checkbox_items: bool,
) -> Vec<CollectedToken> {
    let mut cloned_nodes = nodes.to_vec();
    let mut references = Vec::new();
    visit_dependency_nodes(
        &mut cloned_nodes,
        &mut DependencyVisitMode::Collect {
            references: &mut references,
            source_text,
            skip_checkbox_items,
        },
    );
    references
}

/// Return the document text a visit mode can use to locate diagnostics.
pub(super) const fn mode_source_text<'a>(mode: &DependencyVisitMode<'a>) -> Option<&'a str> {
    match mode {
        DependencyVisitMode::Rewrite { source_text, .. }
        | DependencyVisitMode::Collect { source_text, .. } => *source_text,
    }
}

/// Visit each Markdown node in order and rewrite eligible text descendants.
///
/// A footnote reference joins the surrounding text run, so `Requires
/// 1.1.1[^note], 1.1.2.` keeps the anchor after the citation. Errors report
/// unresolved dependency anchors from the traversal.
pub(crate) fn visit_dependency_nodes(nodes: &mut [Node], mode: &mut DependencyVisitMode<'_>) {
    let mut index = 0;
    while index < nodes.len() {
        if should_skip_checkbox(nodes.get(index), mode) {
            index += 1;
            continue;
        }
        if is_clause_text(nodes.get(index)) {
            let start = index;
            while index < nodes.len() && is_clause_text(nodes.get(index)) {
                index += 1;
            }
            if let Some(group) = nodes.get_mut(start..index) {
                visit_text_group(group, mode);
            }
        } else if let Some(node) = nodes.get_mut(index) {
            visit_container_node(node, mode);
            index += 1;
        }
    }
}

/// Skip checked list items when collecting content for their parent item.
const fn should_skip_checkbox(node: Option<&Node>, mode: &DependencyVisitMode<'_>) -> bool {
    matches!(
        (node, mode),
        (
            Some(Node::ListItem(item)),
            DependencyVisitMode::Collect {
                skip_checkbox_items: true,
                ..
            }
        ) if item.checked.is_some()
    )
}
/// Visit children of a Markdown container while respecting excluded leaves.
///
/// Inline code, HTML, and link destinations are leaves and are never visited. A
/// footnote definition is citation material, not roadmap content, so its text is
/// never scanned or rewritten as a dependency.
fn visit_container_node(node: &mut Node, mode: &mut DependencyVisitMode<'_>) {
    match node {
        Node::Root(root) => visit_dependency_nodes(&mut root.children, mode),
        Node::Paragraph(paragraph) => visit_dependency_nodes(&mut paragraph.children, mode),
        Node::Heading(heading) => visit_dependency_nodes(&mut heading.children, mode),
        Node::Blockquote(blockquote) => visit_dependency_nodes(&mut blockquote.children, mode),
        Node::List(list) => visit_dependency_nodes(&mut list.children, mode),
        Node::ListItem(item) => visit_dependency_nodes(&mut item.children, mode),
        Node::Table(table) => visit_dependency_nodes(&mut table.children, mode),
        Node::TableRow(row) => visit_dependency_nodes(&mut row.children, mode),
        Node::TableCell(cell) => visit_dependency_nodes(&mut cell.children, mode),
        Node::FootnoteDefinition(_) | Node::Break(_) | Node::Text(_) => {}
        _ => visit_inline_container_node(node, mode),
    }
}

/// Visit children of an inline Markdown container.
///
/// Link children are visible text; destinations remain excluded.
fn visit_inline_container_node(node: &mut Node, mode: &mut DependencyVisitMode<'_>) {
    match node {
        Node::Emphasis(emphasis) => visit_dependency_nodes(&mut emphasis.children, mode),
        Node::Strong(strong) => visit_dependency_nodes(&mut strong.children, mode),
        Node::Delete(delete) => visit_dependency_nodes(&mut delete.children, mode),
        Node::Link(link) => visit_dependency_nodes(&mut link.children, mode),
        Node::LinkReference(link) => visit_dependency_nodes(&mut link.children, mode),
        _ => visit_mdx_container_node(node, mode),
    }
}

/// Visit children of an MDX container, leaving leaf nodes unchanged.
///
/// The visitor never inspects JSX attributes or HTML source.
fn visit_mdx_container_node(node: &mut Node, mode: &mut DependencyVisitMode<'_>) {
    match node {
        Node::MdxJsxFlowElement(element) => visit_dependency_nodes(&mut element.children, mode),
        Node::MdxJsxTextElement(element) => visit_dependency_nodes(&mut element.children, mode),
        _ => {}
    }
}
