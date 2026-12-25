//! Generated invariants for footnote-definition movement, pruning, and rescue.
//!
//! GFM resolves a citation to the first definition carrying its label, so
//! moving, pruning, or rescuing a definition must never drop or duplicate one
//! or change the relative order of definitions sharing a destination. These
//! properties construct nested definition trees with random labels and sibling
//! orders, give every definition a unique text id, and compare the resulting
//! order with the expected source order.

mod definition_move;
mod prune;
mod rescue;

use std::collections::BTreeSet;

use markdown::mdast::{FootnoteDefinition, Node, Paragraph, Text};
use proptest::prelude::*;

use crate::roadmap::{
    PhaseNumber,
    RoadmapAnchor,
    RoadmapDocument,
    RoadmapFragment,
    StepNumber,
    model::{ItemIdentity, MarkdownNodes, PhaseSection, SourceId, StepSection, TaskEntry},
    parse_fragment,
};

/// Labels drawn for generated definitions and task bodies.
const LABELS: [&str; 4] = ["alpha", "beta", "gamma", "delta"];

/// Maximum nesting depth used for generated definition trees.
const MAX_DEPTH: u32 = 2;

/// One generated definition with its nested child definitions in sibling order.
#[derive(Clone, Debug)]
struct DefinitionSpec {
    /// Label shared with any duplicate definitions.
    label: String,
    /// Child definitions nested inside this definition.
    children: Vec<Self>,
}

/// One generated step with definitions in its body and trailing blocks.
#[derive(Clone, Debug)]
struct StepSpec {
    /// Definitions in the step body.
    body: Vec<DefinitionSpec>,
    /// Definitions in the step trailing blocks.
    trailing: Vec<DefinitionSpec>,
}

/// One generated phase with definitions in its body, steps, and trailing blocks.
#[derive(Clone, Debug)]
struct PhaseSpec {
    /// Definitions in the phase body.
    body: Vec<DefinitionSpec>,
    /// Steps in the phase.
    steps: Vec<StepSpec>,
    /// Definitions in the phase trailing blocks.
    trailing: Vec<DefinitionSpec>,
}

/// One definition's label and unique text id in document order.
#[derive(Clone, Debug, Eq, PartialEq)]
struct DefinitionRecord {
    /// Normalized GFM definition label.
    label: String,
    /// Unique text id carried by the definition's own paragraph.
    id: Option<String>,
}

/// Convert any displayable failure into a proptest failure.
fn test_error(error: impl std::fmt::Display) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

/// Generate a label from the chosen label set.
fn label_strategy() -> impl Strategy<Value = String> {
    prop::sample::select(LABELS.to_vec()).prop_map(ToOwned::to_owned)
}

/// Generate one nested definition tree of bounded depth.
fn definition_strategy(depth: u32) -> BoxedStrategy<DefinitionSpec> {
    let children = if depth == 0 {
        Just(Vec::new()).boxed()
    } else {
        prop::collection::vec(definition_strategy(depth.saturating_sub(1)), 0..=2).boxed()
    };
    (label_strategy(), children)
        .prop_map(|(label, child_specs)| DefinitionSpec {
            label,
            children: child_specs,
        })
        .boxed()
}

/// Generate a short list of definitions for a block container.
fn definition_list_strategy() -> impl Strategy<Value = Vec<DefinitionSpec>> {
    prop::collection::vec(definition_strategy(MAX_DEPTH), 0..=2)
}

/// Convert generated body/trailing definition pairs into step specs.
fn step_specs(pairs: Vec<(Vec<DefinitionSpec>, Vec<DefinitionSpec>)>) -> Vec<StepSpec> {
    pairs
        .into_iter()
        .map(|(body, trailing)| StepSpec { body, trailing })
        .collect()
}

/// Generate one phase specification with nested definitions.
fn phase_strategy() -> impl Strategy<Value = PhaseSpec> {
    (
        definition_list_strategy(),
        prop::collection::vec(
            (definition_list_strategy(), definition_list_strategy()),
            0..=2,
        ),
        definition_list_strategy(),
    )
        .prop_map(|(body, steps, trailing)| PhaseSpec {
            body,
            steps: step_specs(steps),
            trailing,
        })
}

