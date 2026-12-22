//! Fragment-level roadmap parsing.

use markdown::mdast::{List, Node, Root};

use super::{
    SourceText,
    classification::{ListClass, RootListClass, classify_root_list, classify_step_list},
    document::parse_document_root,
    is_phase_heading,
    is_step_heading,
    locate,
    parse_root,
    parse_step_heading,
    parse_sub_task_fragment_list,
    parse_task_list,
    step_accumulator::StepAccumulator,
};
use crate::roadmap::{
    RoadmapFragment,
    error::{RoadmapError, RoadmapResult},
    model::{SourceId, StepSection, SubTaskEntry, TaskEntry},
};

/// Parse a fragment file.
///
/// # Examples
///
/// ```rust
/// use mapsplice::{RoadmapFragment, parse_fragment};
///
/// # fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
/// let fragment = parse_fragment(
///     "## 1. Added phase\n\n### 1.1. Added step\n\n- [ ] 1.1.1. Add the first task\n",
/// )?;
///
/// let RoadmapFragment::Phase(phases) = fragment else {
///     return Err("expected a phase fragment".into());
/// };
/// let task = &phases[0].steps[0].tasks()[0];
///
/// assert_eq!(phases[0].number.get(), 1);
/// assert_eq!(task.number().to_string(), "1.1.1");
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns an error when the Markdown cannot be parsed or when the fragment
/// does not cleanly represent one or more sibling phases, steps, or tasks.
#[tracing::instrument(skip_all, fields(bytes = markdown.len()))]
pub fn parse_fragment(markdown: &str) -> RoadmapResult<RoadmapFragment> {
    let root = parse_root(markdown)?;
    let source_text: SourceText = std::sync::Arc::from(markdown);
    let first = root
        .children
        .first()
        .ok_or_else(|| RoadmapError::InvalidRoadmap {
            message: "fragment file is empty".to_owned(),
            location: None,
        })?;

    if is_phase_fragment_start(first, markdown) {
        return validate_fragment(parse_phase_fragment(root, &source_text));
    }

    if is_step_fragment_start(first, markdown) {
        return validate_fragment(parse_step_fragment_root(root, &source_text));
    }

    if let Node::List(list) = first {
        let class = classify_root_list(list, &source_text)
            .map_err(|error| locate(error, list.position.as_ref()))?;
        return match class {
            RootListClass::Task => validate_fragment(parse_task_fragment_root(root, &source_text)),
            RootListClass::SubTask => {
                validate_fragment(parse_sub_task_fragment_root(root, &source_text))
            }
            RootListClass::Body => Err(fragment_start_error()),
        };
    }

    Err(fragment_start_error())
}

/// Validate a parsed fragment before returning it to the caller.
fn validate_fragment(fragment: RoadmapResult<RoadmapFragment>) -> RoadmapResult<RoadmapFragment> {
    let validated = fragment?;
    validated.validate_well_formed()?;
    Ok(validated)
}

/// Construct the diagnostic for a node that cannot start a fragment.
fn fragment_start_error() -> RoadmapError {
    RoadmapError::InvalidRoadmap {
        message: concat!(
            "fragment must start with a phase heading, step heading, numbered ",
            "task list, or numbered sub-task list"
        )
        .to_owned(),
        location: None,
    }
}

/// Return whether the first fragment node starts a phase fragment.
fn is_phase_fragment_start(node: &Node, source_text: &str) -> bool {
    matches!(node, Node::Heading(heading) if is_phase_heading(heading, source_text))
}

/// Return whether the first fragment node starts a step fragment.
fn is_step_fragment_start(node: &Node, source_text: &str) -> bool {
    matches!(
        node,
        Node::Heading(heading)
            if heading.depth == 3 && parse_step_heading(heading, source_text).is_ok()
    )
}

/// Parse one or more sibling phases from a fragment root.
fn parse_phase_fragment(root: Root, source_text: &SourceText) -> RoadmapResult<RoadmapFragment> {
    let document = parse_document_root(root, SourceId::Fragment, source_text)?;
    if !document.preamble.is_empty() {
        return Err(RoadmapError::InvalidRoadmap {
            message: "phase fragments must not contain a preamble".to_owned(),
            location: None,
        });
    }
    Ok(RoadmapFragment::Phase(document.phases))
}

/// Parse one or more sibling steps directly from a fragment root.
fn parse_step_fragment_root(
    root: Root,
    source_text: &SourceText,
) -> RoadmapResult<RoadmapFragment> {
    let mut steps = Vec::new();
    let mut accumulator = StepAccumulator::new(SourceId::Fragment, source_text);

    for node in root.children {
        match node {
            Node::Heading(heading) if is_step_heading(&heading, source_text) => {
                let (number, title) = parse_step_heading(&heading, source_text)?;
                accumulator.begin_step(number, title, &mut steps);
            }
            Node::Heading(_) => {
                return Err(RoadmapError::InvalidRoadmap {
                    message: "step fragments must contain only step sections".to_owned(),
                    location: None,
                });
            }
            Node::List(list) => {
                let class = classify_step_list(&list, source_text)
                    .map_err(|error| locate(error, list.position.as_ref()))?;
                match class {
                    ListClass::Structural => accumulator.append_task_list(&list)?,
                    ListClass::Body => accumulator.push_non_structural_node(Node::List(list))?,
                }
            }
            other => accumulator.push_non_structural_node(other)?,
        }
    }

    accumulator.flush_into(&mut steps);

    if steps.is_empty() {
        return Err(RoadmapError::InvalidRoadmap {
            message: "step fragments must contain only step sections".to_owned(),
            location: None,
        });
    }
    validate_step_siblings(&steps)?;

    Ok(RoadmapFragment::Step(steps))
}

