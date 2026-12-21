//! Unit coverage for warning display, accessors, and stable codes.

use camino::Utf8PathBuf;
use pretty_assertions::assert_eq;
use rstest::rstest;

use super::{MapspliceWarning, WarningKind};
use crate::roadmap::{RoadmapAnchor, SourceLocation, parse_anchor};

/// Parse a fixture anchor, or return `None` for the preamble marker.
fn anchor(text: Option<&str>) -> Option<RoadmapAnchor> {
    text.map(|raw| parse_anchor(raw).expect("fixture anchor should parse"))
}

/// Inputs and expected display line for one warning rendering row.
struct WarningRow {
    /// Source file path passed to the constructor.
    path: &'static str,
    /// Post-edit item number, or `None` for the preamble.
    item: Option<&'static str>,
    /// Source item number when it differs.
    original: Option<&'static str>,
    /// Keyword position in the source file.
    position: Option<(usize, usize)>,
    /// Expected D6 display line.
    expected: &'static str,
}

/// Render the warning line for one fixture row.
fn render(row: &WarningRow) -> String {
    let location = row
        .position
        .map(|(line, column)| SourceLocation { line, column });
    MapspliceWarning::anchorless_clause(
        Utf8PathBuf::from(row.path),
        anchor(row.item),
        anchor(row.original),
        location,
    )
    .to_string()
}

#[rstest]
#[case::task_renumbered(WarningRow {
    path: "target.md",
    item: Some("1.1.1"),
    original: Some("1.1.2"),
    position: Some((10, 5)),
    expected: concat!(
        "target.md:10:5: warning: task 1.1.1 (was 1.1.2): ",
        "`Requires` clause has no recognizable dependency anchors"
    ),
})]
#[case::task_unchanged(WarningRow {
    path: "target.md",
    item: Some("1.1.2"),
    original: Some("1.1.2"),
    position: Some((10, 5)),
    expected: concat!(
        "target.md:10:5: warning: task 1.1.2: ",
        "`Requires` clause has no recognizable dependency anchors"
    ),
})]
#[case::no_original_number(WarningRow {
    path: "fragment.md",
    item: Some("1.1.1"),
    original: None,
    position: Some((5, 31)),
    expected: concat!(
        "fragment.md:5:31: warning: task 1.1.1: ",
        "`Requires` clause has no recognizable dependency anchors"
    ),
})]
#[case::preamble(WarningRow {
    path: "target.md",
    item: None,
    original: None,
    position: Some((1, 10)),
    expected: concat!(
        "target.md:1:10: warning: preamble: ",
        "`Requires` clause has no recognizable dependency anchors"
    ),
})]
#[case::phase_level(WarningRow {
    path: "target.md",
    item: Some("2"),
    original: Some("1"),
    position: Some((3, 19)),
    expected: concat!(
        "target.md:3:19: warning: phase 2 (was 1): ",
        "`Requires` clause has no recognizable dependency anchors"
    ),
})]
#[case::step_level(WarningRow {
    path: "target.md",
    item: Some("1.1"),
    original: Some("1.2"),
    position: Some((7, 21)),
    expected: concat!(
        "target.md:7:21: warning: step 1.1 (was 1.2): ",
        "`Requires` clause has no recognizable dependency anchors"
    ),
})]
#[case::sub_task_level(WarningRow {
    path: "target.md",
    item: Some("1.1.1.1"),
    original: Some("1.1.1.2"),
    position: Some((15, 35)),
    expected: concat!(
        "target.md:15:35: warning: sub-task 1.1.1.1 (was 1.1.1.2): ",
        "`Requires` clause has no recognizable dependency anchors"
    ),
})]
#[case::unknown_location(WarningRow {
    path: "target.md",
    item: Some("1.1.1"),
    original: None,
    position: None,
    expected: concat!(
        "target.md: warning: task 1.1.1: ",
        "`Requires` clause has no recognizable dependency anchors"
    ),
})]
fn warning_display_rows(#[case] row: WarningRow) {
    let line = render(&row);
    assert_eq!(
        line, row.expected,
        "warning display for item {:?} with original {:?} should match D6",
        row.item, row.original
    );
}

#[test]
fn accessors_expose_the_constructor_inputs() {
    let location = SourceLocation {
        line: 10,
        column: 5,
    };
    let warning = MapspliceWarning::anchorless_clause(
        Utf8PathBuf::from("target.md"),
        anchor(Some("1.1.1")),
        anchor(Some("1.1.2")),
        Some(location),
    );

    assert_eq!(
        warning.kind(),
        WarningKind::AnchorlessDependencyClause,
        "constructor should select the anchorless clause kind"
    );
    assert_eq!(
        warning.path().as_str(),
        "target.md",
        "path accessor should return the source file"
    );
    assert_eq!(
        warning.item().map(|item| item.to_string()),
        Some("1.1.1".to_owned()),
        "item accessor should return the post-edit item"
    );
    assert_eq!(
        warning.original_item().map(|item| item.to_string()),
        Some("1.1.2".to_owned()),
        "original_item accessor should return the source item number"
    );
    assert_eq!(
        warning.location(),
        Some(location),
        "location accessor should return the keyword coordinates"
    );
}

#[test]
fn warning_kind_code_is_namespaced_and_stable() {
    assert_eq!(
        WarningKind::AnchorlessDependencyClause.code(),
        "mapsplice::dependency::anchorless_clause",
        "warning code should stay stable for log correlation and phase 6"
    );
}
