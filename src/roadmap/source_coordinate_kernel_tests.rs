//! Unit checks for the shared source-coordinate kernel.
//!
//! These cases pin the two observation conventions, the checked overflow
//! states and the single-pass cursor property independently of the proof.

use std::cell::Cell;

use super::{
    ByteContext,
    ColumnWidth,
    CoordinateRules,
    LineAdvance,
    SourcePoint,
    Terminator,
    advance_coordinate,
    classify_terminator,
    offsets_are_sorted_boundaries,
    sorted_positions,
    tab_width,
};

thread_local! {
    /// Byte visits recorded by the current test thread.
    static VISITS: Cell<usize> = const { Cell::new(0) };
}

/// Clear the recorded source-byte visits for this thread.
pub(super) fn reset_visits() { VISITS.with(|visits| visits.set(0)); }

/// Record one source byte visited by the fold.
pub(super) fn record_byte() { VISITS.with(|visits| visits.set(visits.get() + 1)); }

/// Return the source bytes visited since the last reset.
pub(super) fn visits() -> usize { VISITS.with(Cell::get) }

/// Start position at line one, column one.
const START: SourcePoint = SourcePoint { line: 1, column: 1 };

/// Convenience rules constructor for the two conventions.
fn rules(advance: LineAdvance, width: ColumnWidth) -> CoordinateRules {
    CoordinateRules { advance, width }
}

/// Fold requested offsets with one convention, panicking when rejected.
fn fold_points(
    source: &str,
    offsets: &[usize],
    advance: LineAdvance,
    width: ColumnWidth,
) -> Vec<SourcePoint> {
    sorted_positions(source, START, offsets, rules(advance, width))
        .expect("valid sorted requests should fold")
        .points
}

#[test]
fn pinned_multibyte_tab_crlf_coordinates_match_each_convention() {
    let source = "é\t\r\n";
    let offsets = [3usize, 4, 5];
    let classification = fold_points(source, &offsets, LineAdvance::AtLf, ColumnWidth::Bytes);
    assert_eq!(
        classification,
        vec![
            SourcePoint { line: 1, column: 4 },
            SourcePoint { line: 1, column: 5 },
            SourcePoint { line: 2, column: 1 },
        ],
        "classification counts bytes and advances at the LF of a CRLF pair"
    );
    let dependency = fold_points(source, &offsets, LineAdvance::AtCr, ColumnWidth::TabStops);
    assert_eq!(
        dependency,
        vec![
            SourcePoint { line: 1, column: 5 },
            SourcePoint { line: 2, column: 1 },
            SourcePoint { line: 2, column: 1 },
        ],
        "dependency locations expand tabs and advance at the CR, suppressing the LF"
    );
}

#[test]
fn coordinate_crlf_advances_once_under_each_convention() {
    let source = "a\r\nb";
    let at_lf = fold_points(
        source,
        &[0, 1, 2, 3, 4],
        LineAdvance::AtLf,
        ColumnWidth::Bytes,
    );
    assert_eq!(
        at_lf,
        vec![
            SourcePoint { line: 1, column: 1 },
            SourcePoint { line: 1, column: 2 },
            SourcePoint { line: 1, column: 3 },
            SourcePoint { line: 2, column: 1 },
            SourcePoint { line: 2, column: 2 },
        ],
        "the CR of CRLF stays on line one and the LF advances the line once"
    );
    let at_cr = fold_points(
        source,
        &[0, 1, 2, 3, 4],
        LineAdvance::AtCr,
        ColumnWidth::Bytes,
    );
    assert_eq!(
        at_cr,
        vec![
            SourcePoint { line: 1, column: 1 },
            SourcePoint { line: 1, column: 2 },
            SourcePoint { line: 2, column: 1 },
            SourcePoint { line: 2, column: 1 },
            SourcePoint { line: 2, column: 2 },
        ],
        "the CR advances the line once and the following LF adds no column"
    );
}

#[test]
fn dependency_tabs_expand_to_four_column_stops() {
    let source = "A\tRequires none.";
    let dependency = fold_points(source, &[2, 3], LineAdvance::AtCr, ColumnWidth::TabStops);
    assert_eq!(
        dependency,
        vec![
            SourcePoint { line: 1, column: 5 },
            SourcePoint { line: 1, column: 6 },
        ],
        "a tab after one byte advances to column five; the next byte to six"
    );
    let bytes = fold_points(source, &[2, 3], LineAdvance::AtCr, ColumnWidth::Bytes);
    assert_eq!(
        bytes,
        vec![
            SourcePoint { line: 1, column: 3 },
            SourcePoint { line: 1, column: 4 },
        ],
        "byte columns count a tab as one column"
    );
}

