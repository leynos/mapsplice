//! Assert one generated dependency-edit case against its oracle outcome.
//!
//! Split from `tests/support/dependency_case.rs`, which builds and runs the
//! case, so that each file stays under the 400-line limit.
//!
//! Two obligations meet here and must not be conflated. A check on what an item
//! *says* normalizes `\r\n` to `\n` first, because a target may be generated
//! with either terminator and the renderer may change an item's terminators
//! while leaving its text alone. A check on what the file *holds* may not
//! normalize anything: a rejected edit has to leave the target with the exact
//! bytes it started from, which is why [`assert_target_unchanged`] is the one
//! assertion here that compares raw strings.

use std::collections::BTreeSet;

use mapsplice::{MapspliceError, RoadmapError};
use proptest::{
    prelude::*,
    test_runner::{TestCaseError, TestCaseResult},
};

use super::{
    dependency_case::{Case, CaseOutcome, Mode, prepare_workspace, run_case},
    generation::{
        FENCED_EXAMPLE,
        INCIDENTAL_TEXTS,
        fragment_label,
        phase_label,
        step_label,
        sub_task_label,
        task_label,
    },
    oracle::{
        AnchorlessWarning,
        Expectation,
        FRAGMENT_BASE,
        ItemId,
        Level,
        Model,
        SUB_TASKS_PER_TAIL,
        TASKS_PER_STEP,
    },
    rendered_block::{item_block, strip_fenced_regions},
    workspace_support::Workspace,
};

/// Body bullet the generator renders for a flagged anchorless task.
///
/// The comparison is normalized to LF, matching [`content_view`].
const ANCHORLESS_BULLET: &str = "\n  - Requires none.\n";

/// Assert that one generated edit matches its independently computed outcome.
pub fn assert_generated_edit(case: &Case, mode: Mode) -> TestCaseResult {
    let workspace = prepare_workspace(case)?;
    let outcome = run_case(&workspace, case, mode);

    match &case.expectation {
        Expectation::Reject { stalled } => assert_rejected(stalled, outcome, &workspace, case),
        Expectation::Accept { .. } => assert_accepted_outcome(outcome, case),
    }
}

/// Assert an edit that must be refused names a stranded anchor and leaves the target untouched.
fn assert_rejected(
    stalled: &BTreeSet<String>,
    outcome: Result<CaseOutcome, MapspliceError>,
    workspace: &Workspace,
    case: &Case,
) -> TestCaseResult {
    match outcome {
        Err(MapspliceError::Roadmap(RoadmapError::DanglingDependency { anchor, .. })) => {
            prop_assert!(
                stalled.contains(&anchor.to_string()),
                "rejection must name a stranded anchor; named `{anchor}`, stranded {stalled:?}",
            );
            assert_target_unchanged(workspace, &case.generated.target)
        }
        Err(other) => {
            prop_assert!(
                false,
                "expected a dangling-dependency rejection naming one of {stalled:?}, got `{other}`",
            );
            Ok(())
        }
        Ok(_) => {
            prop_assert!(
                false,
                "edit must be rejected: surviving consumers still require {stalled:?}",
            );
            Ok(())
        }
    }
}

/// Assert an edit that must succeed did, and rendered what the oracle predicts.
fn assert_accepted_outcome(
    outcome: Result<CaseOutcome, MapspliceError>,
    case: &Case,
) -> TestCaseResult {
    match outcome {
        Err(error) => {
            prop_assert!(false, "edit must succeed, but failed with `{error}`");
            Ok(())
        }
        Ok(accepted) => assert_accepted(&accepted, case),
    }
}