/// Pick a valid removal index for a non-empty list of generated phases.
fn removal_index(len: usize, selector: usize) -> usize { selector.checked_rem(len).unwrap_or(0) }

/// Generate a non-empty document phase list and a removable phase index.
fn phase_document_strategy() -> impl Strategy<Value = (Vec<PhaseSpec>, usize)> {
    (
        prop::collection::vec(phase_strategy(), 1..=3),
        any::<usize>(),
    )
        .prop_map(|(phases, selector)| {
            let removed_index = removal_index(phases.len(), selector);
            (phases, removed_index)
        })
}

/// Generate a phase with at least one step and a removable step index.
fn phase_with_removed_step_strategy() -> impl Strategy<Value = (PhaseSpec, usize)> {
    (
        definition_list_strategy(),
        prop::collection::vec(
            (definition_list_strategy(), definition_list_strategy()),
            1..=3,
        ),
        definition_list_strategy(),
        any::<usize>(),
    )
        .prop_map(|(body, steps, trailing, selector)| {
            let removed_index = removal_index(steps.len(), selector);
            (
                PhaseSpec {
                    body,
                    steps: step_specs(steps),
                    trailing,
                },
                removed_index,
            )
        })
}

/// Return the selected labels for a list of generated label indices.
fn selected_labels(indices: &[usize]) -> BTreeSet<String> {
    indices
        .iter()
        .filter_map(|index| LABELS.get(*index).map(|label| (*label).to_owned()))
        .collect()
}

/// Build a valid task fragment whose task bodies define `labels`.
fn task_fragment(labels: &[String]) -> String {
    let mut source = String::from("- [ ] 1.1.1. Task one.\n");
    for label in labels {
        source.push_str("\n  [^");
        source.push_str(label);
        source.push_str("]: Task definition for ");
        source.push_str(label);
        source.push_str(".\n");
    }
    source
}

/// Parse generated task source into task entries.
fn task_entries(source: &str) -> Result<Vec<TaskEntry>, TestCaseError> {
    match parse_fragment(source).map_err(test_error)? {
        RoadmapFragment::Task(tasks) => Ok(tasks),
        _ => Err(TestCaseError::fail("task fragment must parse as tasks")),
    }
}

/// Convert one generated definition into an mdast node with a unique text id.
fn definition_node(spec: &DefinitionSpec, next_id: &mut usize) -> Node {
    let id = *next_id;
    *next_id += 1;
    let mut children = vec![Node::Paragraph(Paragraph {
        children: vec![Node::Text(Text {
            value: format!("id-{id}"),
            position: None,
        })],
        position: None,
    })];
    children.extend(
        spec.children
            .iter()
            .map(|child| definition_node(child, next_id)),
    );
    Node::FootnoteDefinition(FootnoteDefinition {
        children,
        identifier: spec.label.clone(),
        label: Some(spec.label.clone()),
        position: None,
    })
}

/// Return the unique text id stored in a definition's own paragraph.
fn definition_id(definition: &FootnoteDefinition) -> Option<String> {
    let Node::Paragraph(paragraph) = definition.children.first()? else {
        return None;
    };
    let Node::Text(text) = paragraph.children.first()? else {
        return None;
    };
    Some(text.value.clone())
}

/// Collect every definition beneath `nodes` in pre-order.
fn collect_records(nodes: &[Node], records: &mut Vec<DefinitionRecord>) {
    for node in nodes {
        if let Node::FootnoteDefinition(definition) = node {
            records.push(DefinitionRecord {
                label: definition.identifier.clone(),
                id: definition_id(definition),
            });
        }
        if let Some(children) = node.children() {
            collect_records(children, records);
        }
    }
}

/// Collect every definition beneath `nodes` in pre-order as a new vector.
fn nodes_records(nodes: &[Node]) -> Vec<DefinitionRecord> {
    let mut records = Vec::new();
    collect_records(nodes, &mut records);
    records
}

