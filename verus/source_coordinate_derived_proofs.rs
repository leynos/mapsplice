// Derived ordering and CRLF theorems for the source-coordinate fold.
//
// Included by `verus/lib.rs` beside `source_coordinate_proofs.rs`. These check
// the plan-level derived properties over the recursive prefix fold: a
// completed CRLF pair advances the line exactly once under either convention,
// and successful fold points never move backwards.

use vstd::arithmetic::div_mod::lemma_mod_division_less_than_divisor;

verus! {

/// One successful byte step keeps a coordinate pair in line-major order.
proof fn lemma_step_ordered(
    line: int,
    column: int,
    byte: u8,
    prev_cr: bool,
    next_lf: bool,
    advance: LineAdvance,
    width: ColumnWidth,
)
    requires
        line >= 1 && column >= 1,
    ensures
        ({
            let term = spec_terminator(byte, prev_cr, next_lf);
            let next_line = spec_next_line(line, term, advance);
            let next_column = spec_next_column(column, byte, term, advance, width);
            next_line > line || (next_line == line && next_column >= column)
        }),
{
    let term = spec_terminator(byte, prev_cr, next_lf);
    if !spec_breaks_line(term, advance) && !spec_suppressed(term, advance)
        && byte == b'\t' && width == ColumnWidth::TabStops {
        lemma_mod_division_less_than_divisor(column - 1, 4);
    }
}

/// A later successful prefix fold extends an earlier one in coordinate order,
/// and every successful prefix keeps positive one-based coordinates.
proof fn lemma_fold_ordered(
    bytes: Seq<u8>,
    earlier: int,
    later: int,
    line: int,
    column: int,
    advance: LineAdvance,
    width: ColumnWidth,
)
    requires
        0 <= earlier <= later <= bytes.len(),
        line >= 1 && column >= 1,
    ensures
        match spec_fold_prefix(bytes, earlier, line, column, advance, width) {
            None => spec_fold_prefix(bytes, later, line, column, advance, width).is_none(),
            Some(found) => found.0 >= 1 && found.1 >= 1 && match spec_fold_prefix(
                bytes, later, line, column, advance, width,
            ) {
                None => true,
                Some(later_found) => later_found.0 > found.0
                    || (later_found.0 == found.0 && later_found.1 >= found.1),
            },
        },
    decreases later - earlier,
{
    if later > earlier {
        lemma_fold_ordered(bytes, earlier, later - 1, line, column, advance, width);
        lemma_fold_prefix_step(bytes, later, line, column, advance, width);
        if let Some(found) = spec_fold_prefix(bytes, earlier, line, column, advance, width) {
            if let Some(before) = spec_fold_prefix(bytes, later - 1, line, column, advance, width) {
                let prev_cr = later >= 2 && bytes[later - 2] == b'\r';
                let next_lf = later < bytes.len() && bytes[later] == b'\n';
                lemma_step_ordered(
                    before.0, before.1, bytes[later - 1], prev_cr, next_lf, advance, width,
                );
            }
        }
    } else if let Some(found) = spec_fold_prefix(bytes, earlier, line, column, advance, width) {
        assert(found.0 >= 1 && found.1 >= 1);
    }
}

/// A CRLF pair advances the line exactly once and resets the column to one.
proof fn lemma_crlf_once(
    bytes: Seq<u8>,
    index: int,
    line: int,
    column: int,
    advance: LineAdvance,
    width: ColumnWidth,
)
    requires
        0 <= index && index + 2 <= bytes.len(),
        bytes[index] == b'\r',
        bytes[index + 1] == b'\n',
        line >= 1 && column >= 1,
    ensures
        match spec_fold_prefix(bytes, index, line, column, advance, width) {
            Some(found) => found.0 < usize::MAX as int
                && (advance == LineAdvance::AtCr || found.1 < usize::MAX as int)
                ==> spec_fold_prefix(bytes, index + 2, line, column, advance, width)
                    == Some((found.0 + 1, 1)),
            None => true,
        },
{
    lemma_fold_prefix_step(bytes, index + 1, line, column, advance, width);
    lemma_fold_prefix_step(bytes, index + 2, line, column, advance, width);
    if let Some(found) = spec_fold_prefix(bytes, index, line, column, advance, width) {
        let prev_cr = index >= 1 && bytes[index - 1] == b'\r';
        let next_lf = index + 1 < bytes.len() && bytes[index + 1] == b'\n';
        assert(spec_terminator(bytes[index], prev_cr, next_lf) == Terminator::CrLfLead);
        let before_lf = spec_fold_prefix(bytes, index + 1, line, column, advance, width);
        if let Some(mid) = before_lf {
            assert(spec_terminator(
                bytes[index + 1],
                index + 2 >= 2 && bytes[index] == b'\r',
                index + 2 < bytes.len() && bytes[index + 2] == b'\n',
            ) == Terminator::CrLfTail);
            assert(mid.0 == found.0 || mid.0 == found.0 + 1);
        }
    }
}

} // verus!