#[test]
fn terminated_classification_and_tab_width_are_total() {
    assert_eq!(
        classify_terminator(b'\r', false, true),
        Terminator::CrLfLead,
        "a CR before LF starts a split pair"
    );
    assert_eq!(
        classify_terminator(b'\n', true, false),
        Terminator::CrLfTail,
        "an LF after CR ends a split pair"
    );
    assert_eq!(tab_width(0), None, "column zero has no tab width");
    assert_eq!(tab_width(1), Some(4), "column one tabs to column five");
    assert_eq!(tab_width(5), Some(4), "column five tabs to column nine");
    assert_eq!(
        advance_coordinate(
            1,
            1,
            ByteContext {
                byte: b'\r',
                prev_cr: false,
                next_lf: true,
            },
            rules(LineAdvance::AtLf, ColumnWidth::Bytes),
        ),
        Some(SourcePoint { line: 1, column: 2 }),
        "the split CR still occupies a column"
    );
}

#[test]
fn sorted_requests_reject_invalid_boundaries_and_order() {
    let source = "é\n";
    assert!(
        !offsets_are_sorted_boundaries(source, &[1]),
        "an offset inside a scalar is rejected"
    );
    assert!(
        !offsets_are_sorted_boundaries(source, &[3, 0]),
        "a decreasing request is rejected"
    );
    assert!(
        !offsets_are_sorted_boundaries(source, &[4]),
        "an out-of-range request is rejected"
    );
    assert!(
        sorted_positions(
            source,
            START,
            &[3, 0],
            rules(LineAdvance::AtLf, ColumnWidth::Bytes),
        )
        .is_none(),
        "a decreasing batch produces no successful prefix"
    );
    assert!(
        sorted_positions(
            source,
            START,
            &[1],
            rules(LineAdvance::AtLf, ColumnWidth::Bytes),
        )
        .is_none(),
        "an interior byte request produces no location"
    );
    let empty = sorted_positions("", START, &[], rules(LineAdvance::AtLf, ColumnWidth::Bytes))
        .expect("empty input with no requests succeeds");
    assert_eq!(empty.points, Vec::new(), "no requests produce no points");
    assert_eq!(empty.bytes_advanced, 0, "no bytes are advanced");
}

#[test]
fn sorted_positions_reject_overflowing_advances() {
    assert!(
        sorted_positions(
            "a\n",
            SourcePoint {
                line: usize::MAX,
                column: 1,
            },
            &[2],
            rules(LineAdvance::AtLf, ColumnWidth::Bytes)
        )
        .is_none(),
        "a newline at the maximum line overflows"
    );
    assert!(
        sorted_positions(
            "a",
            SourcePoint {
                line: 1,
                column: usize::MAX,
            },
            &[1],
            rules(LineAdvance::AtLf, ColumnWidth::Bytes)
        )
        .is_none(),
        "a column increment beyond the maximum overflows"
    );
    assert!(
        sorted_positions(
            "\t",
            SourcePoint {
                line: 1,
                column: usize::MAX - 1,
            },
            &[1],
            rules(LineAdvance::AtLf, ColumnWidth::TabStops)
        )
        .is_none(),
        "a tab stop increment beyond the maximum overflows"
    );
}

#[test]
fn sorted_positions_stops_at_the_last_request() {
    let source = "abc\r\ndef trailing bytes";
    let fold = sorted_positions(
        source,
        START,
        &[0, 0, 2, 8],
        rules(LineAdvance::AtLf, ColumnWidth::Bytes),
    )
    .expect("the sorted batch folds");
    assert_eq!(
        fold.bytes_advanced, 8,
        "the cursor stops at the last request instead of rescanning the tail"
    );
    assert!(
        fold.bytes_advanced < source.len(),
        "the unrequested tail must not be advanced"
    );
    assert_eq!(
        fold.points.first(),
        fold.points.get(1),
        "duplicate requests agree"
    );
}

/// Fold `offsets` and return the independently recorded byte visits.
fn recorded_visits(source: &str, offsets: &[usize]) -> usize {
    reset_visits();
    sorted_positions(
        source,
        START,
        offsets,
        rules(LineAdvance::AtLf, ColumnWidth::Bytes),
    )
    .expect("the sorted batch folds");
    visits()
}

#[test]
fn sorted_positions_visits_each_source_byte_at_most_once() {
    let source = "abc\r\ndef trailing bytes";
    assert_eq!(
        recorded_visits(source, &[0, 0, 2, 8]),
        8,
        "repeated and increasing requests visit only the bytes up to the last request"
    );
    assert_eq!(
        recorded_visits(source, &[2, 8]),
        8,
        "an increasing batch starts its cursor at zero and visits the same prefix"
    );
    assert_eq!(
        recorded_visits(source, &[0, 0, 0]),
        0,
        "duplicate requests at the start visit no source byte"
    );
}
