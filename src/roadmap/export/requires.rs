//! Dependency validation for export items using the rewriter's shared scanner.

use std::sync::Arc;

use markdown::mdast::{ListItem, Node};

use super::{schema::ExportExternalRequirement, text::render_text};
use crate::{
    error::{MapspliceError, Result, SourceLocation},
    roadmap::{
        model::{MarkdownNodes, SubTaskEntry, TaskChild, TaskEntry},
        ops::{CollectedToken, ExternalReference},
        source_location::source_location,
    },
};

/// Anchors and external references collected for one export item.
#[derive(Debug, Default, Eq, PartialEq)]
pub(super) struct ItemRequirements {
    /// Roadmap anchors, deduplicated in first-occurrence order.
    pub(super) requires: Vec<String>,
    /// External design-document requirements, merged by document.
    pub(super) design_document_requires: Vec<ExportExternalRequirement>,
}

pub(super) use super::requires_clause::paragraph_entry_or_clause;

/// Collect and validate requirements for phase or step content.
pub(super) fn from_markdown(
    title: &MarkdownNodes,
    content: &[&MarkdownNodes],
    known_anchors: &std::collections::HashSet<String>,
) -> Result<ItemRequirements> {
    let mut nodes = title.nodes().to_vec();
    for section in content {
        nodes.extend_from_slice(section.nodes());
    }
    let source = first_source(std::iter::once(title).chain(content.iter().copied()));
    requirements(&nodes, source.as_deref(), known_anchors, true)
}

/// Collect requirements owned by a task, excluding its nested checkbox items.
pub(super) fn from_task(
    task: &TaskEntry,
    known_anchors: &std::collections::HashSet<String>,
) -> Result<ItemRequirements> {
    let mut nodes = task.summary.nodes().to_vec();
    let mut bodies = Vec::new();
    for child in task.children() {
        if let TaskChild::Body(body) = child {
            nodes.extend_from_slice(body.nodes());
            bodies.push(body);
        }
    }
    let source = first_source(std::iter::once(&task.summary).chain(bodies));
    requirements(&nodes, source.as_deref(), known_anchors, true)
}

/// Collect requirements owned by a structural sub-task, excluding nested checkboxes.
pub(super) fn from_sub_task(
    sub_task: &SubTaskEntry,
    known_anchors: &std::collections::HashSet<String>,
) -> Result<ItemRequirements> {
    let mut nodes = sub_task.summary.nodes().to_vec();
    nodes.extend_from_slice(sub_task.body.nodes());
    let source = first_source([&sub_task.summary, &sub_task.body]);
    requirements(&nodes, source.as_deref(), known_anchors, true)
}

/// Collect requirements owned by an unnumbered checkbox item.
///
/// A bare list item carries no document handle of its own, so the caller
/// supplies the document the item was parsed from. Without it, a diagnostic on
/// a wrapped clause would report the normalized text position instead of the
/// token's source column.
pub(super) fn from_checkbox(
    item: &ListItem,
    source_text: Option<&str>,
    known_anchors: &std::collections::HashSet<String>,
) -> Result<ItemRequirements> {
    let nodes = item.children.clone();
    requirements(&nodes, source_text, known_anchors, true)
}

/// Return the first document text available among the given collections.
fn first_source<'a>(collections: impl IntoIterator<Item = &'a MarkdownNodes>) -> Option<Arc<str>> {
    collections.into_iter().find_map(MarkdownNodes::source)
}

/// Scan tokens in source order, rejecting malformed anchors, ranges, and
/// unresolved references while merging external requirements.
fn requirements(
    nodes: &[Node],
    source_text: Option<&str>,
    known_anchors: &std::collections::HashSet<String>,
    skip_checkbox_items: bool,
) -> Result<ItemRequirements> {
    if let FormattedRequires::Found(location) = formatted_requires(nodes)? {
        return Err(MapspliceError::InvalidRoadmap {
            message: "formatted `Requires` keyword cannot be scanned for dependencies".to_owned(),
            location,
        });
    }

    let tokens = super::super::ops::collect_clause_tokens(nodes, source_text, skip_checkbox_items);
    let mut collected = ItemRequirements::default();
    for token in tokens {
        match token {
            CollectedToken::Anchor { anchor, location } => {
                collect_anchor(&mut collected, anchor, location, known_anchors)?;
            }
            CollectedToken::External { external, .. } => {
                merge_external(&mut collected.design_document_requires, &external);
            }
            CollectedToken::UnsupportedRange { location } => {
                return Err(MapspliceError::InvalidRoadmap {
                    message: concat!(
                        "an internal reference range such as `H4-H5` is not supported; name ",
                        "each reference separately"
                    )
                    .to_owned(),
                    location,
                });
            }
        }
    }
    Ok(collected)
}