/// Collect every definition in placed node pairs in pre-order.
fn placed_records(items: &[(Node, Option<String>)]) -> Vec<DefinitionRecord> {
    let mut records = Vec::new();
    for (node, _) in items {
        collect_records(std::slice::from_ref(node), &mut records);
    }
    records
}

/// Return the records whose label is not in `excluded`.
fn records_without_labels(
    records: &[DefinitionRecord],
    excluded: &BTreeSet<String>,
) -> Vec<DefinitionRecord> {
    records
        .iter()
        .filter(|record| !excluded.contains(&record.label))
        .cloned()
        .collect()
}

/// Return the records whose label is in `included`.
fn records_with_labels(
    records: &[DefinitionRecord],
    included: &BTreeSet<String>,
) -> Vec<DefinitionRecord> {
    records
        .iter()
        .filter(|record| included.contains(&record.label))
        .cloned()
        .collect()
}

/// Build Markdown nodes from generated definitions with unique ids.
fn markdown_nodes(specs: &[DefinitionSpec], next_id: &mut usize) -> MarkdownNodes {
    let mut nodes = MarkdownNodes::new();
    for spec in specs {
        nodes.push_node_with_source(definition_node(spec, next_id), None);
    }
    nodes
}

/// Build one step section from a generated spec.
fn step_section(
    spec: &StepSpec,
    number: StepNumber,
    tasks: Vec<crate::roadmap::model::TaskEntry>,
    next_id: &mut usize,
) -> StepSection {
    StepSection {
        identity: ItemIdentity {
            source: SourceId::Target,
            anchor: RoadmapAnchor::Step(number),
        },
        number,
        title: MarkdownNodes::new(),
        body: markdown_nodes(&spec.body, next_id),
        tasks,
        task_list_source: None,
        trailing: markdown_nodes(&spec.trailing, next_id),
    }
}

/// Build one phase section from a generated spec.
fn phase_section(
    spec: &PhaseSpec,
    number: PhaseNumber,
    next_id: &mut usize,
) -> Result<PhaseSection, TestCaseError> {
    let mut steps = Vec::with_capacity(spec.steps.len());
    for (index, step_spec) in spec.steps.iter().enumerate() {
        let ordinal = u32::try_from(index + 1).map_err(test_error)?;
        let step_number = StepNumber::new(number, ordinal).map_err(test_error)?;
        steps.push(step_section(step_spec, step_number, Vec::new(), next_id));
    }
    Ok(PhaseSection {
        identity: ItemIdentity {
            source: SourceId::Target,
            anchor: RoadmapAnchor::Phase(number),
        },
        number,
        title: MarkdownNodes::new(),
        body: markdown_nodes(&spec.body, next_id),
        steps,
        trailing: markdown_nodes(&spec.trailing, next_id),
    })
}

/// Build a roadmap document from generated phase specs.
fn roadmap_from(specs: &[PhaseSpec]) -> Result<RoadmapDocument, TestCaseError> {
    let mut document = RoadmapDocument::new();
    let mut next_id = 0;
    for (index, spec) in specs.iter().enumerate() {
        let ordinal = u32::try_from(index + 1).map_err(test_error)?;
        let number = PhaseNumber::new(ordinal).map_err(test_error)?;
        document
            .phases
            .push(phase_section(spec, number, &mut next_id)?);
    }
    Ok(document)
}

/// Collect a phase's definitions in render order.
fn phase_records(phase: &PhaseSection) -> Vec<DefinitionRecord> {
    let mut records = Vec::new();
    collect_records(phase.body.nodes(), &mut records);
    for step in &phase.steps {
        collect_records(step.body.nodes(), &mut records);
        collect_records(step.trailing.nodes(), &mut records);
    }
    collect_records(phase.trailing.nodes(), &mut records);
    records
}

/// Collect a document's definitions in render order.
fn document_records(document: &RoadmapDocument) -> Vec<DefinitionRecord> {
    let mut records = Vec::new();
    collect_records(document.preamble.nodes(), &mut records);
    for phase in &document.phases {
        records.extend(phase_records(phase));
    }
    records
}
