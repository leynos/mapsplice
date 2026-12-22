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
    zero_heading_error,
};
use crate::roadmap::{
    RoadmapFragment,
    error::{RoadmapError, RoadmapResult},
    model::{SourceId, StepSection, SubTaskEntry, TaskEntry},
};

/// Behaviour required to validate sibling fragment items sharing one parent.
trait SiblingFragmentItem {
    /// Return whether `self` and `other` share the same parent item.
    fn has_same_parent(&self, other: &Self) -> bool;

    /// Diagnostic reported when siblings disagree on their parent.
    fn sibling_mismatch_message() -> &'static str;
}

impl SiblingFragmentItem for StepSection {
    fn has_same_parent(&self, other: &Self) -> bool { self.number.phase() == other.number.phase() }

    fn sibling_mismatch_message() -> &'static str {
        "step fragments must contain steps from one phase"
    }
}

impl SiblingFragmentItem for TaskEntry {
    fn has_same_parent(&self, other: &Self) -> bool {
        self.number.step_number() == other.number.step_number()
    }

    fn sibling_mismatch_message() -> &'static str {
        "task fragments must contain tasks from one step"
    }
}

impl SiblingFragmentItem for SubTaskEntry {
    fn has_same_parent(&self, other: &Self) -> bool {
        self.number.task_number() == other.number.task_number()
    }

    fn sibling_mismatch_message() -> &'static str {
        "sub-task fragments must contain sub-tasks from one task"
    }
}

/// Ensure sibling fragment items all descend from one parent.
fn validate_siblings<T: SiblingFragmentItem>(items: &[T]) -> RoadmapResult<()> {
    let Some(first) = items.first() else {
        return Ok(());
    };
    if items.iter().all(|item| first.has_same_parent(item)) {
        return Ok(());
    }
    Err(RoadmapError::InvalidRoadmap {
        message: T::sibling_mismatch_message().to_owned(),
        location: None,
    })
}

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

    reject_zero_heading(first, markdown)?;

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
            RootListClass::Task => validate_fragment(parse_list_fragment_root(
                root,
                &source_text,
                ListFragmentKind::Task,
            )),
            RootListClass::SubTask => validate_fragment(parse_list_fragment_root(
                root,
                &source_text,
                ListFragmentKind::SubTask,
            )),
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

/// Reject a fragment whose first node names a zero step component.
fn reject_zero_heading(node: &Node, source_text: &str) -> RoadmapResult<()> {
    if let Node::Heading(heading) = node
        && let Some(error) = zero_heading_error(heading, source_text)
    {
        return Err(error);
    }
    Ok(())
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
            Node::Heading(heading) => {
                if let Some(error) = zero_heading_error(&heading, source_text) {
                    return Err(error);
                }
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
    validate_siblings(&steps)?;

    Ok(RoadmapFragment::Step(steps))
}

/// Kind of single-list fragment being parsed.
#[derive(Clone, Copy)]
enum ListFragmentKind {
    /// A checklist of tasks belonging to one step.
    Task,
    /// A checklist of addendum sub-tasks belonging to one task.
    SubTask,
}

/// Parse a single top-level checklist as the requested fragment kind.
fn parse_list_fragment_root(
    root: Root,
    source_text: &SourceText,
    kind: ListFragmentKind,
) -> RoadmapResult<RoadmapFragment> {
    match kind {
        ListFragmentKind::Task => parse_single_list_fragment(
            root,
            source_text,
            SingleListFragmentParser {
                messages: SingleListFragmentMessages {
                    single_list: "task fragments must contain only a single task list",
                    empty_list: "task fragment list is empty",
                },
                parse_list: parse_task_fragment_list,
                validate: validate_siblings::<TaskEntry>,
                wrap: RoadmapFragment::Task,
            },
        ),
        ListFragmentKind::SubTask => parse_single_list_fragment(
            root,
            source_text,
            SingleListFragmentParser {
                messages: SingleListFragmentMessages {
                    single_list: "sub-task fragments must contain only a single sub-task list",
                    empty_list: "sub-task fragment list is empty",
                },
                parse_list: parse_sub_task_fragment_list,
                validate: validate_siblings::<SubTaskEntry>,
                wrap: RoadmapFragment::SubTask,
            },
        ),
    }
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