/// Assert a successful edit renders exactly the anchors the oracle predicts.
///
/// Every assertion is scoped to the block the owning item renders, not to the
/// whole document. A document-wide `contains` would be satisfied by another
/// item's text, and in particular by the fenced code example the generator
/// emits into every task body spelling `Requires 1.1.1.`, which would make a
/// clause assertion for that anchor vacuous.
fn assert_accepted(outcome: &CaseOutcome, case: &Case) -> TestCaseResult {
    let rendered = outcome.rendered.as_str();
    let Some(anchors) = case.expectation.anchors() else {
        prop_assert!(false, "accepted case must carry expected anchors");
        return Ok(());
    };
    let retired = case.expectation.retired().cloned().unwrap_or_default();

    for (identity, anchor) in anchors {
        if identity.is_fragment() {
            continue;
        }
        let stem = item_stem(*identity);
        let Some(block) = item_block(rendered, &stem) else {
            prop_assert!(
                false,
                "surviving identity {identity:?} must render a summary containing \
                 `{stem}`\nrendered:\n{rendered}",
            );
            return Ok(());
        };
        let expected = format!("{anchor}. {stem}");
        prop_assert!(
            content_view(block).contains(&expected),
            "surviving identity {identity:?} must render as `{expected}`\nblock:\n{block}",
        );
    }

    for (consumer, prerequisite, expected_anchor) in case.expectation.rewritten() {
        let Some(block) = item_block(rendered, &item_stem(*consumer)) else {
            prop_assert!(
                false,
                "consumer {consumer:?} must render a summary to carry a clause",
            );
            return Ok(());
        };
        let clause = format!("Requires {expected_anchor}.");
        let normalized = content_view(block);
        prop_assert!(
            normalized.contains(&clause),
            "consumer {consumer:?} must carry a clause `{clause}` for \
             {prerequisite:?}\nblock:\n{normalized}",
        );
        assert_clause_is_not_incidental(&normalized, &clause, *consumer)?;
    }

    assert_no_retired_clause(rendered, &retired, case)?;
    assert_anchorless_warning(outcome, case)
}

/// Assert the anchorless bullet and warning contract for one accepted edit.
///
/// A flagged task that survives keeps its bullet verbatim and produces exactly
/// one warning naming its post-edit anchor. A task the edit removes leaves no
/// bullet and no warning, and an un-flagged model is silent.
fn assert_anchorless_warning(outcome: &CaseOutcome, case: &Case) -> TestCaseResult {
    let rendered = content_view(&outcome.rendered);
    if let Some(expected) = case.expectation.anchorless() {
        assert_surviving_anchorless(outcome, &rendered, expected)
    } else {
        prop_assert!(
            !rendered.contains(ANCHORLESS_BULLET),
            "a removed or un-flagged task must leave no anchorless bullet\n{rendered}",
        );
        prop_assert!(
            outcome.warnings.is_empty(),
            "a removed or un-flagged task must report no warnings, got {:?}",
            outcome.warnings
        );
        Ok(())
    }
}

/// Assert a surviving flagged task keeps its bullet and names its new anchor.
fn assert_surviving_anchorless(
    outcome: &CaseOutcome,
    rendered: &str,
    expected: &AnchorlessWarning,
) -> TestCaseResult {
    // The bullet is appended after the task's sub-tasks, so `item_block` ends
    // before it for a tail task. Counting the exact rendered bullet in the
    // document keeps the assertion on the bullet's verbatim text; the warning's
    // item anchor below ties that surviving clause to the flagged task.
    prop_assert_eq!(
        rendered.matches(ANCHORLESS_BULLET).count(),
        1,
        "surviving flagged task {:?} must keep its bullet verbatim\n{}",
        expected.task,
        rendered
    );
    prop_assert_eq!(
        outcome.warnings.len(),
        1,
        "one surviving anchorless task must report exactly one warning, got {:?}",
        outcome.warnings
    );
    let Some(warning) = outcome.warnings.first() else {
        prop_assert!(false, "a surviving anchorless task must report a warning");
        return Ok(());
    };
    prop_assert_eq!(
        warning.kind().code(),
        "mapsplice::dependency::anchorless_clause",
        "warning must carry the anchorless-clause code"
    );
    prop_assert_eq!(
        warning.item().map(|item| item.to_string()),
        Some(expected.anchor.clone()),
        "warning must name the task's post-edit anchor"
    );
    prop_assert!(
        warning.location().is_some(),
        "warning must carry the clause's source coordinates"
    );
    let label = format!("task {}", expected.anchor);
    prop_assert!(
        warning.to_string().contains(&label),
        "warning display `{warning}` must name `{label}`"
    );
    Ok(())
}

/// Assert the clause appears outside the item's fenced code examples.
///
/// The generator writes a fenced block whose content is itself clause-shaped,
/// so `block.contains(clause)` alone cannot distinguish a real clause from that
/// example. Removing the fenced regions first is what makes the assertion bite.
fn assert_clause_is_not_incidental(block: &str, clause: &str, consumer: ItemId) -> TestCaseResult {
    let outside_fences = strip_fenced_regions(block);
    prop_assert!(
        outside_fences.contains(clause),
        "consumer {consumer:?} must carry `{clause}` outside its fenced code examples; the only \
         occurrence was inside one\nblock:\n{block}",
    );
    Ok(())
}