/// Validate one anchor token and record it in first-occurrence order.
fn collect_anchor(
    collected: &mut ItemRequirements,
    anchor: Option<crate::roadmap::RoadmapAnchor>,
    location: Option<SourceLocation>,
    known_anchors: &std::collections::HashSet<String>,
) -> Result<()> {
    let Some(parsed) = anchor else {
        return Err(MapspliceError::InvalidRoadmap {
            message: "invalid dependency anchor token".to_owned(),
            location,
        });
    };
    let number = parsed.to_string();
    if !known_anchors.contains(&number) {
        return Err(MapspliceError::DanglingDependency {
            anchor: parsed,
            location,
        });
    }
    if !collected.requires.contains(&number) {
        collected.requires.push(number);
    }
    Ok(())
}

/// Merge an external reference into the ordered, deduplicated requirement list.
///
/// A repeated document spelling (`RFC 0002` then `RFC-0002`) names one
/// document, so its references merge into the first entry. Reference order
/// follows first occurrence, matching anchor deduplication.
fn merge_external(requirements: &mut Vec<ExportExternalRequirement>, external: &ExternalReference) {
    // The approved coding plan keeps mentions with distinct reference lists
    // separate, deduplicating only identical `document` and `refs` pairs. Two
    // requirements such as `RFC-0002 G1` and `RFC-0002 G2` therefore remain two
    // entries, preserving their grouping, rather than merging into one entry
    // with both refs.
    let duplicate = requirements.iter().any(|requirement| {
        requirement.document == external.document && requirement.refs == external.refs
    });
    if !duplicate {
        requirements.push(ExportExternalRequirement {
            document: external.document.clone(),
            refs: external.refs.clone(),
        });
    }
}

/// Find a bold `Requires` token that the plain-text scanner cannot reach.
fn formatted_requires(nodes: &[Node]) -> Result<FormattedRequires> {
    for node in nodes {
        let found = formatted_requires_in_node(node)?;
        if matches!(found, FormattedRequires::Found(_)) {
            return Ok(found);
        }
    }
    Ok(FormattedRequires::NotFound)
}

/// Check one node, then its descendants, for a bold `Requires` token.
fn formatted_requires_in_node(node: &Node) -> Result<FormattedRequires> {
    if let Node::Strong(strong) = node
        && render_text(&strong.children)?.trim() == "Requires"
    {
        return Ok(FormattedRequires::Found(
            node.position().map(source_location),
        ));
    }
    node_children(node).map_or_else(|| Ok(FormattedRequires::NotFound), formatted_requires)
}

/// Distinguish no bold keyword from a keyword whose AST position is absent.
enum FormattedRequires {
    /// No unreachable formatted keyword appeared in the subtree.
    NotFound,
    /// A formatted `Requires` keyword was found, with its optional location.
    Found(Option<SourceLocation>),
}

/// Return Markdown children for recursive formatted-keyword inspection.
///
/// A footnote definition is deliberately a leaf here. Its text is citation
/// material, not roadmap content, so a bold `Requires` inside a citation must
/// not be mistaken for a dependency clause the exporter failed to scan.
pub(super) fn node_children(node: &Node) -> Option<&[Node]> {
    match node {
        Node::Root(value) => Some(&value.children),
        Node::Paragraph(value) => Some(&value.children),
        Node::Heading(value) => Some(&value.children),
        Node::Blockquote(value) => Some(&value.children),
        Node::List(value) => Some(&value.children),
        Node::ListItem(value) => Some(&value.children),
        Node::Emphasis(value) => Some(&value.children),
        Node::Strong(value) => Some(&value.children),
        Node::Delete(value) => Some(&value.children),
        Node::Link(value) => Some(&value.children),
        Node::LinkReference(value) => Some(&value.children),
        Node::Table(value) => Some(&value.children),
        Node::TableRow(value) => Some(&value.children),
        Node::TableCell(value) => Some(&value.children),
        Node::MdxJsxFlowElement(value) => Some(&value.children),
        Node::MdxJsxTextElement(value) => Some(&value.children),
        _ => None,
    }
}
