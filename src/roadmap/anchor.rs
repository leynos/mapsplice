//! Typed identifiers for phases, steps, tasks, sub-tasks, and CLI anchors.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::roadmap::error::{RoadmapError, RoadmapResult};

#[path = "anchor_deserialize.rs"]
mod deserialize;

/// A phase number such as `8`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct PhaseNumber(u32);

/// A step number such as `8.2`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct StepNumber {
    /// Parent phase of this step.
    phase: PhaseNumber,
    /// One-based step ordinal within the phase.
    step: u32,
}

/// A task number such as `8.2.3`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct TaskNumber {
    /// Parent step of this task.
    step: StepNumber,
    /// One-based task ordinal within the step.
    task: u32,
}

/// A sub-task number such as `8.2.3.4`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct SubTaskNumber {
    /// Parent task of this sub-task.
    task: TaskNumber,
    /// One-based sub-task ordinal within the task.
    sub_task: u32,
}

/// Structural level in a roadmap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoadmapItemLevel {
    /// Phase-level operation.
    Phase,
    /// Step-level operation.
    Step,
    /// Task-level operation.
    Task,
    /// Sub-task-level reference.
    SubTask,
}

impl fmt::Display for RoadmapItemLevel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Phase => formatter.write_str("phase"),
            Self::Step => formatter.write_str("step"),
            Self::Task => formatter.write_str("task"),
            Self::SubTask => formatter.write_str("sub-task"),
        }
    }
}

/// A CLI anchor such as `8`, `8.2`, `8.2.3`, or `8.2.3.4`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum RoadmapAnchor {
    /// Phase anchor.
    Phase(PhaseNumber),
    /// Step anchor.
    Step(StepNumber),
    /// Task anchor.
    Task(TaskNumber),
    /// Sub-task anchor.
    SubTask(SubTaskNumber),
}

impl RoadmapAnchor {
    /// Return the structural level.
    #[must_use]
    pub const fn level(self) -> RoadmapItemLevel {
        match self {
            Self::Phase(_) => RoadmapItemLevel::Phase,
            Self::Step(_) => RoadmapItemLevel::Step,
            Self::Task(_) => RoadmapItemLevel::Task,
            Self::SubTask(_) => RoadmapItemLevel::SubTask,
        }
    }
}

/// Write zero directly and pass positive components to the decimal kernel.
fn write_component(formatter: &mut fmt::Formatter<'_>, value: u32) -> fmt::Result {
    if value == 0 {
        return formatter.write_str("0");
    }
    let mut buffer = [0u8; 10];
    let (start, length) = super::anchor_kernel::render_component(value, &mut buffer);
    let digits = buffer.get(start..start + length).ok_or(fmt::Error)?;
    let text = std::str::from_utf8(digits).map_err(|_| fmt::Error)?;
    formatter.write_str(text)
}

/// Write a dotted pair of components.
fn write_components(formatter: &mut fmt::Formatter<'_>, outer: u32, inner: u32) -> fmt::Result {
    write_component(formatter, outer)?;
    formatter.write_str(".")?;
    write_component(formatter, inner)
}

impl fmt::Display for PhaseNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_component(formatter, self.0)
    }
}

impl fmt::Display for StepNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_components(formatter, self.phase.get(), self.step)
    }
}

impl fmt::Display for TaskNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_components(formatter, self.step.phase().get(), self.step.step())?;
        formatter.write_str(".")?;
        write_component(formatter, self.task)
    }
}

impl fmt::Display for SubTaskNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_components(
            formatter,
            self.task.step_number().phase().get(),
            self.task.step_number().step(),
        )?;
        formatter.write_str(".")?;
        write_component(formatter, self.task.task())?;
        formatter.write_str(".")?;
        write_component(formatter, self.sub_task)
    }
}

impl fmt::Display for RoadmapAnchor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Phase(number) => number.fmt(formatter),
            Self::Step(number) => number.fmt(formatter),
            Self::Task(number) => number.fmt(formatter),
            Self::SubTask(number) => number.fmt(formatter),
        }
    }
}