/// Assert no rewritten clause points at an anchor a removed identity vacated.
///
/// This is the identity-preservation obligation in observable form: a clause
/// reading a retired anchor would mean a consumer had silently resolved to a
/// different item that inherited the old number.
fn assert_no_retired_clause(
    rendered: &str,
    retired: &BTreeSet<String>,
    case: &Case,
) -> TestCaseResult {
    let live_anchors = case
        .expectation
        .anchors()
        .into_iter()
        .flat_map(|anchors| anchors.values().cloned())
        .collect::<BTreeSet<_>>();

    let outside_fences = content_view(&strip_fenced_regions(rendered));
    for anchor in retired {
        if live_anchors.contains(anchor) {
            continue;
        }
        for spelling in clause_spellings(rendered, anchor) {
            prop_assert!(
                !outside_fences.contains(&spelling),
                "retired anchor `{anchor}` must not survive in `{spelling}`\nrendered:\n{rendered}",
            );
        }
    }
    Ok(())
}

/// Return every clause spelling that names `anchor`, in a blind scan.
///
/// The scan is deliberately naive and does not reuse the production clause
/// recognizer: it splits on whitespace and reports tokens whose punctuation
/// stripped equals the anchor. A false positive is resolved by the caller
/// checking whether the anchor is live, so the scan can afford to be coarse.
/// `str::split_whitespace` treats `\r` as a separator, so the scan needs no
/// line-ending adaptation of its own.
fn clause_spellings(rendered: &str, anchor: &str) -> Vec<String> {
    let with_dot = format!("{anchor}.");
    rendered
        .split_whitespace()
        .filter(|token| token.trim_matches(['-', '*', '`']) == with_dot)
        .map(|_| format!("Requires {anchor}."))
        .collect()
}

/// Assert unrelated numeric text is preserved verbatim, whatever the outcome.
///
/// Each task's incidental prose and fenced example are checked inside that
/// task's own block, so a surviving stray copy elsewhere in the document
/// cannot satisfy the assertion. A delete whose anchor precedes a task
/// legitimately removes that task's block, so only blocks still present are
/// inspected. The comparison normalizes terminators because this obligation is
/// about the *text* surviving a rewrite, not about which terminator the
/// renderer chose for the item it sits in; the byte-level claim is made
/// separately, by [`assert_target_unchanged`] on the rejection path.
pub fn assert_incidental_text_survives(case: &Case, mode: Mode) -> TestCaseResult {
    let workspace = prepare_workspace(case)?;

    let Ok(outcome) = run_case(&workspace, case, mode) else {
        assert_target_unchanged(&workspace, &case.generated.target)?;
        return Ok(());
    };
    let normalized = content_view(&outcome.rendered);

    let mut inspected = 0_usize;
    for identity in Model::per_task_identities() {
        if identity.is_fragment() {
            continue;
        }
        let Some(block) = item_block(&normalized, &item_stem(identity)) else {
            continue;
        };
        inspected += 1;
        for fragment in &INCIDENTAL_TEXTS[..3] {
            prop_assert!(
                block.contains(fragment),
                "incidental text `{fragment}` must survive inside {identity:?}'s \
                 block\nblock:\n{block}",
            );
        }
        prop_assert!(
            block.contains(FENCED_EXAMPLE),
            "task {identity:?} must keep its fenced example untouched\nblock:\n{block}",
        );
    }
    prop_assert!(
        inspected > 0,
        "at least one task block must survive to inspect\nrendered:\n{normalized}",
    );
    Ok(())
}

/// Return the summary stem the generator renders for one identity.
fn item_stem(identity: ItemId) -> String {
    match identity.level {
        Level::Phase => phase_label(identity.index),
        Level::Step => step_label(identity.index),
        Level::Task if identity.is_fragment() => fragment_label(identity.index - FRAGMENT_BASE),
        Level::Task => task_label(identity.index),
        Level::SubTask => sub_task_label(
            identity.index.div_euclid(SUB_TASKS_PER_TAIL) * TASKS_PER_STEP + TASKS_PER_STEP - 1,
            identity.index.rem_euclid(SUB_TASKS_PER_TAIL),
        ),
    }
}

/// Assert the target file still holds exactly the generated bytes.
fn assert_target_unchanged(workspace: &Workspace, expected: &str) -> TestCaseResult {
    let after = workspace
        .dir
        .read_to_string("target.md")
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    prop_assert!(
        after == expected,
        "target must be left byte-identical\nexpected:\n{expected}\ngot:\n{after}",
    );
    Ok(())
}

/// Return `text` with CRLF terminators reduced to LF for a content comparison.
///
/// Only the checks that ask *what an item says* use this. Nothing that asks
/// *what bytes the file holds* may, which is why the preservation assertion
/// compares raw strings.
fn content_view(text: &str) -> String { text.replace("\r\n", "\n") }
