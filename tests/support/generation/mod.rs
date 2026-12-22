//! Render generated roadmaps and fragments whose dependencies are modelled.
//!
//! Rendering takes the [`Model`] alongside the generation parameters, so the
//! text and the expected dependency graph are produced from the same selectors
//! but through different code paths: the graph in [`super::oracle`], the bytes
//! here. That separation is what makes the oracle an independent check rather
//! than a restatement of the generator.

use std::fmt::{self, Write as _};

use self::{
    anchorless::render_anchorless,
    clauses::{ClauseContext, render_clauses},
    fragments::render_fragment,
};
use super::oracle::{
    Edit,
    ItemId,
    Level,
    Model,
    PHASE_COUNT,
    STEPS_PER_PHASE,
    SUB_TASKS_PER_TAIL,
    TASKS_PER_STEP,
    old_anchor,
};

mod anchorless;
mod clauses;
mod fragments;

/// Byte-level shape of the generated Markdown.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Bit field selecting optional valid document features.
    pub options: u8,
}

impl Shape {
    /// Begin the document with a preamble before the first phase.
    pub const PREAMBLE: u8 = 1;
    /// Add a thematic break and trailing prose after the last phase.
    ///
    /// The trailing block uses a thematic break rather than a heading: a
    /// non-roadmap heading *inside* the roadmap body is rejected, so a `##`
    /// section here would make the generated document invalid rather than
    /// merely decorated.
    pub const TRAILING_SECTION: u8 = 2;
    /// Wrap one task's unrelated prose across a hard line break.
    pub const WRAPPED_PROSE: u8 = 4;
    /// Give every task a distinct checkbox state, including unchecked.
    pub const CHECKBOX_STATES: u8 = 8;
    /// Indent sub-tasks by four spaces rather than two.
    pub const DEEP_SUB_TASK_INDENT: u8 = 16;
    /// Terminate every generated line with CRLF rather than LF.
    ///
    /// Both endings are supported on input, and the splice treats them
    /// differently: an item the edit leaves alone keeps its source's
    /// terminators, while a canonically rendered one uses LF, so one rendered
    /// document can hold both. Generating the variant is what lets the property
    /// suite assert that mixed result rather than assume it away.
    pub const CRLF: u8 = 32;
    /// Number the first generated phase zero instead of one.
    pub const ZERO_PHASE_ORIGIN: u8 = 64;

    /// Return whether one shape option is selected.
    #[must_use]
    pub const fn has(self, option: u8) -> bool { self.options & option != 0 }

    /// Return the number given to the first generated phase.
    #[must_use]
    pub const fn phase_origin(self) -> usize {
        if self.has(Self::ZERO_PHASE_ORIGIN) {
            0
        } else {
            1
        }
    }

    /// Return the terminator the generated target uses between lines.
    #[must_use]
    pub const fn line_ending(self) -> &'static str {
        if self.has(Self::CRLF) { "\r\n" } else { "\n" }
    }
}

/// Clause indentation inside a task body, measured from the document margin.
///
/// A task marker is `- [ ] `, whose content starts two columns in, so this is
/// the body's own indent and is independent of how deeply sub-tasks nest.
const TASK_CLAUSE_INDENT: &str = "  ";

/// A generated target roadmap, its fragment, and the model behind both.
pub struct Generated {
    /// Complete target document, terminated as [`Shape`] selected.
    pub target: String,
    /// Complete fragment document, terminated as [`Shape`] selected.
    pub fragment: String,
    /// The dependency graph, held separately from the rendered text.
    pub model: Model,
    /// Number given to the target's first phase.
    pub phase_origin: usize,
}

