//! Preservation policy for unchanged Markdown parser nodes.

use markdown::mdast::Node;

use super::render_block_in;
use crate::roadmap::{
    error::RoadmapResult,
    preservation_events::{CanonicalFallbackReason, PreservationRenderOutcome},
};

/// Marker kind used to detect unstable list numbering.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ListMarker {
    /// Numbered marker carrying its ordinal.
    Ordered(u32),
    /// Bullet marker without an ordinal.
    Unordered,
}

/// Opening character and width of a Markdown code fence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Fence {
    /// Backtick or tilde used by the opener.
    character: char,
    /// Number of repeated opener characters.
    length: usize,
}

/// A list or fence line with its indentation measured once per scan.
/// Keeping both values together prevents a trimmed line being mistaken for
/// an unindented marker when it follows a fenced or indented code block.
#[derive(Clone, Copy)]
struct MarkdownLine<'a> {
    /// Content after leading whitespace.
    content: &'a str,
    /// Leading whitespace in bytes, as used by the formatter stability rules.
    indent: usize,
}

impl<'a> From<&'a str> for MarkdownLine<'a> {
    fn from(raw: &'a str) -> Self {
        let content = raw.trim_start();
        Self {
            content,
            indent: raw.len() - content.len(),
        }
    }
}

/// Stateful linear scan for formatter-unstable task-list content.
struct TaskListStabilityScan {
    /// Fence currently shielding list-like lines from marker checks.
    open_fence: Option<Fence>,
    /// Indentation of the first task checklist marker, when present.
    checklist_indent: Option<usize>,
    /// Whether the preceding source line was blank.
    previous_line_was_blank: bool,
    /// Whether an indented code block is active in the task body.
    in_indented_code: bool,
    /// Most recent list marker and its indentation.
    previous_marker: Option<(usize, ListMarker)>,
    /// Indentation stack for nested list markers.
    marker_indents: Vec<usize>,
    /// Whether a fence requires canonical rendering.
    has_unstable_code_fence: bool,
}

impl TaskListStabilityScan {
    /// Create a scan configured for the task-list indentation in `original`.
    fn new(original: &str) -> Self {
        Self {
            open_fence: None,
            checklist_indent: checklist_marker_indent(original),
            previous_line_was_blank: false,
            in_indented_code: false,
            previous_marker: None,
            marker_indents: Vec::new(),
            has_unstable_code_fence: false,
        }
    }

    /// Scan one source line and return whether it makes list formatting unstable.
    fn scan_line(&mut self, line: MarkdownLine<'_>) -> bool {
        let line_is_blank = line.content.is_empty();
        if self.open_fence.is_some() && self.is_fenced_line(line) {
            self.previous_line_was_blank = line_is_blank;
            return false;
        }
        if self.is_indented_code_line(line) {
            self.previous_line_was_blank = line_is_blank;
            return false;
        }
        if self.is_fenced_line(line) {
            self.previous_line_was_blank = line_is_blank;
            return false;
        }
        self.previous_line_was_blank = line_is_blank;
        list_marker(line).is_some_and(|marker| self.is_unstable_marker(marker))
    }

    /// Return whether `line` is part of a fenced code region.
    fn is_fenced_line(&mut self, line: MarkdownLine<'_>) -> bool {
        if let Some(opening) = self.open_fence {
            if closes_fence(line, opening) {
                self.open_fence = None;
            }
            return true;
        }
        let Some(opening) = fence(line) else {
            return false;
        };
        self.has_unstable_code_fence |= opening.character == '~' || opening.length >= 4;
        self.open_fence = Some(opening);
        true
    }

    /// Return whether `line` belongs to an indented-code region in a task body.
    fn is_indented_code_line(&mut self, line: MarkdownLine<'_>) -> bool {
        if self.in_indented_code {
            if line.content.is_empty() || is_indented_code_block_line(line, self.checklist_indent) {
                return true;
            }
            self.in_indented_code = false;
        }
        if self.previous_line_was_blank && is_indented_code_block_line(line, self.checklist_indent)
        {
            self.in_indented_code = true;
            return true;
        }
        false
    }

    /// Update the linear marker state and report a formatter-unstable marker.
    fn is_unstable_marker(&mut self, marker: (usize, ListMarker)) -> bool {
        let (indent, kind) = marker;
        let has_unstable_order = matches!(
            (self.previous_marker, kind),
            (
                Some((previous_indent, ListMarker::Ordered(previous))),
                ListMarker::Ordered(current),
            ) if previous_indent == indent && current != previous + 1
        );
        while self
            .marker_indents
            .last()
            .is_some_and(|parent| *parent >= indent)
        {
            self.marker_indents.pop();
        }
        let has_overindented_nesting = indent > 0
            && self
                .marker_indents
                .last()
                .is_some_and(|parent| indent > parent + 2);
        self.marker_indents.push(indent);
        self.previous_marker = Some(marker);
        has_unstable_order || has_overindented_nesting
    }
}

