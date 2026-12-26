//! Integration coverage for edit-time warnings returned through `RunOutcome`.
//!
//! The snapshot pins D7 ordering across every dependency region, and the
//! explicit cases pin D17: a replacement that `replacement_is_noop`
//! short-circuits still reports its anchorless clause, while `complete` and
//! `export` report none on the same kind of roadmap.

#[path = "support/workspace.rs"]
mod workspace_support;

use camino::Utf8Path;
use mapsplice::{MapspliceWarning, run_from_args};
use rstest::rstest;
use workspace_support::{TestResult, create_workspace};

/// Document carrying an anchorless clause in every dependency region.
///
/// The parser assigns the final top-level block after step 1.2's task to step
/// 1.2's trailing block, so the snapshot attributes that clause to step 1.2.
const REGION_ROADMAP: &str = concat!(
    "Preamble Requires none.\n\n",
    "## 1. Phase title Requires none.\n\n",
    "Phase body Requires none.\n\n",
    "### 1.1. Step title Requires none.\n\n",
    "Step body Requires none.\n\n",
    "- [ ] 1.1.1. Task summary Requires none.\n",
    "  Continuation Requires none.\n\n",
    "  - Body bullet Requires none.\n",
    "  - [ ] 1.1.1.1. Sub-task summary Requires none.\n\n",
    "    Sub-task body Requires none.\n\n",
    "  | Header |\n",
    "  | --- |\n",
    "  | Requires none. |\n\n",
    "Step trailing Requires none.\n\n",
    "### 1.2. Second step\n\n",
    "- [ ] 1.2.1. Second task.\n\n",
    "Phase trailing Requires none.\n",
);

/// Phase fragment appended to trigger the edit pipeline without rewriting
/// existing target items.
const APPENDED_PHASE: &str = concat!(
    "## 9. Added phase\n\n",
    "### 9.1. Added step\n\n",
    "- [ ] 9.1.1. Added task.\n",
);

/// Roadmap with an anchorless clause in task 1.1.2.
const ANCHORLESS_TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task.\n\n",
    "  - Requires none.\n",
);

/// Fragment reproducing task 1.1.2 so replacement normalizes to a no-op.
const NOOP_REPLACEMENT: &str = concat!("- [ ] 1.1.2. Second task.\n\n", "  - Requires none.\n",);

/// Format warnings one per line, replacing `root` with `<workspace>`.
fn format_warnings(warnings: &[MapspliceWarning], root: &Utf8Path) -> String {
    let root_text = root.as_str();
    warnings
        .iter()
        .map(|warning| warning.to_string().replace(root_text, "<workspace>"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn region_owner_warnings_snapshot_in_document_order() -> TestResult {
    let workspace = create_workspace()?;
    workspace.write_target(REGION_ROADMAP)?;
    workspace.write_fragment(APPENDED_PHASE)?;
    let outcome = run_from_args([
        "mapsplice",
        "append",
        workspace.target.as_str(),
        workspace.fragment.as_str(),
    ])?;
    let root = workspace
        .target
        .parent()
        .ok_or("workspace target path should have a parent directory")?;
    let rendered = format_warnings(&outcome.warnings, root);

    insta::assert_snapshot!(rendered, @r"
<workspace>/target.md:1:10: warning: preamble: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:3:19: warning: phase 1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:5:12: warning: phase 1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:7:21: warning: step 1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:9:11: warning: step 1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:23:15: warning: step 1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:11:27: warning: task 1.1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:12:16: warning: task 1.1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:14:17: warning: task 1.1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:21:5: warning: task 1.1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:15:35: warning: sub-task 1.1.1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:17:19: warning: sub-task 1.1.1.1: `Requires` clause has no recognizable dependency anchors
<workspace>/target.md:29:16: warning: step 1.2: `Requires` clause has no recognizable dependency anchors
");
    Ok(())
}

#[test]
fn noop_replacement_still_reports_anchorless_warning() -> TestResult {
    let workspace = create_workspace()?;
    workspace.write_target(ANCHORLESS_TARGET)?;
    workspace.write_fragment(NOOP_REPLACEMENT)?;
    let outcome = run_from_args([
        "mapsplice",
        "replace",
        workspace.target.as_str(),
        "1.1.2",
        workspace.fragment.as_str(),
    ])?;

    if outcome.stdout.as_deref() != Some(ANCHORLESS_TARGET) {
        return Err("identical replacement should return the original target text".into());
    }
    if outcome.warnings.len() != 1 {
        return Err(format!(
            "no-op replacement should keep its anchorless warning, got {:?}",
            outcome.warnings
        )
        .into());
    }
    let warning = outcome
        .warnings
        .first()
        .ok_or("no-op replacement should report the anchorless clause")?;
    if warning.kind().code() != "mapsplice::dependency::anchorless_clause" {
        return Err(format!("warning should carry the stable anchorless code: {warning}").into());
    }
    if !warning.to_string().ends_with(concat!(
        "fragment.md:3:5: warning: task 1.1.2: ",
        "`Requires` clause has no recognizable dependency anchors",
    )) {
        return Err(
            format!("no-op replacement should point at the fragment clause: {warning}").into(),
        );
    }
    Ok(())
}

#[test]
fn complete_and_export_do_not_report_anchorless_warnings() -> TestResult {
    let workspace = create_workspace()?;
    workspace.write_target(ANCHORLESS_TARGET)?;

    let deleted = run_from_args(["mapsplice", "delete", workspace.target.as_str(), "1.1.1"])?;
    if deleted.warnings.len() != 1 {
        return Err(format!(
            concat!(
                "non-vacuity: an edit on the same roadmap should report the anchorless clause, ",
                "got {:?}"
            ),
            deleted.warnings
        )
        .into());
    }

    let completed = run_from_args(["mapsplice", "complete", workspace.target.as_str(), "1.1.1"])?;
    if !completed.warnings.is_empty() {
        return Err(format!(
            "complete should not diagnose anchorless clauses: {:?}",
            completed.warnings
        )
        .into());
    }

    let exported = run_from_args(["mapsplice", "export", workspace.target.as_str()])?;
    if !exported.warnings.is_empty() {
        return Err(format!(
            "export should not diagnose anchorless clauses: {:?}",
            exported.warnings
        )
        .into());
    }
    Ok(())
}

/// Roadmap whose task body repeats an anchorless clause with an entity-encoded
/// keyword in the second clause.
const DECODED_ENTITY_TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task.\n\n",
    "  - Requ&#105;res none. Requires none.\n",
);

/// Roadmap whose task body prefixes the keyword with a multibyte character.
const MULTIBYTE_TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task.\n\n",
    "  - α Requires none.\n",
);

/// Roadmap whose task body is a multiline blockquote with two clauses.
const BLOCKQUOTE_TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task.\n\n",
    "  > Requires none.\n",
    "  > Requires none.\n",
);

/// Roadmap whose blockquote continuation decodes an entity after stripped space.
const BLOCKQUOTE_ENTITY_TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task.\n\n",
    "  > Requires none.\n",
    "  > &#32;Requires none.\n",
);