/// Build a target roadmap, a fragment, and the model that governs both.
///
/// `edge_selectors` supplies one selector per generated step; `shape` selects
/// optional valid document features. Every clause generated is in one of the
/// three positions `docs/mapsplice-design.md` section 7 recognizes.
///
/// The fragment depends on the edit because one edit is defined by its
/// fragment: an in-place replacement supplies a fragment holding exactly the
/// addressed task, whereas an insert or a retiring replacement supplies the
/// ordinary multi-task fragment. Rendering the right one here keeps the
/// fragment's bytes beside the model that predicts them.
pub fn generate(
    edge_selectors: &[u8],
    shape: Shape,
    edit: Edit,
    anchorless_selector: u8,
) -> Result<Generated, fmt::Error> {
    let model = Model::generate(edge_selectors, anchorless_selector);
    let target = retarget(render_target(shape, &model)?, shape.line_ending());
    let fragment = retarget(render_fragment(edit, shape, &model)?, shape.line_ending());
    Ok(Generated {
        target,
        fragment,
        model,
        phase_origin: shape.phase_origin(),
    })
}

/// Return `rendered` with every line terminator replaced by `ending`.
///
/// Both documents are rendered with LF and converted in one place rather than
/// threading an ending through every `writeln!`. The conversion is a single
/// pass over the string, so the generated bytes are what a CRLF file actually
/// holds — and, because the fragment is converted too, the fragment exercises
/// the CRLF input path that an insert or replace splices from.
fn retarget(rendered: String, ending: &str) -> String {
    if ending == "\n" {
        return rendered;
    }
    // Every terminator gains exactly one byte, so counting them sizes the
    // buffer exactly rather than by an estimate.
    let added = rendered.matches('\n').count();
    let mut converted = String::with_capacity(rendered.len() + added);
    for line in rendered.split_inclusive('\n') {
        match line.strip_suffix('\n') {
            Some(body) => {
                converted.push_str(body);
                converted.push_str(ending);
            }
            None => converted.push_str(line),
        }
    }
    converted
}

/// Render the target roadmap, spacing each clause according to its form.
fn render_target(shape: Shape, model: &Model) -> Result<String, fmt::Error> {
    let sub_task_indent = sub_task_indent(shape);
    let origin = shape.phase_origin();
    let mut document = String::new();
    if shape.has(Shape::PREAMBLE) {
        document.push_str("# Generated roadmap\n\nPreamble text before the first phase.\n\n");
    }
    for phase in 0..PHASE_COUNT {
        writeln!(document, "## {}. {}\n", phase + origin, phase_label(phase))?;
        for offset in 0..STEPS_PER_PHASE {
            let step = phase * STEPS_PER_PHASE + offset;
            writeln!(
                document,
                "### {}.{}. {}\n",
                phase + origin,
                offset + 1,
                step_label(step)
            )?;
            for position in 0..TASKS_PER_STEP {
                let task = step * TASKS_PER_STEP + position;
                let id = ItemId::new(Level::Task, task);
                let rendered = render_task(id, shape, model, sub_task_indent)?;
                document.push_str(&rendered);
            }
        }
    }
    if shape.has(Shape::TRAILING_SECTION) {
        document.push_str("---\n\nUnrelated prose after the last phase.\n");
    }
    Ok(document)
}

/// Render one task, including its clause and its addendum sub-tasks.
///
/// A clause stays in its container's body only while it sits within three
/// columns of that container's content start; beyond that the Markdown parser
/// reads it as an indented code block and the recognizer never sees a clause.
/// Each container therefore passes its own absolute body indent: two columns
/// for a task (`- [ ] ` starts its content there) and two columns past the
/// sub-task marker for a sub-task. Deriving a sub-task's indent by appending
/// to the task's would over-indent it and move the clause out of reach.
fn render_task(
    id: ItemId,
    shape: Shape,
    model: &Model,
    sub_task_indent: &str,
) -> Result<String, fmt::Error> {
    let checked = checkbox(shape, id.index);
    let origin = shape.phase_origin();
    let mut item = format!(
        "- [{}] {}. {}\n",
        checked,
        old_anchor(id, origin),
        task_label(id.index)
    );
    render_clauses(
        &mut item,
        model,
        id,
        ClauseContext {
            body_indent: TASK_CLAUSE_INDENT,
            phase_origin: origin,
        },
    );
    item.push_str(&incidental_prose());
    if shape.has(Shape::WRAPPED_PROSE) {
        item.push_str("  Unrelated prose wrapped\n  across two source lines.\n");
    }
    let sub_task_body_indent = format!("{sub_task_indent}  ");
    for (position, sub_task) in sub_tasks_of_task(id.index).iter().enumerate() {
        writeln!(
            item,
            "{sub_task_indent}- [ ] {}.{}. {}",
            old_anchor(id, origin),
            position + 1,
            sub_task_label(id.index, position)
        )?;
        render_clauses(
            &mut item,
            model,
            *sub_task,
            ClauseContext {
                body_indent: &sub_task_body_indent,
                phase_origin: origin,
            },
        );
    }
    if let Some(bullet) = render_anchorless(id, model) {
        item.push_str(bullet);
    }
    Ok(item)
}

