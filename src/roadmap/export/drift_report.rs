//! The drift report sink: turns ordered comparisons into difference lines.
//!
//! `drift` walks the export tree and calls these helpers at each item, so the
//! formatting of a difference lives in one place. Splitting the sink out keeps
//! each module below the repository's file-size limit while leaving the
//! comparison walkers in `drift.rs`.

use super::schema::{ExportExternalRequirement, ExportState, ExportTable};

/// Collect semantic drift lines without coupling comparisons to formatting.
pub(super) struct DriftReport<'a> {
    /// Ordered human-readable difference lines.
    pub(super) lines: &'a mut Vec<String>,
}

impl<'a> DriftReport<'a> {
    /// Start a report over the supplied output buffer.
    pub(super) const fn new(lines: &'a mut Vec<String>) -> Self { Self { lines } }

    /// Report a changed sequence of identifiers.
    pub(super) fn order(&mut self, field: &str, old: &[String], new: &[String]) {
        if old != new {
            self.lines
                .push(format!("~ {field} order: {old:?} -> {new:?}"));
        }
    }

    /// Report a changed string value.
    pub(super) fn string(&mut self, field: &str, old: &str, new: &str) {
        if old != new {
            self.lines.push(format!("~ {field}: {old:?} -> {new:?}"));
        }
    }

    /// Report a changed string list.
    pub(super) fn strings(&mut self, field: &str, old: &[String], new: &[String]) {
        if old != new {
            self.lines.push(format!("~ {field}: {old:?} -> {new:?}"));
        }
    }

    /// Report a changed external-requirement list.
    ///
    /// Each requirement is rendered as `DOCUMENT [ref, ref]` rather than with
    /// `Debug`, so the user-facing drift line stays stable if the internal type
    /// or its field names change.
    pub(super) fn external(
        &mut self,
        field: &str,
        old: &[ExportExternalRequirement],
        new: &[ExportExternalRequirement],
    ) {
        if old != new {
            self.lines.push(format!(
                "~ {field}: {} -> {}",
                render_external(old),
                render_external(new)
            ));
        }
    }

    /// Report a changed optional string value.
    pub(super) fn optional_string(&mut self, field: &str, old: Option<&str>, new: Option<&str>) {
        if old != new {
            self.lines.push(format!("~ {field}: {old:?} -> {new:?}"));
        }
    }

    /// Report a changed checkbox state.
    pub(super) fn state(&mut self, item: &str, old: ExportState, new: ExportState) {
        self.string(&format!("{item} state"), old.as_str(), new.as_str());
    }

    /// Report an entry's optional table gaining, losing or changing cells.
    pub(super) fn table(
        &mut self,
        entry_name: &str,
        old: Option<&ExportTable>,
        new: Option<&ExportTable>,
    ) {
        let name = format!("{entry_name} table");
        match (old, new) {
            (None, None) => {}
            (None, Some(_)) => self.lines.push(format!("+ {name} added")),
            (Some(_), None) => self.lines.push(format!("- {name} removed")),
            (Some(previous), Some(table)) => {
                self.strings(&format!("{name} header"), &previous.header, &table.header);
                self.rows(&name, &previous.rows, &table.rows);
            }
        }
    }

    /// Report added, removed and changed body rows by source ordinal.
    fn rows(&mut self, table_name: &str, old: &[Vec<String>], new: &[Vec<String>]) {
        for (index, row) in new.iter().enumerate() {
            let name = format!("{table_name} row {}", index + 1);
            let Some(previous) = old.get(index) else {
                self.lines.push(format!("+ {name} added"));
                continue;
            };
            if previous != row {
                // Debug-format each row so cell boundaries stay visible even
                // when a cell carries a literal `|`; joining with pipes could
                // render two different rows identically.
                self.lines
                    .push(format!("~ {name}: {previous:?} -> {row:?}"));
            }
        }
        for index in new.len()..old.len() {
            self.lines
                .push(format!("- {table_name} row {} removed", index + 1));
        }
    }
}

/// Render external requirements as a stable, type-independent list.
///
/// Each entry is `DOCUMENT [ref, ref]`, or `DOCUMENT []` when it has no
/// references. Entries are joined with `, `. An empty list renders as `[]`.
fn render_external(requirements: &[ExportExternalRequirement]) -> String {
    if requirements.is_empty() {
        return "[]".to_owned();
    }
    requirements
        .iter()
        .map(|requirement| format!("{} [{}]", requirement.document, requirement.refs.join(", ")))
        .collect::<Vec<_>>()
        .join(", ")
}
