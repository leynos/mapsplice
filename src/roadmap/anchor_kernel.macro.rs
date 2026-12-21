// The anchor kernel, shared verbatim between the proof and the product.
//
// Everything in this file is emitted by `anchor_kernel!`, once per build mode.
// `src/roadmap/anchor_kernel.rs` invokes the `exec` mode; `verus/anchor_proofs.rs`
// invokes the `verified` mode. The executable bodies are written once, here,
// and the mode token selects whether the ordinary compiler or Verus receives
// them; there is no second implementation to drift.
//
// The kernel owns three decisions the parser makes from source bytes:
//
// - whether a byte range is a canonical anchor (one to four decimal
//   components, only the phase may equal zero, no leading zero, each fitting in `u32`);
// - how to render a component back to the same canonical bytes;
// - where a numbered checklist prefix ends in the original source, after the
//   exact `. ` separator.
//
// The last decision reads source bytes rather than the decoded Markdown value.
// That is what keeps escaped and entity-encoded prefixes ordinary body text.
//
// Every literal `fn` declaration is kept on one line of the invocation. This
// file is scanned textually by `scripts/check-verification-ledger.sh`, and a
// declaration that survives only as `fn $name` would not satisfy a ledger
// claim. The scan is textual only; review connects the claim to the body.

