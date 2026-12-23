//! Render generated `Requires` clauses in their source positions.

use super::super::oracle::{ClauseForm, ItemId, Model, old_anchor};

/// Container rendering state shared by every clause appended inside it.
#[derive(Clone, Copy)]
pub(super) struct ClauseContext<'a> {
    /// Absolute body indent for non-inline clause forms.
    pub(super) body_indent: &'a str,
    /// Numbering origin used to render anchor references.
    pub(super) phase_origin: usize,
}

/// Append every clause whose consumer is `consumer`, in the edge's own form.
///
/// The clauses are written into `item` rather than returned, so the caller can
/// keep a container's summary, clauses, and incidental prose in source order.
pub(super) fn render_clauses(
    item: &mut String,
    model: &Model,
    consumer: ItemId,
    context: ClauseContext<'_>,
) {
    for edge in model.edges_from(consumer) {
        let clause = format!(
            "Requires {}.",
            old_anchor(edge.prerequisite, context.phase_origin)
        );
        let rendered = render_clause(edge.form, &clause, context.body_indent);
        if edge.form == ClauseForm::Inline {
            // The inline form shares the summary line, which the caller has
            // already terminated with a newline. Join it there rather than
            // starting a fresh line: a one-space-indented line is read as a
            // continuation, so appending it would generate the wrong position
            // and leave the inline position untested.
            let newline = item.pop();
            debug_assert_eq!(
                newline,
                Some('\n'),
                "inline clauses require a newline-terminated summary"
            );
            item.push_str(&rendered);
            item.push('\n');
        } else {
            item.push_str(&rendered);
        }
    }
}

/// Render one clause in its generated form.
///
/// `body_indent` is the consumer container's body indent, measured absolutely
/// from the document margin; every non-inline form starts its line there. The
/// inline form carries a single leading space and is meant to be joined to the
/// summary line by the caller, which is what makes it inline rather than a
/// continuation. The nested-bullet forms supply their own list marker.
///
/// The continuation form starts on the line immediately after the summary, with
/// no blank line between them. A blank line would end the summary paragraph and
/// make the clause a body paragraph of its own, which is a different clause
/// position — no longer "continuation text of the summary" but plain body text
/// — so the generated document would not exercise the position the form names.
/// Only the nested-bullet forms open with a blank line, and that is because a
/// list cannot interrupt a paragraph without one.
fn render_clause(form: ClauseForm, clause: &str, body_indent: &str) -> String {
    match form {
        ClauseForm::Inline => format!(" {clause}"),
        ClauseForm::Continuation => format!("{body_indent}{clause}\n"),
        ClauseForm::NestedBullet => format!("\n{body_indent}- {clause}\n"),
        ClauseForm::NestedSubTaskBullet => format!("\n{body_indent}  - {clause}\n"),
    }
}
