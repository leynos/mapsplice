//! Node-order dependency traversal and adjacent text-run grouping.

use markdown::mdast::Node;

use super::{
    dependency_containers::visit_container_node,
    dependency_group::visit_text_group,
    dependency_text::is_clause_text,
    dependency_visitor::{DependencyVisitMode, should_skip_checkbox},
};

/// Visit each Markdown node and rewrite eligible dependency text descendants.
///
/// A footnote reference joins the surrounding text run, so `Requires
/// 1.1.1[^note], 1.1.2.` keeps the anchor after the citation. Errors report
/// unresolved dependency anchors from the traversal.
pub(crate) fn visit_dependency_nodes(nodes: &mut [Node], mode: &mut DependencyVisitMode<'_>) {
    let mut index = 0;
    while index < nodes.len() {
        index = visit_next_node(nodes, index, mode);
    }
}

/// Visit the node or clause run at `index`, returning the next node index.
fn visit_next_node(nodes: &mut [Node], index: usize, mode: &mut DependencyVisitMode<'_>) -> usize {
    if should_skip_checkbox(nodes.get(index), mode) {
        return index + 1;
    }
    if is_clause_text(nodes.get(index)) {
        return visit_clause_run(nodes, index, mode);
    }
    if let Some(node) = nodes.get_mut(index) {
        visit_container_node(node, mode);
    }
    index + 1
}

/// Visit one adjacent run of clause text nodes, returning the next index.
fn visit_clause_run(nodes: &mut [Node], start: usize, mode: &mut DependencyVisitMode<'_>) -> usize {
    let mut end = start;
    while end < nodes.len() && is_clause_text(nodes.get(end)) {
        end += 1;
    }
    if let Some(group) = nodes.get_mut(start..end) {
        visit_text_group(group, mode);
    }
    end
}