/// Emit the anchor kernel for one build mode.
macro_rules! anchor_kernel {
    ($mode:ident) => {
        anchor_kernel_types!($mode);

        verified_function! {
            $mode
            /// Parse a canonical anchor from the byte range `start..end`.
            ///
            /// Accepts one to four decimal components. Only the phase may be zero.
            /// A component may not start with `0`, and an empty component,
            /// a non-digit byte, a fifth component or a value above
            /// `u32::MAX` is rejected.
            #[expect(
                clippy::indexing_slicing,
                clippy::manual_range_contains,
                clippy::cast_lossless,
                reason = "the loop guard bounds indexing; the verified kernel keeps primitive range and cast spellings that Verus models"
            )]
            #[expect(
                unused_assignments,
                unused_variables,
                reason = "the start of the current component is used by the verified invariant only"
            )]
            #[must_use]
            pub(crate) fn parse_anchor_range(
                value: &str,
                start: usize,
                end: usize,
            ) -> Result<AnchorParts, AnchorError>;
            requires(true);
            ensures(result => match result {
                Ok(parts) => spec_parse_anchor(
                    value.spec_bytes(),
                    start as int,
                    end as int,
                ) == Some(parts_components(parts)),
                Err(_) => spec_parse_anchor(
                    value.spec_bytes(),
                    start as int,
                    end as int,
                ) == None,
            });
            proof_first {
            }
            before {
                let bytes = value.as_bytes();
                if start > end || end > bytes.len() {
                    return Err(AnchorError::Empty);
                }
                let mut components = [0u32; MAX_ANCHOR_COMPONENTS];
                let mut count = 0usize;
                let mut index = start;
                let mut component_start = start;
                let mut digits = 0usize;
                let mut accumulated = 0u32;
                let mut error: Option<AnchorError> = None;
            }
            proof_before {
                assert(bytes@ == value.spec_bytes());
                assert(bytes.len() == bytes@.len());
                assert(end <= bytes.len());
            }
            while (index < end && error.is_none())
            invariant(
                start <= index <= end,
                end <= bytes.len(),
                count <= MAX_ANCHOR_COMPONENTS,
                digits == 0 ==> component_start == index,
                digits > 0 ==> component_start < index,
                digits as int <= index as int - component_start as int,
                digits > 0 ==>
                    forall|position: int|
                        component_start as int <= position < index as int
                        ==> is_digit(bytes@[position]),
                error.is_some() ==> spec_parse_anchor(bytes@, start as int, end as int) == None,
                error.is_none() ==> spec_parse_anchor(bytes@, start as int, end as int)
                    == match spec_remaining(
                        bytes@,
                        start as int,
                        end as int,
                        index as int,
                        count as int,
                        accumulated as int,
                        digits as int,
                    ) {
                        Some(rest) => Some(components_prefix(components, count as int) + rest),
                        None => None,
                    },
            )
            decreases(
                end as int - index as int
                    + (if error.is_none() { 1int } else { 0int })
            ) {
                let byte = bytes[index];
                if digits == 0 {
                    let zero_phase = count == 0 && byte == b'0'
                        && (index + 1 == end || bytes[index + 1] == b'.');
                    if !zero_phase && (byte < b'1' || byte > b'9') {
                        error = Some(AnchorError::NonCanonical);
                    } else {
                        component_start = index;
                        digits = 1;
                        accumulated = (byte - b'0') as u32;
                        index += 1;
                    }
                } else if b'0' <= byte && byte <= b'9' {
                    if let Some(multiplied) = accumulated.checked_mul(10) {
                        if let Some(sum) = multiplied.checked_add((byte - b'0') as u32) {
                            accumulated = sum;
                            digits += 1;
                            index += 1;
                        } else {
                            error = Some(AnchorError::Overflow);
                        }
                    } else {
                        error = Some(AnchorError::Overflow);
                    }
                } else if byte == b'.' {
                    if count == MAX_ANCHOR_COMPONENTS {
                        error = Some(AnchorError::TooManyComponents);
                    } else {
                        components[count] = accumulated;
                        count += 1;
                        digits = 0;
                        component_start = index + 1;
                        accumulated = 0;
                        index += 1;
                    }
                } else {
                    error = Some(AnchorError::NonCanonical);
                }
            }
            proof_loop {
                if error.is_some() {
                    assert(index < bytes.len());
                    reveal_with_fuel(spec_remaining, 2);
                    if digits == 0 {
                        assert(!is_canonical_first_digit(bytes@[index as int]));
                        assert(spec_remaining(
                            bytes@,
                            start as int,
                            end as int,
                            index as int,
                            count as int,
                            accumulated as int,
                            digits as int,
                        ) == None);
                    } else if is_digit(bytes@[index as int]) {
                        assert(accumulated as int * 10 > u32::MAX as int
                            || accumulated as int * 10 + digit_value(bytes@[index as int])
                                > u32::MAX as int);
                        assert(spec_remaining(
                            bytes@,
                            start as int,
                            end as int,
                            index as int,
                            count as int,
                            accumulated as int,
                            digits as int,
                        ) == None);
                    } else if bytes@[index as int] == b'.' {
                        assert(count >= MAX_ANCHOR_COMPONENTS);
                        assert(spec_remaining(
                            bytes@,
                            start as int,
                            end as int,
                            index as int,
                            count as int,
                            accumulated as int,
                            digits as int,
                        ) == None);
                    } else {
                        assert(spec_remaining(
                            bytes@,
                            start as int,
                            end as int,
                            index as int,
                            count as int,
                            accumulated as int,
                            digits as int,
                        ) == None);
                    }
                }
            }
            loop_step {
            }
            proof_after {
            }
            after {
                if let Some(error) = error {
                    return Err(error);
                }
                if digits == 0 {
                    return Err(AnchorError::EmptyComponent);
                }
                if count == MAX_ANCHOR_COMPONENTS {
                    return Err(AnchorError::TooManyComponents);
                }
                components[count] = accumulated;
                count += 1;
                Ok(AnchorParts { components, count })
            }
        }

        verified_function! {
            $mode
            /// Parse a whole canonical anchor.
            ///
            /// This is the total entry point used by [`super::parse_anchor`].
            #[must_use]
            pub(crate) fn parse_anchor_components(
                value: &str,
            ) -> Result<AnchorParts, AnchorError>;
            requires(true);
            ensures(result => true);
            proof_first {
            }
            before {
            }
            proof_before {
            }
            proof_after {
            }
            after { parse_anchor_range(value, 0, value.len()) }
        }

        verified_function! {
            $mode
            /// Write a positive `u32` as ten decimal digits.
            ///
            /// Fills `buffer` from the right and reports the first nonzero
            /// digit's position, so the returned suffix is the canonical
            /// spelling. The value relation is witnessed by
            /// `kernel_rendering_matches_the_standard_library`.
            #[expect(
                clippy::integer_division_remainder_used,
                clippy::indexing_slicing,
                reason = "decimal rendering requires remainder and a guarded index"
            )]
            #[must_use]
            pub(crate) fn render_component(
                value: u32,
                buffer: &mut [u8; 10],
            ) -> (usize, usize);
            requires(value > 0);
            ensures(result => spec_render_bounds(
                final(buffer)@,
                result.0 as int,
                result.1 as int,
            ));
            proof_first {
            }
            before {
                let mut index = 10usize;
                let mut remaining = value;
                let mut start = 0usize;
                *buffer = [b'0'; 10];
            }
            proof_before {
            }
            while (index > 0)
            invariant(
                index <= 10,
                start <= 9,
            )
            decreases(index) {
                index -= 1;
                let digit = remaining % 10;
                buffer[index] = b'0' + digit as u8;
                if digit != 0 {
                    start = index;
                }
                remaining /= 10;
            }
            proof_loop {
            }
            loop_step {
            }
            proof_after {
                assert(index == 0);
            }
            after { (start, 10 - start) }
        }

        verified_function! {
            $mode
            /// Locate and parse a numbered checklist prefix in source bytes.
            ///
            /// Scans `head_start..head_end` for the first `. ` separator whose
            /// preceding bytes are all digits or dots. Returns the parsed
            /// anchor and the offset just past the separator, or `None` when
            /// the range does not begin with a numbered prefix. A prefix that
            /// looks numeric but is not canonical is an error.
            #[expect(
                clippy::indexing_slicing,
                clippy::manual_range_contains,
                reason = "the loop guard keeps index + 1 below head_end; the verified kernel keeps the primitive range spelling"
            )]
            #[must_use]
            pub(crate) fn split_numbered_prefix_source(
                source: &str,
                head_start: usize,
                head_end: usize,
            ) -> Result<Option<(AnchorParts, usize)>, AnchorError>;
            requires(true);
            ensures(result => true);
            proof_first {
            }
            before {
                let bytes = source.as_bytes();
                if head_start > head_end || head_end > bytes.len() {
                    return Ok(None);
                }
                let Some(first) = bytes.get(head_start) else {
                    return Ok(None);
                };
                if *first < b'0' || *first > b'9' {
                    return Ok(None);
                }
                let mut index = head_start;
                let mut saw_dot = false;
            }
            proof_before {
                assert(bytes@ == source.spec_bytes());
                assert(bytes.len() == bytes@.len());
                assert(head_end <= bytes.len());
            }
            while (index < head_end)
            invariant(
                head_start <= index,
                index <= head_end,
                head_end <= bytes.len(),
            )
            decreases(head_end - index) {
                let byte = bytes[index];
                if byte == b'.' && index + 1 < head_end && bytes[index + 1] == b' ' {
                    if index == head_start {
                        return Ok(None);
                    }
                    let parts = parse_anchor_range(source, head_start, index)?;
                    let Some(offset) = index.checked_add(2) else {
                        return Ok(None);
                    };
                    return Ok(Some((parts, offset)));
                }
                if !(b'0' <= byte && byte <= b'9') && byte != b'.' {
                    if !saw_dot || byte == b' ' || byte == b'\\' || byte == b'&' {
                        return Ok(None);
                    }
                    return Err(AnchorError::NonCanonical);
                }
                if byte == b'.' {
                    saw_dot = true;
                }
                index += 1;
            }
            proof_loop {
            }
            loop_step {
            }
            proof_after {
            }
            after {
                if saw_dot {
                    return Err(AnchorError::NonCanonical);
                }
                Ok(None)
            }
        }
    };
}