// The source-coordinate classifier and checked byte advance, shared verbatim.
//
// Everything in this file is emitted by `source_coordinate_kernel!`, once per
// build mode. `source_span_kernel.rs` invokes the `exec` mode; `verus/lib.rs`
// includes the shared macro and `verus/source_coordinate_proofs.rs` invokes the
// `verified` mode. The executable bodies are written once, here, and the mode
// token selects whether the ordinary compiler or Verus receives them; there is
// no second implementation to drift.
//
// The kernel owns one physical terminator classification and the checked byte
// advance over a one-based line and column. `LineAdvance` records where a
// caller observes a CRLF pair ending, and `ColumnWidth` records whether tab
// bytes count singly or expand to four-column stops. These are observation
// conventions; the kernel itself never normalizes the source.
//
// Every literal `fn` declaration is kept on one line of the invocation. This
// file is scanned textually by `scripts/check-verification-ledger.sh`, and a
// declaration that survives only as `fn $name` would not satisfy a ledger
// claim.

/// Emit the source-coordinate classifier and byte advance for one build mode.
/// Emit the source-coordinate classifier and checked byte advance.
macro_rules! source_coordinate_kernel {
    ($mode:ident) => {
        source_coordinate_types!($mode);

        verified_function! {
            $mode
            /// Classify one source byte's role in a line termination.
            #[must_use]
            pub(crate) fn classify_terminator(byte: u8, prev_cr: bool, next_lf: bool) -> Terminator;
            requires(true);
            ensures(result => result == spec_terminator(byte, prev_cr, next_lf));
            proof_first {
            }
            before {
            }
            proof_before {
            }
            proof_after {
            }
            after {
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
        }

        verified_function! {
            $mode
            /// Width of a tab at a one-based column, or `None` at column zero.
            ///
            /// The remainder spelling is the verified kernel's division model.
            #[expect(
                clippy::integer_division_remainder_used,
                reason = "the four-column tab stop requires the verified remainder model"
            )]
            #[must_use]
            pub(crate) fn tab_width(column: usize) -> Option<usize>;
            requires(true);
            ensures(result => match result {
                Some(width) => width as int == spec_tab_width(column as int) && 1 <= width <= 4,
                None => column == 0,
            });
            proof_first {
            }
            before {
            }
            proof_before {
            }
            proof_after {
            }
            after {
                let zero_based = column.checked_sub(1)?;
                let remainder = zero_based % 4;
                Some(4 - remainder)
            }
        }

        verified_function! {
            $mode
            /// Advance one one-based coordinate across one source byte.
            ///
            /// Returns `None` when the column is zero or the checked line or
            /// column increment would overflow `usize`.
            #[must_use]
            pub(crate) fn advance_coordinate(
                line: usize,
                column: usize,
                context: ByteContext,
                rules: CoordinateRules,
            ) -> Option<SourcePoint>;
            requires(true);
            ensures(result => match result {
                Some(point) => {
                    &&& column >= 1
                    &&& point.line as int == spec_next_line(
                        line as int,
                        spec_terminator(context.byte, context.prev_cr, context.next_lf),
                        rules.advance,
                    )
                    &&& point.column as int == spec_next_column(
                        column as int,
                        context.byte,
                        spec_terminator(context.byte, context.prev_cr, context.next_lf),
                        rules.advance,
                        rules.width,
                    )
                }
                None => {
                    column < 1
                        || spec_next_line(
                            line as int,
                            spec_terminator(context.byte, context.prev_cr, context.next_lf),
                            rules.advance,
                        ) > usize::MAX as int
                        || spec_next_column(
                            column as int,
                            context.byte,
                            spec_terminator(context.byte, context.prev_cr, context.next_lf),
                            rules.advance,
                            rules.width,
                        ) > usize::MAX as int
                }
            });
            proof_first {
            }
            before {
            }
            proof_before {
            }
            proof_after {
            }
            after {
                if column == 0 {
                    return None;
                }
                let terminator = classify_terminator(
                    context.byte,
                    context.prev_cr,
                    context.next_lf,
                );
                let breaks = match rules.advance {
                    LineAdvance::AtLf => match terminator {
                        Terminator::Content => false,
                        Terminator::LoneCr => true,
                        Terminator::LoneLf => true,
                        Terminator::CrLfLead => false,
                        Terminator::CrLfTail => true,
                    },
                    LineAdvance::AtCr => match terminator {
                        Terminator::Content => false,
                        Terminator::LoneCr => true,
                        Terminator::LoneLf => true,
                        Terminator::CrLfLead => true,
                        Terminator::CrLfTail => false,
                    },
                };
                let suppressed = match rules.advance {
                    LineAdvance::AtLf => false,
                    LineAdvance::AtCr => match terminator {
                        Terminator::CrLfTail => true,
                        _ => false,
                    },
                };
                if breaks {
                    match line.checked_add(1) {
                        Some(next_line) => Some(SourcePoint { line: next_line, column: 1 }),
                        None => None,
                    }
                } else if suppressed {
                    Some(SourcePoint { line, column })
                } else {
                    let step = match rules.width {
                        ColumnWidth::TabStops => match context.byte {
                            b'\t' => tab_width(column),
                            _ => Some(1),
                        },
                        ColumnWidth::Bytes => Some(1),
                    };
                    match step {
                        Some(step) => match column.checked_add(step) {
                            Some(next_column) => {
                                Some(SourcePoint { line, column: next_column })
                            }
                            None => None,
                        },
                        None => None,
                    }
                }
            }
        }
    };
}
