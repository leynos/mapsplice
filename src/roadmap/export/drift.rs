//! Semantic comparison for committed roadmap export documents.

use super::{
    drift_report::DriftReport,
    schema::{ExportDetail, ExportDocument, ExportEntry, ExportPhase, ExportStep, ExportTask},
};

/// Return stable item-oriented differences between two decoded exports.
pub(crate) fn differences(committed: &ExportDocument, fresh: &ExportDocument) -> Vec<String> {
    if committed.format_version != fresh.format_version {
        return vec![format!(
            "~ format_version: {} -> {}",
            committed.format_version, fresh.format_version
        )];
    }
    let mut output = Vec::new();
    let mut report = DriftReport::new(&mut output);
    compare_phases(&committed.phases, &fresh.phases, &mut report);
    output
}

/// A collection whose dotted numbers identify items across exports.
struct NumberedItems<'a, T> {
    /// User-facing item kind for addition and removal messages.
    kind: &'static str,
    /// Label for ordering differences within the parent.
    order_label: &'a str,
    /// Previously committed items in source order.
    old: &'a [T],
    /// Freshly exported items in source order.
    new: &'a [T],
    /// Borrow the stable identifier of an item.
    number: fn(&T) -> &str,
}

/// Match numbered collections once, delegating fields and children to their owner.
fn compare_numbered<T>(
    items: &NumberedItems<'_, T>,
    report: &mut DriftReport<'_>,
    compare: impl Fn(&str, &T, &T, &mut DriftReport<'_>),
) {
    let numbers = |slice: &[T]| {
        slice
            .iter()
            .map(|item| (items.number)(item).to_owned())
            .collect::<Vec<_>>()
    };
    report.order(items.order_label, &numbers(items.old), &numbers(items.new));
    for current in items.new {
        let number = (items.number)(current);
        let name = format!("{} {number}", items.kind);
        if let Some(previous) = items.old.iter().find(|item| (items.number)(item) == number) {
            compare(&name, previous, current, report);
        } else {
            report.lines.push(format!("+ {name} added"));
        }
    }
    let removed = items
        .old
        .iter()
        .map(items.number)
        .filter(|number| !items.new.iter().any(|item| (items.number)(item) == *number));
    report
        .lines
        .extend(removed.map(|number| format!("- {} {number} removed", items.kind)));
}

/// Compare phases by their dotted number.
fn compare_phases(old: &[ExportPhase], new: &[ExportPhase], report: &mut DriftReport<'_>) {
    compare_numbered(
        &NumberedItems {
            kind: "phase",
            order_label: "roadmap phases",
            old,
            new,
            number: |item| &item.number,
        },
        report,
        |item, previous, phase, sink| {
            sink.value(&format!("{item} title"), &previous.title, &phase.title);
            sink.value(
                &format!("{item} requires"),
                &previous.requires,
                &phase.requires,
            );
            sink.external(
                &format!("{item} design_document_requires"),
                &previous.design_document_requires,
                &phase.design_document_requires,
            );
            compare_entries(item, &previous.entries, &phase.entries, sink);
            compare_entries(
                &format!("{item} trailing"),
                &previous.trailing,
                &phase.trailing,
                sink,
            );
            compare_steps(&phase.number, &previous.steps, &phase.steps, sink);
        },
    );
}

/// Compare steps by their dotted number.
fn compare_steps(
    phase_number: &str,
    old: &[ExportStep],
    new: &[ExportStep],
    report: &mut DriftReport<'_>,
) {
    compare_numbered(
        &NumberedItems {
            kind: "step",
            order_label: &format!("phase {phase_number} steps"),
            old,
            new,
            number: |item| &item.number,
        },
        report,
        compare_step,
    );
}

/// Compare a matched step, including its question and nested tasks.
fn compare_step(item: &str, previous: &ExportStep, step: &ExportStep, sink: &mut DriftReport<'_>) {
    sink.value(&format!("{item} title"), &previous.title, &step.title);
    sink.value(
        &format!("{item} question"),
        &previous.question,
        &step.question,
    );
    sink.value(
        &format!("{item} requires"),
        &previous.requires,
        &step.requires,
    );
    sink.external(
        &format!("{item} design_document_requires"),
        &previous.design_document_requires,
        &step.design_document_requires,
    );
    compare_entries(item, &previous.entries, &step.entries, sink);
    compare_entries(
        &format!("{item} trailing"),
        &previous.trailing,
        &step.trailing,
        sink,
    );
    compare_tasks(&step.number, &previous.tasks, &step.tasks, sink);
}

/// Compare tasks by their dotted number.
fn compare_tasks(
    step_number: &str,
    old: &[ExportTask],
    new: &[ExportTask],
    report: &mut DriftReport<'_>,
) {
    compare_numbered(
        &NumberedItems {
            kind: "task",
            order_label: &format!("step {step_number} tasks"),
            old,
            new,
            number: |item| &item.number,
        },
        report,
        |item, previous, task, sink| {
            sink.value(&format!("{item} title"), &previous.title, &task.title);
            sink.state(item, previous.state, task.state);
            sink.value(
                &format!("{item} requires"),
                &previous.requires,
                &task.requires,
            );
            sink.external(
                &format!("{item} design_document_requires"),
                &previous.design_document_requires,
                &task.design_document_requires,
            );
            if previous.external_requires != task.external_requires {
                sink.lines
                    .push(format!("~ {item} external_requires changed"));
            }
            compare_entries(item, &previous.entries, &task.entries, sink);
            compare_details(item, &previous.details, &task.details, sink);
        },
    );
}

/// Compare numbered details by number and unnumbered details by source ordinal.
///
/// `owner` is already formatted, such as `task 1.1.1` or `sub-task 1.1.1.1`, so
/// recursive calls do not stack another level of prefix onto the label.
fn compare_details(
    owner: &str,
    old: &[ExportDetail],
    new: &[ExportDetail],
    report: &mut DriftReport<'_>,
) {
    let old_order = detail_order(old);
    let new_order = detail_order(new);
    report.order(&format!("{owner} details"), &old_order, &new_order);
    let new_unnumbered = compare_new_details(owner, old, new, report);
    for (ordinal, detail) in removed_details(old, new, new_unnumbered) {
        let name = detail_label(detail, ordinal, owner);
        report.lines.push(format!("- {name} removed"));
    }
}

/// Name a detail for the report: by number, or by its source ordinal under `owner`.
fn detail_label(detail: &ExportDetail, ordinal: usize, owner: &str) -> String {
    detail.number.as_ref().map_or_else(
        || format!("detail {ordinal} of {owner}"),
        |number| format!("sub-task {number}"),
    )
}

/// Find the old detail matching a new one, advancing `ordinal` for an unnumbered detail.
fn match_old_detail<'a>(
    detail: &ExportDetail,
    old: &'a [ExportDetail],
    old_unnumbered: &[&'a ExportDetail],
    ordinal: &mut usize,
) -> Option<&'a ExportDetail> {
    detail.number.as_ref().map_or_else(
        || {
            let result = old_unnumbered.get(*ordinal).copied();
            *ordinal += 1;
            result
        },
        |number| {
            old.iter()
                .find(|candidate| candidate.number.as_ref() == Some(number))
        },
    )
}