/// Render an unchanged node from preserved source unless policy requires
/// canonical output.
pub(super) fn render_preserved_or_canonical(
    node: &Node,
    original: &str,
    indent: usize,
    source: Option<&str>,
) -> RoadmapResult<String> {
    if is_formatter_unstable(node, original) {
        render_block_in(node, indent, source)
    } else {
        Ok(trim_preserved_separator(original).to_owned())
    }
}

/// Render preserved task-item source unless formatting policy requires canonical output.
pub(super) fn render_preserved_task_or_canonical(
    original: &str,
    canonical: impl FnOnce() -> RoadmapResult<String>,
) -> RoadmapResult<(String, PreservationRenderOutcome)> {
    formatter_fallback_reason(original).map_or_else(
        || {
            Ok((
                trim_preserved_separator(original).to_owned(),
                PreservationRenderOutcome::PreservedSource,
            ))
        },
        |reason| {
            canonical().map(|rendered| {
                (
                    rendered,
                    PreservationRenderOutcome::CanonicalFallback(reason),
                )
            })
        },
    )
}

/// Return the first closed formatter-stability reason requiring canonical output.
fn formatter_fallback_reason(original: &str) -> Option<CanonicalFallbackReason> {
    let mut scan = TaskListStabilityScan::new(original);
    for line in original.lines() {
        if scan.scan_line(line.into()) {
            return Some(CanonicalFallbackReason::UnstableListMarker);
        }
    }
    scan.has_unstable_code_fence
        .then_some(CanonicalFallbackReason::UnstableCodeFence)
}

/// Remove only the separator newlines outside a preserved source span.
fn trim_preserved_separator(original: &str) -> &str { original.trim_end_matches('\n') }

/// Decide whether a node's preserved source requires canonical rendering.
fn is_formatter_unstable(node: &Node, original: &str) -> bool {
    match node {
        Node::List(_) => has_unstable_list_marker(original),
        Node::Code(_) => has_unstable_code_fence(original),
        _ => false,
    }
}

/// Detect fence forms whose formatting is not stable under the canonical renderer.
fn has_unstable_code_fence(original: &str) -> bool {
    let mut open_fence = None;
    original.lines().map(MarkdownLine::from).any(|line| {
        if let Some(fence) = open_fence {
            if closes_fence(line, fence) {
                open_fence = None;
            }
            return false;
        }
        let Some(fence) = fence(line) else {
            return false;
        };
        if fence.character == '~' || fence.length >= 4 {
            true
        } else {
            open_fence = Some(fence);
            false
        }
    })
}

/// Detect ordered or nested list markers that can change during formatting.
fn has_unstable_list_marker(original: &str) -> bool {
    let mut scan = TaskListStabilityScan::new(original);
    original.lines().any(|line| scan.scan_line(line.into()))
}

/// Return the leading indentation of the first task-list marker in `original`.
fn checklist_marker_indent(original: &str) -> Option<usize> {
    original.lines().map(MarkdownLine::from).find_map(|line| {
        (line.content.starts_with("- [ ") || line.content.starts_with("- [x]"))
            .then_some(line.indent)
    })
}

/// Return whether a blank-separated line is indented as a task item's code body.
fn is_indented_code_block_line(line: MarkdownLine<'_>, checklist_indent: Option<usize>) -> bool {
    checklist_indent.is_some_and(|indent| line.indent >= indent + 10)
}

/// Parse a Markdown fence opener from a line, if present.
fn fence(line: MarkdownLine<'_>) -> Option<Fence> {
    let trimmed = line.content;
    let character = trimmed.chars().next()?;
    matches!(character, '`' | '~').then_some(())?;
    let length = trimmed
        .chars()
        .take_while(|candidate| *candidate == character)
        .count();
    (length >= 3).then_some(Fence { character, length })
}

/// Return whether a line closes a fence with at least the opener's width.
fn closes_fence(line: MarkdownLine<'_>, opening: Fence) -> bool {
    let trimmed = line.content;
    let remainder = trimmed.trim_start_matches(opening.character);
    let length = trimmed.len() - remainder.len();
    length >= opening.length && remainder.trim().is_empty()
}

/// Parse a list marker and its leading indentation from a Markdown line.
fn list_marker(line: MarkdownLine<'_>) -> Option<(usize, ListMarker)> {
    let trimmed = line.content;
    let indent = line.indent;
    if trimmed.starts_with("- ") && !trimmed.starts_with("- [") {
        return Some((indent, ListMarker::Unordered));
    }

    let (digits, rest) = trimmed.split_once('.')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    rest.starts_with(' ')
        .then(|| {
            digits
                .parse()
                .ok()
                .map(|ordinal| (indent, ListMarker::Ordered(ordinal)))
        })
        .flatten()
}

#[cfg(test)]
#[path = "render_preservation_tests.rs"]
mod tests;
