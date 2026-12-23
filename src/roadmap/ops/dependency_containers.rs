//! Markdown container descent rules for the shared dependency visitor.
//!
//! This module owns which Markdown containers the dependency visitor descends
//! into and which nodes are treated as leaves. Inline code, HTML, link
//! destinations, and footnote definitions are leaves and are never scanned.

use markdown::mdast::Node;

use super::{dependency_visitor::DependencyVisitMode, dependency_walker::visit_dependency_nodes};

/// Visit children of a Markdown container while respecting excluded leaves.
///
/// Inline code, HTML, and link destinations are leaves and are never visited. A
/// footnote definition is citation material, not roadmap content, so its text is
/// never scanned or rewritten as a dependency.
pub(super) fn visit_container_node(node: &mut Node, mode: &mut DependencyVisitMode<'_>) {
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
