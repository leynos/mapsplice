// The sorted-position folding kernel, shared verbatim between proof and product.
//
// `source_coordinate_kernel!` emits the terminator classifier and checked byte
// advance, and `source_coordinate_batch_request_kernel!` validates the
// requests; invoke both before this one. This file adds the single-pass fold
// of sorted requested offsets, so each produced point equals the recursive
// prefix fold at its request.
//
// Every literal `fn` declaration is kept on one line of the invocation for the
// textual ledger scan.

/// Emit the sorted-position folding kernel for one build mode.
macro_rules! source_coordinate_batch_positions_kernel {
    ($mode:ident) => {
        verified_function! {
            $mode
            /// Fold a sorted batch of requested byte offsets in one pass.
            ///
            /// Requests must be nondecreasing UTF-8 character boundaries in
            /// `0..=source.len()`. A single cursor advances over the source
            /// bytes only as far as the last request, and every produced point
            /// equals the prefix fold at that request's offset. A rejected
            /// request produces no successful prefix.
            #[expect(
                clippy::indexing_slicing,
                reason = "the loop guard and cursor invariant bound every source and request read"
            )]
            #[expect(
                unused_assignments,
                reason = "the verified expansion's proof slot names the pre-step locals that the executable body updates in branches"
            )]
            #[must_use]
            pub(crate) fn sorted_positions(
                source: &str,
                start: SourcePoint,
                offsets: &[usize],
                rules: CoordinateRules,
            ) -> Option<PositionFold>;
            requires(true);
            ensures(result => match result {
                Some(fold) => {
                    &&& !spec_positions_reject(
                        source.spec_bytes(),
                        start.line as int,
                        start.column as int,
                        offsets@,
                        rules.advance,
                        rules.width,
                    )
                    &&& spec_positions_match(
                        fold.points@,
                        source.spec_bytes(),
                        start.line as int,
                        start.column as int,
                        offsets@,
                        rules.advance,
                        rules.width,
                    )
                    &&& fold.bytes_advanced as int == spec_last_offset(offsets@)
                }
                None => spec_positions_reject(
                    source.spec_bytes(),
                    start.line as int,
                    start.column as int,
                    offsets@,
                    rules.advance,
                    rules.width,
                ),
            });
            proof_first {
            }
            before {
                let start_line = start.line;
                let start_column = start.column;
                let advance = rules.advance;
                let width = rules.width;
                if start_line == 0 || start_column == 0 {
                    return None;
                }
                if !offsets_are_sorted_boundaries(source, offsets) {
                    return None;
                }
                let bytes = source.as_bytes();
                let mut points: Vec<SourcePoint> = Vec::with_capacity(offsets.len());
                let mut request_index = 0usize;
                let mut cursor = 0usize;
                let mut line = start_line;
                let mut column = start_column;
                let mut failed = false;
            }
            proof_before {
                assert(bytes@ == source.spec_bytes());
                assert(bytes.len() == bytes@.len());
                assert(spec_sorted_requests(bytes@, offsets@));
                if offsets@.len() > 0 {
                    assert(spec_request_ok(bytes@, offsets@, 0));
                }
                lemma_fold_prefix_zero(bytes@, line as int, column as int, advance, width);
            }
            while (request_index < offsets.len() && !failed)
            invariant(
                request_index <= offsets@.len(),
                cursor <= bytes@.len(),
                points@.len() == request_index,
                line >= 1 && column >= 1,
                bytes@ == source.spec_bytes(),
                bytes.len() == bytes@.len(),
                spec_sorted_requests(bytes@, offsets@),
                spec_fold_prefix(
                    bytes@,
                    cursor as int,
                    start_line as int,
                    start_column as int,
                    advance,
                    width,
                ) == Some((line as int, column as int)),
                forall|i: int| 0 <= i < request_index ==> spec_point_matches(
                    points@[i],
                    bytes@,
                    start_line as int,
                    start_column as int,
                    offsets@[i] as int,
                    advance,
                    width,
                ),
                request_index < offsets@.len() ==> cursor <= offsets@[request_index as int],
                request_index < offsets@.len() ==> offsets@[request_index as int] <= bytes@.len(),
                request_index > 0 ==> offsets@[request_index as int - 1] <= cursor,
                !failed && request_index == offsets@.len() && request_index > 0
                    ==> cursor == offsets@[request_index as int - 1],
                failed ==> exists|i: int| 0 <= i < offsets@.len() && spec_fold_prefix(
                    bytes@,
                    offsets@[i] as int,
                    start_line as int,
                    start_column as int,
                    advance,
                    width,
                ).is_none(),
                offsets@.len() == 0 ==> cursor == 0,
            )
            decreases(
                if failed { 0int } else { 1int },
                offsets@.len() - request_index as int,
                if request_index < offsets@.len() {
                    offsets@[request_index as int] as int - cursor as int
                } else {
                    0int
                },
            ) {
                let position = request_index;
                let target = offsets[position];
                let mut step_byte = 0u8;
                let mut step_prev_cr = false;
                let mut step_next_lf = false;
                let mut step: Option<SourcePoint> = None;
                let mut pushed = false;
                let mut fail_now = false;
                let mut next_line = line;
                let mut next_column = column;
                let mut next_cursor = cursor;
                if cursor < target {
                    record_byte_visit!();
                    step_byte = bytes[cursor];
                    step_prev_cr = cursor > 0 && bytes[cursor - 1] == b'\r';
                    step_next_lf = cursor + 1 < bytes.len() && bytes[cursor + 1] == b'\n';
                    step = advance_coordinate(
                        line,
                        column,
                        ByteContext {
                            byte: step_byte,
                            prev_cr: step_prev_cr,
                            next_lf: step_next_lf,
                        },
                        CoordinateRules { advance, width },
                    );
                    match step {
                        Some(point) => {
                            next_line = point.line;
                            next_column = point.column;
                            next_cursor = cursor + 1;
                        }
                        None => {
                            fail_now = true;
                        }
                    }
                } else {
                    points.push(SourcePoint { line, column });
                    pushed = true;
                }
            }
            proof_loop {
                assert(target == offsets@[position as int]);
                assert(position == request_index as int);
                if pushed {
                    assert(cursor == target);
                    assert(spec_point_matches(
                        points@[position as int],
                        bytes@,
                        start_line as int,
                        start_column as int,
                        offsets@[position as int] as int,
                        advance,
                        width,
                    ));
                    assert forall|i: int| 0 <= i < position as int + 1
                        implies spec_point_matches(
                            points@[i],
                            bytes@,
                            start_line as int,
                            start_column as int,
                            offsets@[i] as int,
                            advance,
                            width,
                        )
                    by {
                        if i < position as int {
                            assert(spec_point_matches(
                                points@[i],
                                bytes@,
                                start_line as int,
                                start_column as int,
                                offsets@[i] as int,
                                advance,
                                width,
                            ));
                        } else {
                            assert(i == position as int);
                            assert(points@[i] == SourcePoint { line, column });
                        }
                    }
                    if position as int + 1 < offsets@.len() {
                        assert(spec_request_ok(bytes@, offsets@, position as int + 1));
                        assert(offsets@[position as int] <= offsets@[position as int + 1]);
                        assert(cursor <= offsets@[position as int + 1]);
                    } else {
                        assert(cursor == offsets@[position as int]);
                    }
                } else if !fail_now {
                    // `step` already holds the result of the advance call.
                    assert(step_byte == bytes@[cursor as int]);
                    assert(step_prev_cr == (cursor > 0 && bytes@[cursor as int - 1] == b'\r'));
                    assert(step_next_lf == (
                        cursor + 1 < bytes.len() && bytes@[cursor as int + 1] == b'\n'
                    ));
                    assert(step matches Some(point) && point.line == next_line
                        && point.column == next_column);
                    lemma_fold_prefix_step(
                        bytes@,
                        cursor as int + 1,
                        start_line as int,
                        start_column as int,
                        advance,
                        width,
                    );
                    assert(spec_fold_prefix(
                        bytes@,
                        cursor as int + 1,
                        start_line as int,
                        start_column as int,
                        advance,
                        width,
                    ) == Some((next_line as int, next_column as int)));
                    if position > 0 {
                        assert(offsets@[position as int - 1] <= cursor + 1);
                    }
                }
                if !pushed {
                    if step.is_none() {
                        assert(column >= 1);
                    assert(step.is_none());
                    assert(spec_next_line(
                        line as int,
                        spec_terminator(step_byte, step_prev_cr, step_next_lf),
                        advance,
                    ) > usize::MAX as int
                        || spec_next_column(
                            column as int,
                            step_byte,
                            spec_terminator(step_byte, step_prev_cr, step_next_lf),
                            advance,
                            width,
                        ) > usize::MAX as int);
                    assert(spec_fold_prefix(
                        bytes@,
                        cursor as int + 1,
                        start_line as int,
                        start_column as int,
                        advance,
                        width,
                    ).is_none());
                    lemma_fold_prefix_none_monotonic(
                        bytes@,
                        cursor as int + 1,
                        offsets@[position as int] as int,
                        start_line as int,
                        start_column as int,
                        advance,
                        width,
                    );
                    assert(spec_fold_prefix(
                        bytes@,
                        offsets@[position as int] as int,
                        start_line as int,
                        start_column as int,
                        advance,
                        width,
                    ).is_none());
                    assert(exists|i: int| 0 <= i < offsets@.len() && spec_fold_prefix(
                        bytes@,
                        offsets@[i] as int,
                        start_line as int,
                        start_column as int,
                        advance,
                        width,
                    ).is_none());
                    }
                }
            }
            loop_step {
                line = next_line;
                column = next_column;
                cursor = next_cursor;
                if fail_now {
                    failed = true;
                }
                if pushed {
                    request_index = position + 1;
                }
            }
            proof_after {
                if failed {
                    assert(spec_positions_reject(
                        bytes@,
                        start_line as int,
                        start_column as int,
                        offsets@,
                        advance,
                        width,
                    ));
                } else {
                    assert(request_index == offsets@.len());
                    assert(spec_positions_match(
                        points@,
                        bytes@,
                        start_line as int,
                        start_column as int,
                        offsets@,
                        advance,
                        width,
                    ));
                    if offsets@.len() == 0 {
                        assert(cursor == 0);
                        assert(spec_last_offset(offsets@) == 0);
                    } else {
                        assert(request_index > 0);
                        assert(cursor == offsets@[request_index as int - 1]);
                        assert(request_index as int - 1 == offsets@.len() - 1);
                        assert(cursor as int == spec_last_offset(offsets@));
                    }
                }
            }
            after {
                if failed {
                    None
                } else {
                    Some(PositionFold { points, bytes_advanced: cursor })
                }
            }
        }
    };
}