/// Report added details and compare matched ones; return how many new details are unnumbered.
fn compare_new_details(
    owner: &str,
    old: &[ExportDetail],
    new: &[ExportDetail],
    report: &mut DriftReport<'_>,
) -> usize {
    let old_unnumbered = old
        .iter()
        .filter(|detail| detail.number.is_none())
        .collect::<Vec<_>>();
    let mut ordinal = 0;
    for detail in new {
        let matched = match_old_detail(detail, old, &old_unnumbered, &mut ordinal);
        let name = detail_label(detail, ordinal, owner);
        let Some(previous) = matched else {
            report.lines.push(format!("+ {name} added"));
            continue;
        };
        compare_detail(&name, previous, detail, report);
    }
    ordinal
}

/// Return whether an old detail has no counterpart, advancing `ordinal` for an unnumbered one.
fn is_detail_removed(
    detail: &ExportDetail,
    new: &[ExportDetail],
    new_unnumbered: usize,
    ordinal: &mut usize,
) -> bool {
    detail.number.as_ref().map_or_else(
        || {
            *ordinal += 1;
            new_unnumbered < *ordinal
        },
        |number| {
            !new.iter()
                .any(|candidate| candidate.number.as_ref() == Some(number))
        },
    )
}

/// List each old detail that the new list no longer carries, with its unnumbered ordinal.
fn removed_details<'a>(
    old: &'a [ExportDetail],
    new: &[ExportDetail],
    new_unnumbered: usize,
) -> Vec<(usize, &'a ExportDetail)> {
    let mut ordinal = 0;
    old.iter()
        .filter_map(|detail| {
            is_detail_removed(detail, new, new_unnumbered, &mut ordinal)
                .then_some((ordinal, detail))
        })
        .collect()
}

/// Describe structural and unnumbered details in their source order.
fn detail_order(details: &[ExportDetail]) -> Vec<String> {
    details
        .iter()
        .enumerate()
        .map(|(index, detail)| {
            detail
                .number
                .clone()
                .unwrap_or_else(|| format!("detail {}", index + 1))
        })
        .collect()
}

/// Compare one matched detail and its nested content.
fn compare_detail(
    name: &str,
    old: &ExportDetail,
    new: &ExportDetail,
    report: &mut DriftReport<'_>,
) {
    report.value(&format!("{name} title"), &old.title, &new.title);
    report.state(name, old.state, new.state);
    report.value(&format!("{name} requires"), &old.requires, &new.requires);
    report.external(
        &format!("{name} design_document_requires"),
        &old.design_document_requires,
        &new.design_document_requires,
    );
    compare_entries(name, &old.entries, &new.entries, report);
    compare_details(name, &old.details, &new.details, report);
}

/// Compare entries by source ordinal and report their changed fields.
fn compare_entries(
    item: &str,
    old: &[ExportEntry],
    new: &[ExportEntry],
    report: &mut DriftReport<'_>,
) {
    for (index, entry) in new.iter().enumerate() {
        let name = format!("{item} entry {}", index + 1);
        let Some(previous) = old.get(index) else {
            report.lines.push(format!("+ {name} added"));
            continue;
        };
        report.value(&format!("{name} key"), &previous.key, &entry.key);
        report.value(&format!("{name} value"), &previous.value, &entry.value);
        report.table(&name, previous.table.as_ref(), entry.table.as_ref());
        compare_entries(&name, &previous.entries, &entry.entries, report);
    }
    for index in new.len()..old.len() {
        report
            .lines
            .push(format!("- {item} entry {} removed", index + 1));
    }
}
