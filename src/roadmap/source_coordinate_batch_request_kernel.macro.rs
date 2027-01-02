// The sorted-request guard kernel, shared verbatim between proof and product.
//
// `source_coordinate_kernel!` emits the terminator classifier and checked byte
// advance; invoke that macro first. The positions kernel folds the requests
// this guard accepts.
// The guard validates the whole sorted request batch before the folding kernel
// walks it, so a rejected request is never partially folded.
//
// Every literal `fn` declaration is kept on one line of the invocation for the
// textual ledger scan.

/// Emit the sorted-request guard kernel for one build mode.
macro_rules! source_coordinate_batch_request_kernel {
    ($mode:ident) => {
        verified_function! {
            $mode
            /// Return whether every request is a nondecreasing character boundary.
            #[expect(
                clippy::indexing_slicing,
                reason = "the loop guard proves the request index is in bounds"
            )]
            #[must_use]
            pub(crate) fn offsets_are_sorted_boundaries(source: &str, offsets: &[usize]) -> bool;
            requires(true);
            ensures(result => result == spec_sorted_requests(source.spec_bytes(), offsets@));
            proof_first {
            }
            before {
                let bytes = source.as_bytes();
                let mut index = 0usize;
                let mut valid = true;
            }
            proof_before {
                assert(bytes@ == source.spec_bytes());
                assert(bytes.len() == bytes@.len());
            }
            while (index < offsets.len())
            invariant(
                index <= offsets@.len(),
                bytes@ == source.spec_bytes(),
                bytes.len() == bytes@.len(),
                valid ==> forall|i: int| 0 <= i < index as int
                    ==> spec_request_ok(bytes@, offsets@, i),
                !valid ==> exists|i: int| 0 <= i < index as int
                    && !spec_request_ok(bytes@, offsets@, i),
            )
            decreases(offsets.len() - index) {
                let position = index;
                let offset = offsets[position];
                let previous = if position == 0 { 0usize } else { offsets[position - 1] };
                let ok = offset <= bytes.len()
                    && source.is_char_boundary(offset)
                    && (position == 0 || previous <= offset);
                let was_valid = valid;
                valid = was_valid && ok;
                index = position + 1;
            }
            proof_loop {
                assert(offset == offsets@[position as int]);
                assert(position == 0 || previous == offsets@[position as int - 1]);
                assert(valid == (was_valid && spec_request_ok(bytes@, offsets@, position as int)));
                if valid {
                    assert forall|i: int| 0 <= i < index as int
                        implies spec_request_ok(bytes@, offsets@, i)
                    by {
                        if i < position as int {
                            assert(spec_request_ok(bytes@, offsets@, i));
                        } else {
                            assert(i == position as int);
                        }
                    }
                } else if was_valid {
                    assert(!spec_request_ok(bytes@, offsets@, position as int));
                    assert(exists|i: int| 0 <= i < index as int
                        && !spec_request_ok(bytes@, offsets@, i));
                } else {
                    assert(exists|i: int| 0 <= i < position as int
                        && !spec_request_ok(bytes@, offsets@, i));
                    assert(exists|i: int| 0 <= i < index as int
                        && !spec_request_ok(bytes@, offsets@, i));
                }
            }
            loop_step {
            }
            proof_after {
                if valid {
                    assert(spec_sorted_requests(bytes@, offsets@)) by {
                        assert forall|i: int| 0 <= i < offsets@.len()
                            implies spec_request_ok(bytes@, offsets@, i)
                        by {
                            assert(i < index as int);
                        }
                    }
                } else {
                    assert(!spec_sorted_requests(bytes@, offsets@));
                }
            }
            after { valid }
        }
    };
}