impl From<PhaseNumber> for RoadmapAnchor {
    fn from(value: PhaseNumber) -> Self { Self::Phase(value) }
}

impl From<StepNumber> for RoadmapAnchor {
    fn from(value: StepNumber) -> Self { Self::Step(value) }
}

impl From<TaskNumber> for RoadmapAnchor {
    fn from(value: TaskNumber) -> Self { Self::Task(value) }
}

impl From<SubTaskNumber> for RoadmapAnchor {
    fn from(value: SubTaskNumber) -> Self { Self::SubTask(value) }
}

impl PhaseNumber {
    /// Construct a validated phase number.
    ///
    /// # Example
    ///
    /// ```rust
    /// use mapsplice::PhaseNumber;
    ///
    /// let phase = PhaseNumber::new(8)?;
    ///
    /// assert_eq!(phase.get(), 8);
    /// # Ok::<(), mapsplice::RoadmapError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// All phase values are valid. The result type preserves API compatibility.
    pub const fn new(phase: u32) -> RoadmapResult<Self> { Ok(Self(phase)) }

    /// Return the numeric phase value.
    ///
    /// # Example
    ///
    /// ```rust
    /// use mapsplice::PhaseNumber;
    ///
    /// let phase = PhaseNumber::new(3)?;
    ///
    /// assert_eq!(phase.get(), 3);
    /// # Ok::<(), mapsplice::RoadmapError>(())
    /// ```
    #[must_use]
    pub const fn get(self) -> u32 { self.0 }
}

impl StepNumber {
    /// Construct a validated step number.
    ///
    /// # Errors
    ///
    /// Returns [`RoadmapError::InvalidAnchor`] when `step` is zero.
    pub fn new(phase: PhaseNumber, step: u32) -> RoadmapResult<Self> {
        let step_number = validate_positive(RoadmapItemLevel::Step, step)?;
        Ok(Self {
            phase,
            step: step_number,
        })
    }

    /// Return the parent phase number.
    #[must_use]
    pub const fn phase(self) -> PhaseNumber { self.phase }

    /// Return the step ordinal within the phase.
    #[must_use]
    pub const fn step(self) -> u32 { self.step }
}

impl TaskNumber {
    /// Construct a validated task number.
    ///
    /// # Errors
    ///
    /// Returns [`RoadmapError::InvalidAnchor`] when `task` is zero.
    pub fn new(step: StepNumber, task: u32) -> RoadmapResult<Self> {
        let task_number = validate_positive(RoadmapItemLevel::Task, task)?;
        Ok(Self {
            step,
            task: task_number,
        })
    }

    /// Return the parent step number.
    #[must_use]
    pub const fn step_number(self) -> StepNumber { self.step }

    /// Return the task ordinal within the step.
    #[must_use]
    pub const fn task(self) -> u32 { self.task }
}

impl SubTaskNumber {
    /// Construct a validated sub-task number.
    ///
    /// # Errors
    ///
    /// Returns [`RoadmapError::InvalidAnchor`] when `sub_task` is zero.
    pub fn new(task: TaskNumber, sub_task: u32) -> RoadmapResult<Self> {
        let sub_task_number = validate_positive(RoadmapItemLevel::SubTask, sub_task)?;
        Ok(Self {
            task,
            sub_task: sub_task_number,
        })
    }

    /// Return the parent task number.
    #[must_use]
    pub const fn task_number(self) -> TaskNumber { self.task }

    /// Return the sub-task ordinal within the parent task.
    #[must_use]
    pub const fn sub_task(self) -> u32 { self.sub_task }
}

impl FromStr for RoadmapAnchor {
    type Err = RoadmapError;

    fn from_str(value: &str) -> RoadmapResult<Self> { parse_anchor(value) }
}