/// Warning message shared by the decoded-text coordinate regressions.
const ANCHORLESS_MESSAGE: &str = "`Requires` clause has no recognizable dependency anchors";

/// Append a phase to `target` and return its normalized warning lines.
fn append_warning_lines(target: &str) -> TestResult<String> {
    let workspace = create_workspace()?;
    workspace.write_target(target)?;
    workspace.write_fragment(APPENDED_PHASE)?;
    let outcome = run_from_args([
        "mapsplice",
        "append",
        workspace.target.as_str(),
        workspace.fragment.as_str(),
    ])?;
    let root = workspace
        .target
        .parent()
        .ok_or("workspace target path should have a parent directory")?;
    Ok(format_warnings(&outcome.warnings, root))
}

#[rstest]
#[case::entity_encoded(DECODED_ENTITY_TARGET, [(10, 5), (10, 25)])]
#[case::blockquote(BLOCKQUOTE_TARGET, [(10, 5), (11, 5)])]
#[case::blockquote_entity(BLOCKQUOTE_ENTITY_TARGET, [(10, 5), (11, 10)])]
fn decoded_clauses_report_their_own_source_columns(
    #[case] target: &str,
    #[case] positions: [(usize, usize); 2],
) -> TestResult {
    let rendered = append_warning_lines(target)?;
    let expected = positions
        .iter()
        .map(|&(line, column)| {
            format!(
                "<workspace>/target.md:{line}:{column}: warning: task 1.1.2: {ANCHORLESS_MESSAGE}"
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    if rendered != expected {
        return Err(format!(
            concat!(
                "both clauses should point at their own keyword columns: expected {expected:?}, ",
                "got {rendered:?}"
            ),
            expected = expected,
            rendered = rendered,
        )
        .into());
    }
    Ok(())
}

#[test]
fn multibyte_prefix_reports_byte_column() -> TestResult {
    let rendered = append_warning_lines(MULTIBYTE_TARGET)?;
    let expected = format!("<workspace>/target.md:10:8: warning: task 1.1.2: {ANCHORLESS_MESSAGE}");
    if rendered != expected {
        return Err(format!(
            concat!(
                "the keyword column should count the bytes of α: expected {expected:?}, ",
                "got {rendered:?}"
            ),
            expected = expected,
            rendered = rendered,
        )
        .into());
    }
    Ok(())
}

/// Only standalone keywords can introduce a new anchorless clause.
#[rstest]
#[case::single("Requires RFC-0002 Requires-2.", None)]
#[case::wrapped("Requires RFC-0002\\\n    Requires-2.", None)]
#[case::standalone("Requires-2.", Some(5))]
#[case::following_clause("Requires RFC-0002 Requires-2. Requires none.", Some(35))]
fn document_labels_do_not_start_warning_clauses(
    #[case] clause: &str,
    #[case] column: Option<usize>,
) -> TestResult {
    let rendered = append_warning_lines(&ANCHORLESS_TARGET.replace("Requires none.", clause))?;
    let expected = column.map_or_else(String::new, |offset| {
        format!("<workspace>/target.md:10:{offset}: warning: task 1.1.2: {ANCHORLESS_MESSAGE}")
    });
    if rendered != expected {
        return Err(
            format!("warnings for {clause:?}: expected {expected:?}, got {rendered:?}").into(),
        );
    }
    Ok(())
}