/// Return the addendum identities belonging to one task index.
fn sub_tasks_of_task(task: usize) -> Vec<ItemId> {
    let step = task.div_euclid(TASKS_PER_STEP);
    let is_tail = task.rem_euclid(TASKS_PER_STEP) == TASKS_PER_STEP - 1;
    if !is_tail {
        return Vec::new();
    }
    (0..SUB_TASKS_PER_TAIL)
        .map(|sub_task| ItemId::new(Level::SubTask, step * SUB_TASKS_PER_TAIL + sub_task))
        .collect()
}

/// Return the rendered checkbox state for one item.
const fn checkbox(shape: Shape, index: usize) -> &'static str {
    if !shape.has(Shape::CHECKBOX_STATES) {
        return " ";
    }
    match index.rem_euclid(2) {
        0 => " ",
        _ => "x",
    }
}

/// Summary text the generator renders for one phase identity.
#[must_use]
pub fn phase_label(phase: usize) -> String { format!("Generated phase {phase}") }

/// Summary text the generator renders for one step identity.
#[must_use]
pub fn step_label(step: usize) -> String { format!("Generated step {step}") }

/// Summary text the generator renders for one task identity.
#[must_use]
pub fn task_label(task: usize) -> String { format!("Generated task {task}") }

/// Summary text the generator renders for one addendum sub-task identity.
#[must_use]
pub fn sub_task_label(task: usize, position: usize) -> String {
    format!("Generated sub-task {task}-{position}")
}

/// Summary text the generator renders for one fragment task position.
#[must_use]
pub fn fragment_label(index: usize) -> String { format!("Generated fragment task {index}") }

/// Unrelated numeric prose the generator emits beside each clause.
///
/// Every entry is a number-shaped token that shares an anchor's spelling with
/// some roadmap item, so a rewriter that substituted every number rather than
/// resolving dependency contexts would corrupt it. Each is deliberately
/// outside the dependency grammar: a `§`-sigilled section reference, a
/// semantic version, an incidental quantity, and a clause-shaped line inside a
/// fenced code example.
pub const INCIDENTAL_TEXTS: [&str; 4] = [
    "See §1.1.",
    "Released 1.4.0.",
    "Count 27.",
    "Requires 1.1.1.",
];

/// The fenced code example the generator emits into every task body.
///
/// Spelled as it appears inside a task block, body indent and all, so the
/// property suite can compare a rendered block against this one constant rather
/// than restate the text and let the two drift. It carries LF terminators,
/// which is the form a comparison of *content* normalizes to.
pub const FENCED_EXAMPLE: &str = "  ```text\n  Requires 1.1.1.\n  ```\n";

/// Return the incidental prose block the generator emits for one task.
///
/// The fenced example is last so the block stays a single well-formed body.
#[must_use]
pub fn incidental_prose() -> String {
    let mut text = format!(
        "  {}\n  {}\n  {}\n",
        INCIDENTAL_TEXTS[0], INCIDENTAL_TEXTS[1], INCIDENTAL_TEXTS[2]
    );
    text.push_str(FENCED_EXAMPLE);
    text
}

/// Return the sub-task indentation the generated shape selects.
///
/// Both the target and an in-place fragment must agree on this, or the two
/// documents would nest their sub-tasks differently under the same shape.
const fn sub_task_indent(shape: Shape) -> &'static str {
    if shape.has(Shape::DEEP_SUB_TASK_INDENT) {
        "    "
    } else {
        "  "
    }
}