/// Parse a CLI anchor such as `8`, `0.2`, `8.2.3`, or `8.2.3.4`.
///
/// # Example
///
/// ```rust
/// use mapsplice::{RoadmapAnchor, parse_anchor};
///
/// assert!(matches!(
///     parse_anchor("8.2.3.4")?,
///     RoadmapAnchor::SubTask(_)
/// ));
/// assert!(parse_anchor("08.2.3").is_err());
/// # Ok::<(), mapsplice::RoadmapError>(())
/// ```
///
/// # Errors
///
/// Returns [`RoadmapError::InvalidAnchor`] when the value is empty, contains
/// empty path segments, includes non-numeric components, has more than four
/// numeric parts, or has a zero component below the phase.
pub fn parse_anchor(value: &str) -> RoadmapResult<RoadmapAnchor> { AnchorInput(value).parse() }

/// Preserve the original text while validating each numeric path component.
struct AnchorInput<'a>(&'a str);

impl AnchorInput<'_> {
    /// Validate the full anchor and assemble its matching roadmap level.
    fn parse(self) -> RoadmapResult<RoadmapAnchor> {
        let parts =
            super::anchor_kernel::parse_anchor_components(self.0).map_err(|_| self.invalid())?;
        let component = |index: usize| parts.component(index).ok_or_else(|| self.invalid());
        match parts.count {
            1 => Ok(PhaseNumber::new(component(0)?)?.into()),
            2 => Ok(build_step_number(component(0)?, component(1)?)?.into()),
            3 => Ok(build_task_number(component(0)?, component(1)?, component(2)?)?.into()),
            4 => Ok(build_sub_task_number(
                component(0)?,
                component(1)?,
                component(2)?,
                component(3)?,
            )?
            .into()),
            _ => Err(self.invalid()),
        }
    }

    /// Preserve the original anchor in the user-facing validation error.
    fn invalid(&self) -> RoadmapError {
        RoadmapError::InvalidAnchor {
            anchor: invalid_anchor_text(self.0),
        }
    }
}

/// Validate and assemble a step from its numeric components.
fn build_step_number(phase: u32, step: u32) -> RoadmapResult<StepNumber> {
    StepNumber::new(PhaseNumber::new(phase)?, step)
}

/// Validate and assemble a task from its numeric components.
fn build_task_number(phase: u32, step: u32, task: u32) -> RoadmapResult<TaskNumber> {
    TaskNumber::new(build_step_number(phase, step)?, task)
}

/// Validate and assemble a sub-task from its numeric components.
fn build_sub_task_number(
    phase: u32,
    step: u32,
    task: u32,
    sub_task: u32,
) -> RoadmapResult<SubTaskNumber> {
    SubTaskNumber::new(build_task_number(phase, step, task)?, sub_task)
}

/// Identify the first zero component below the phase in an anchor spelling.
///
/// The input may be a whole anchor token or a numbered text prefix such as
/// `1.1.0. Invalid`; the part before the first `. ` separator is inspected.
pub(crate) fn zero_component_level(raw: &str) -> Option<&'static str> {
    let anchor = raw.split_once(". ").map_or(raw, |(prefix, _)| prefix);
    let mut parts = anchor.split('.');
    parts.next()?;
    ["step", "task", "sub-task"]
        .into_iter()
        .zip(parts)
        .find_map(|(level, value)| (value == "0").then_some(level))
}

/// Explain a rejected anchor, naming a zero descendant when one is present.
pub(crate) fn invalid_anchor_text(raw: &str) -> String {
    zero_component_level(raw).map_or_else(
        || raw.to_owned(),
        |level| format!("{raw}: {level} number 0 is invalid"),
    )
}

/// Reject a zero-valued component of a roadmap number.
fn validate_positive(level: RoadmapItemLevel, number: u32) -> RoadmapResult<u32> {
    if number == 0 {
        return Err(RoadmapError::InvalidAnchor {
            anchor: format!("{level} number 0"),
        });
    }
    Ok(number)
}
