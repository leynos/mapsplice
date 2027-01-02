// Source-coordinate specifications, lemmas and the verified expansion.
//
// This file is included at the crate root by `verus/lib.rs`. The executable
// bodies remain domain-owned in `src/roadmap/source_coordinate_kernel.macro.rs`
// and are proven through the `verified` expansion below, so the proof and the
// product compile the same function text.

// The byte-visit probe hook expands to nothing in the verified build. It is
// defined here, after the selector obligations in `verus/lib.rs`, so the
// captured classifier fixtures keep their recorded line numbers.
macro_rules! record_byte_visit {
    () => {};
}

verus! {


/// The physical role of one byte in a line termination.
pub open spec fn spec_terminator(byte: u8, prev_cr: bool, next_lf: bool) -> Terminator {
    if byte == b'\r' {
        if next_lf {
            Terminator::CrLfLead
        } else {
            Terminator::LoneCr
        }
    } else if byte == b'\n' {
        if prev_cr {
            Terminator::CrLfTail
        } else {
            Terminator::LoneLf
        }
    } else {
        Terminator::Content
    }
}

/// Whether the byte advances the line under the chosen convention.
pub open spec fn spec_breaks_line(term: Terminator, advance: LineAdvance) -> bool {
    match advance {
        LineAdvance::AtLf => match term {
            Terminator::Content => false,
            Terminator::LoneCr => true,
            Terminator::LoneLf => true,
            Terminator::CrLfLead => false,
            Terminator::CrLfTail => true,
        },
        LineAdvance::AtCr => match term {
            Terminator::Content => false,
            Terminator::LoneCr => true,
            Terminator::LoneLf => true,
            Terminator::CrLfLead => true,
            Terminator::CrLfTail => false,
        },
    }
}

/// Whether the LF of a split CRLF pair belongs to the preceding line and is
/// suppressed rather than counted as a column.
pub open spec fn spec_suppressed(term: Terminator, advance: LineAdvance) -> bool {
    match advance {
        LineAdvance::AtLf => false,
        LineAdvance::AtCr => match term {
            Terminator::CrLfTail => true,
            _ => false,
        },
    }
}

/// Width of a tab at a one-based column, in four-column stops.
pub open spec fn spec_tab_width(column: int) -> int {
    if column < 1 {
        0
    } else {
        4 - ((column - 1) % 4)
    }
}

/// The line after one byte.
pub open spec fn spec_next_line(line: int, term: Terminator, advance: LineAdvance) -> int {
    if spec_breaks_line(term, advance) {
        line + 1
    } else {
        line
    }
}

/// The column after one byte.
pub open spec fn spec_next_column(
    column: int,
    byte: u8,
    term: Terminator,
    advance: LineAdvance,
    width: ColumnWidth,
) -> int {
    if spec_breaks_line(term, advance) {
        1
    } else if spec_suppressed(term, advance) {
        column
    } else if byte == b'\t' && width == ColumnWidth::TabStops {
        column + spec_tab_width(column)
    } else {
        column + 1
    }
}

/// Fold the first `end` bytes of `bytes` from a one-based start position.
///
/// `None` means the fold is illegal: a non-positive coordinate, or a checked
/// line or column increment that would leave `usize`.
pub open spec fn spec_fold_prefix(
    bytes: Seq<u8>,
    end: int,
    line: int,
    column: int,
    advance: LineAdvance,
    width: ColumnWidth,
) -> Option<(int, int)>
    decreases end,
{
    if end <= 0 {
        if line >= 1 && column >= 1
            && line <= usize::MAX as int && column <= usize::MAX as int {
            Some((line, column))
        } else {
            None
        }
    } else {
        match spec_fold_prefix(bytes, end - 1, line, column, advance, width) {
            None => None,
            Some(prev) => {
                let term = spec_terminator(
                    bytes[end - 1],
                    end >= 2 && bytes[end - 2] == b'\r',
                    end < bytes.len() && bytes[end] == b'\n',
                );
                let next_line = spec_next_line(prev.0, term, advance);
                let next_column = spec_next_column(prev.1, bytes[end - 1], term, advance, width);
                if next_line >= 1 && next_column >= 1
                    && next_line <= usize::MAX as int
                    && next_column <= usize::MAX as int {
                    Some((next_line, next_column))
                } else {
                    None
                }
            },
        }
    }
}

/// Whether one sorted-request element names an in-range character boundary
/// at or after its predecessor.
pub open spec fn spec_request_ok(bytes: Seq<u8>, offsets: Seq<usize>, index: int) -> bool {
    0 <= index < offsets.len()
        && 0 <= offsets[index] as int <= bytes.len()
        && is_char_boundary(bytes, offsets[index] as int)
        && (index == 0 || offsets[index - 1] <= offsets[index])
}

/// Every requested offset is a nondecreasing character boundary.
pub open spec fn spec_sorted_requests(bytes: Seq<u8>, offsets: Seq<usize>) -> bool {
    forall|i: int| 0 <= i < offsets.len() ==> spec_request_ok(bytes, offsets, i)
}

/// The last requested offset, or zero for no requests.
pub open spec fn spec_last_offset(offsets: Seq<usize>) -> int {
    if offsets.len() == 0 {
        0
    } else {
        offsets[offsets.len() - 1] as int
    }
}

/// Whether one produced point equals the prefix fold at its requested offset.
pub open spec fn spec_point_matches(
    point: SourcePoint,
    bytes: Seq<u8>,
    start_line: int,
    start_column: int,
    offset: int,
    advance: LineAdvance,
    width: ColumnWidth,
) -> bool {
    match spec_fold_prefix(bytes, offset, start_line, start_column, advance, width) {
        Some(pair) => point.line as int == pair.0 && point.column as int == pair.1,
        None => false,
    }
}

/// Every produced point equals the prefix fold at its requested offset.
pub open spec fn spec_positions_match(
    points: Seq<SourcePoint>,
    bytes: Seq<u8>,
    start_line: int,
    start_column: int,
    offsets: Seq<usize>,
    advance: LineAdvance,
    width: ColumnWidth,
) -> bool {
    points.len() == offsets.len()
        && forall|i: int| 0 <= i < offsets.len() ==> spec_point_matches(
            points[i],
            bytes,
            start_line,
            start_column,
            offsets[i] as int,
            advance,
            width,
        )
}

/// Why a batch request is rejected.
///
/// A rejected batch produces no successful prefix: the start is outside the
/// one-based coordinate range, the requests are not a sorted sequence of
/// character boundaries, or some request's prefix fold overflows.
pub open spec fn spec_positions_reject(
    bytes: Seq<u8>,
    start_line: int,
    start_column: int,
    offsets: Seq<usize>,
    advance: LineAdvance,
    width: ColumnWidth,
) -> bool {
    start_line < 1 || start_column < 1
        || start_line > usize::MAX as int || start_column > usize::MAX as int
        || !spec_sorted_requests(bytes, offsets)
        || exists|i: int| 0 <= i < offsets.len() && spec_fold_prefix(
            bytes,
            offsets[i] as int,
            start_line,
            start_column,
            advance,
            width,
        ).is_none()
}

/// The empty prefix fold is the validated start position.
proof fn lemma_fold_prefix_zero(
    bytes: Seq<u8>,
    line: int,
    column: int,
    advance: LineAdvance,
    width: ColumnWidth,
)
    requires
        line >= 1 && column >= 1 && line <= usize::MAX as int && column <= usize::MAX as int,
    ensures
        spec_fold_prefix(bytes, 0, line, column, advance, width) == Some((line, column)),
{
}

/// One byte step of the recursive prefix fold unfolds.
proof fn lemma_fold_prefix_step(
    bytes: Seq<u8>,
    end: int,
    line: int,
    column: int,
    advance: LineAdvance,
    width: ColumnWidth,
)
    requires
        1 <= end <= bytes.len(),
    ensures
        spec_fold_prefix(bytes, end, line, column, advance, width) == (
            match spec_fold_prefix(bytes, end - 1, line, column, advance, width) {
                None => None,
                Some(prev) => {
                    let term = spec_terminator(
                        bytes[end - 1],
                        end >= 2 && bytes[end - 2] == b'\r',
                        end < bytes.len() && bytes[end] == b'\n',
                    );
                    let next_line = spec_next_line(prev.0, term, advance);
                    let next_column = spec_next_column(
                        prev.1, bytes[end - 1], term, advance, width,
                    );
                    if next_line >= 1 && next_column >= 1
                        && next_line <= usize::MAX as int
                        && next_column <= usize::MAX as int {
                        Some((next_line, next_column))
                    } else {
                        None
                    }
                },
            }
        ),
    decreases end,
{
    reveal_with_fuel(spec_fold_prefix, 2);
}

/// A rejected prefix fold rejects every longer prefix of the same bytes.
proof fn lemma_fold_prefix_none_monotonic(
    bytes: Seq<u8>,
    end: int,
    later: int,
    line: int,
    column: int,
    advance: LineAdvance,
    width: ColumnWidth,
)
    requires
        0 <= end <= later <= bytes.len(),
        spec_fold_prefix(bytes, end, line, column, advance, width).is_none(),
    ensures
        spec_fold_prefix(bytes, later, line, column, advance, width).is_none(),
    decreases later - end,
{
    if later > end {
        lemma_fold_prefix_step(bytes, later, line, column, advance, width);
        lemma_fold_prefix_none_monotonic(bytes, end, later - 1, line, column, advance, width);
    }
}

} // verus!

// The shared executable bodies live in the domain module; invoking the
// verified arm here keeps the proof and the product on one implementation.
source_coordinate_kernel!(verified);
source_coordinate_batch_request_kernel!(verified);
source_coordinate_batch_positions_kernel!(verified);