/// Parse a single top-level checklist as a task fragment.
fn parse_task_fragment_root(
    root: Root,
    source_text: &SourceText,
) -> RoadmapResult<RoadmapFragment> {
    parse_single_list_fragment(
        root,
        source_text,
        SingleListFragmentParser {
            messages: SingleListFragmentMessages {
                single_list: "task fragments must contain only a single task list",
                empty_list: "task fragment list is empty",
            },
            parse_list: parse_task_fragment_list,
            validate: validate_task_siblings,
            wrap: RoadmapFragment::Task,
        },
    )
}

/// Parse a single top-level checklist as an addendum sub-task fragment.
fn parse_sub_task_fragment_root(
    root: Root,
    source_text: &SourceText,
) -> RoadmapResult<RoadmapFragment> {
    parse_single_list_fragment(
        root,
        source_text,
        SingleListFragmentParser {
            messages: SingleListFragmentMessages {
                single_list: "sub-task fragments must contain only a single sub-task list",
                empty_list: "sub-task fragment list is empty",
            },
            parse_list: parse_sub_task_fragment_list,
            validate: validate_sub_task_siblings,
            wrap: RoadmapFragment::SubTask,
        },
    )
}

/// Parse task items as fragment content without target source preservation.
fn parse_task_fragment_list(
    list: &List,
    source_text: &SourceText,
) -> RoadmapResult<Vec<TaskEntry>> {
    parse_task_list(list, SourceId::Fragment, source_text)
}

/// Operations and messages for parsing one kind of list fragment.
struct SingleListFragmentParser<T> {
    /// Errors for invalid list count or empty contents.
    messages: SingleListFragmentMessages,
    /// Convert the Markdown list into typed roadmap items.
    parse_list: fn(&List, &SourceText) -> RoadmapResult<Vec<T>>,
    /// Check that parsed items are valid siblings.
    validate: fn(&[T]) -> RoadmapResult<()>,
    /// Wrap validated items in their fragment variant.
    wrap: fn(Vec<T>) -> RoadmapFragment,
}

/// Error messages specific to a list-fragment kind.
struct SingleListFragmentMessages {
    /// Explain that the fragment must contain exactly one list.
    single_list: &'static str,
    /// Explain that the sole list must contain at least one item.
    empty_list: &'static str,
}

/// Parse one top-level list with fragment-level validation and wrapping.
fn parse_single_list_fragment<T>(
    root: Root,
    source_text: &SourceText,
    parser: SingleListFragmentParser<T>,
) -> RoadmapResult<RoadmapFragment> {
    let SingleListFragmentParser {
        messages,
        parse_list,
        validate,
        wrap,
    } = parser;

    if root.children.len() != 1 {
        return Err(RoadmapError::InvalidRoadmap {
            message: messages.single_list.to_owned(),
            location: None,
        });
    }

    let Some(Node::List(list)) = root.children.into_iter().next() else {
        return Err(RoadmapError::InvalidRoadmap {
            message: messages.single_list.to_owned(),
            location: None,
        });
    };
    let items = parse_list(&list, source_text)?;
    if items.is_empty() {
        return Err(RoadmapError::InvalidRoadmap {
            message: messages.empty_list.to_owned(),
            location: None,
        });
    }
    validate(&items)?;
    Ok(wrap(items))
}

/// Ensure step fragments contain siblings from the same phase.
fn validate_step_siblings(steps: &[StepSection]) -> RoadmapResult<()> {
    let Some(first) = steps.first() else {
        return Ok(());
    };
    let phase = first.number.phase();
    for step in steps {
        if step.number.phase() != phase {
            return Err(RoadmapError::InvalidRoadmap {
                message: "step fragments must contain steps from one phase".to_owned(),
                location: None,
            });
        }
    }
    Ok(())
}

/// Ensure task fragments contain siblings from the same step.
fn validate_task_siblings(tasks: &[TaskEntry]) -> RoadmapResult<()> {
    let Some(first) = tasks.first() else {
        return Ok(());
    };
    let step_number = first.number().step_number();
    for task in tasks {
        if task.number().step_number() != step_number {
            return Err(RoadmapError::InvalidRoadmap {
                message: "task fragments must contain tasks from one step".to_owned(),
                location: None,
            });
        }
    }
    Ok(())
}

/// Ensure sub-task fragments contain siblings from the same parent task.
fn validate_sub_task_siblings(sub_tasks: &[SubTaskEntry]) -> RoadmapResult<()> {
    let Some(first) = sub_tasks.first() else {
        return Ok(());
    };
    let parent = first.number.task_number();
    for sub_task in sub_tasks {
        if sub_task.number.task_number() != parent {
            return Err(RoadmapError::InvalidRoadmap {
                message: "sub-task fragments must contain sub-tasks from one task".to_owned(),
                location: None,
            });
        }
    }
    Ok(())
}
