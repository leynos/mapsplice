// Anchor-kernel specifications and lemmas.
//
// This file is included at the crate root by `verus/lib.rs`. The executable
// body remains domain-owned in `src/roadmap/anchor_kernel.macro.rs`; only the
// proof-side definitions and the verified expansion live here.
//
// The parser half of LEM-ANCHOR-PARSE-PRINT is proved here: an accepted byte
// range is one to four canonical decimal components with an optional zero phase. The print half —
// that the production rendering parses back to the same components and level —
// remains open because the renderer's decimal-value relation is only witnessed
// by the property and boundary tests. The specification `spec_remaining` is
// recursive over bytes and parallels the executable condition rather than
// serving as an independently stated declarative grammar.

use vstd::{
    prelude::*,
    arithmetic::div_mod::lemma_fundamental_div_mod_converse_div,
    arithmetic::mul::{
        lemma_mul_is_associative,
        lemma_mul_is_commutative,
        lemma_mul_is_distributive_add,
    },
};

verus! {

// ---------------------------------------------------------------------------
// Decimal digits
// ---------------------------------------------------------------------------

/// True when `byte` is an ASCII decimal digit.
pub open spec fn is_digit(byte: u8) -> bool { b'0' <= byte && byte <= b'9' }

/// True when `byte` may start a canonical positive component.
///
/// The parser handles a single zero in the phase position separately.
pub open spec fn is_canonical_first_digit(byte: u8) -> bool { b'1' <= byte && byte <= b'9' }

/// The value of one decimal digit.
pub open spec fn digit_value(byte: u8) -> int { byte as int - b'0' as int }

/// The canonical decimal digit for a value in `0..=9`.
pub open spec fn digit_byte(value: int) -> u8 {
    if value == 0 { b'0' }
    else if value == 1 { b'1' }
    else if value == 2 { b'2' }
    else if value == 3 { b'3' }
    else if value == 4 { b'4' }
    else if value == 5 { b'5' }
    else if value == 6 { b'6' }
    else if value == 7 { b'7' }
    else if value == 8 { b'8' }
    else { b'9' }
}

/// Ten to the power of `exponent`.
pub open spec fn pow10(exponent: nat) -> int
    decreases exponent
{
    if exponent == 0 { 1 } else { 10 * pow10((exponent - 1) as nat) }
}

/// The value of a most-significant-first digit sequence.
pub open spec fn component_value(digits: Seq<u8>) -> int
    decreases digits.len()
{
    if digits.len() == 0 {
        0
    } else {
        component_value(digits.subrange(0, digits.len() - 1)) * 10
            + digit_value(digits[digits.len() - 1])
    }
}

/// The canonical decimal spelling of a positive value.
pub open spec fn spec_digits(value: int) -> Seq<u8>
    decreases value
{
    if value < 10 {
        seq![digit_byte(value)]
    } else {
        spec_digits(value / 10) + seq![digit_byte(value % 10)]
    }
}

// ---------------------------------------------------------------------------
// Anchor grammar
// ---------------------------------------------------------------------------

/// The parse of the remainder of `bytes[start..end]` from a partial state.
///
/// `digits` counts digits consumed in the current component, and `accumulated`
/// is their value. The function returns every component from this state on, or
/// `None` when the bytes leave the grammar. It mirrors the grammar rather than
/// the loop: components are separated by single dots, each starts with a
/// nonzero digit except for phase zero. At most four are accepted.
pub open spec fn spec_remaining(
    bytes: Seq<u8>,
    start: int,
    end: int,
    index: int,
    count: int,
    accumulated: int,
    digits: int,
) -> Option<Seq<u32>>
    decreases end - index
{
    if index >= end {
        if digits == 0 {
            None
        } else if count >= 4 {
            None
        } else if accumulated > u32::MAX as int {
            None
        } else {
            Some(seq![accumulated as u32])
        }
    } else {
        let byte = bytes[index];
        if digits == 0 {
            let zero_phase = count == 0 && byte == b'0'
                && (index + 1 == end || bytes[index + 1] == b'.');
            if !zero_phase && !is_canonical_first_digit(byte) {
                None
            } else {
                spec_remaining(bytes, start, end, index + 1, count, digit_value(byte), 1)
            }
        } else if is_digit(byte) {
            let next = accumulated * 10 + digit_value(byte);
            if next > u32::MAX as int {
                None
            } else {
                spec_remaining(bytes, start, end, index + 1, count, next, digits + 1)
            }
        } else if byte == b'.' {
            if count >= 4 {
                None
            } else {
                match spec_remaining(bytes, start, end, index + 1, count + 1, 0, 0) {
                    Some(rest) => Some(seq![accumulated as u32] + rest),
                    None => None,
                }
            }
        } else {
            None
        }
    }
}

/// The grammar result for a whole byte range.
pub open spec fn spec_parse_anchor(bytes: Seq<u8>, start: int, end: int) -> Option<Seq<u32>> {
    if start < 0 || end > bytes.len() || start > end {
        None
    } else {
        spec_remaining(bytes, start, end, start, 0, 0, 0)
    }
}











/// Structural bounds proved for the production decimal renderer.
pub open spec fn spec_render_bounds(_buffer: Seq<u8>, start: int, length: int) -> bool {
    &&& 1 <= length <= 10
    &&& start + length == 10
}

/// The postcondition of a canonical decimal rendering.
pub open spec fn spec_render_ok(
    buffer: Seq<u8>,
    start: int,
    length: int,
    value: u32,
) -> bool {
    &&& 1 <= length <= 10
    &&& start + length == 10
    &&& (forall|position: int|
        0 <= position < 10 && start <= position ==> is_digit(buffer[position]))
    &&& buffer[start] != b'0'
    &&& component_value(buffer.subrange(start, 10)) == value as int
}

/// The parsed components of an `AnchorParts`, as a sequence.
pub open spec fn parts_components(parts: AnchorParts) -> Seq<u32> {
    parts.components@.subrange(0, parts.count as int)
}

/// The completed prefix of the component array.
pub open spec fn components_prefix(
    components: [u32; MAX_ANCHOR_COMPONENTS],
    count: int,
) -> Seq<u32> {
    components@.subrange(0, count)
}




/// A value below its positive divisor has quotient zero.
pub proof fn lemma_div_of_less(value: int, divisor: int)
    requires
        0 <= value < divisor,
        divisor > 0,
    ensures
        value / divisor == 0,
{
    lemma_fundamental_div_mod_converse_div(value, divisor, 0, value);
}

/// Every power of ten is positive.
pub proof fn lemma_pow10_positive(exponent: nat)
    ensures pow10(exponent) > 0
    decreases exponent
{
    if exponent > 0 {
        reveal_with_fuel(pow10, 2);
        lemma_pow10_positive((exponent - 1) as nat);
    }
}







// ---------------------------------------------------------------------------
// Decimal lemmas
// ---------------------------------------------------------------------------

/// A digit round-trips through its canonical byte.
pub proof fn lemma_digit_roundtrip(value: int)
    requires 0 <= value < 10
    ensures digit_value(digit_byte(value)) == value
{
    if value == 0 { assert(digit_byte(0) == b'0'); }
    else if value == 1 { assert(digit_byte(1) == b'1'); }
    else if value == 2 { assert(digit_byte(2) == b'2'); }
    else if value == 3 { assert(digit_byte(3) == b'3'); }
    else if value == 4 { assert(digit_byte(4) == b'4'); }
    else if value == 5 { assert(digit_byte(5) == b'5'); }
    else if value == 6 { assert(digit_byte(6) == b'6'); }
    else if value == 7 { assert(digit_byte(7) == b'7'); }
    else if value == 8 { assert(digit_byte(8) == b'8'); }
    else { assert(value == 9); assert(digit_byte(9) == b'9'); }
}

/// A one-digit sequence has the value of that digit.
pub proof fn lemma_singleton_value(byte: u8)
    ensures component_value(seq![byte]) == digit_value(byte)
{
    reveal_with_fuel(component_value, 2);
    assert(seq![byte].subrange(0, 0) =~= Seq::<u8>::empty());
}

/// Appending digits shifts the existing value by the new digit count.
pub proof fn lemma_component_value_append(left: Seq<u8>, right: Seq<u8>)
    ensures
        component_value(left + right) == component_value(left) * pow10(right.len() as nat)
            + component_value(right)
    decreases right.len()
{
    if right.len() == 0 {
        assert(pow10(0) == 1);
    } else {
        let prefix = right.subrange(0, right.len() - 1);
        let last = right[right.len() - 1];
        lemma_component_value_append(left, prefix);
        reveal_with_fuel(component_value, 2);
        assert(right =~= prefix + seq![last]);
        assert((left + right).subrange(0, (left + right).len() - 1) =~= left + prefix);
        assert((left + right)[(left + right).len() - 1] == last);
        assert(component_value(right) == component_value(prefix) * 10 + digit_value(last));
        assert(component_value(left + right) == component_value(left + prefix) * 10 + digit_value(last));
        lemma_append_arithmetic(
            component_value(left),
            component_value(prefix),
            pow10(prefix.len() as nat),
            pow10(right.len() as nat),
            digit_value(last),
        );
        assert(component_value(left + right) == component_value(left) * pow10(right.len() as nat)
            + (component_value(prefix) * 10 + digit_value(last)));
    }
}

/// The arithmetic identity that connects the two component-value spellings.
pub proof fn lemma_append_arithmetic(p: int, q: int, f: int, g: int, d: int)
    requires g == 10 * f
    ensures (p * f + q) * 10 + d == p * g + (q * 10 + d)
{
    lemma_mul_is_distributive_add(p * f, q, 10);
    lemma_mul_is_associative(p, f, 10);
    lemma_mul_is_commutative(f, 10);
    lemma_mul_is_commutative(10, f);
}

/// The canonical digits of a positive value evaluate back to that value.
pub proof fn lemma_digits_value(value: int)
    requires value > 0
    ensures component_value(spec_digits(value)) == value
    decreases value
{
    if value < 10 {
        reveal_with_fuel(component_value, 2);
        assert(spec_digits(value) =~= seq![digit_byte(value)]);
        lemma_singleton_value(digit_byte(value));
        lemma_digit_roundtrip(value);
    } else {
        lemma_digits_value(value / 10);
        let last = seq![digit_byte(value % 10)];
        assert(spec_digits(value) =~= spec_digits(value / 10) + last);
        lemma_component_value_append(spec_digits(value / 10), last);
        reveal_with_fuel(pow10, 2);
        assert(pow10(1) == 10);
        lemma_singleton_value(digit_byte(value % 10));
        lemma_digit_roundtrip(value % 10);
        assert(component_value(spec_digits(value)) == component_value(spec_digits(value / 10))
            * pow10(1) + component_value(last));
        assert(component_value(spec_digits(value / 10)) == value / 10);
        assert(component_value(last) == value % 10);
        assert((value / 10) * 10 + value % 10 == value) by (nonlinear_arith);
    }
}

} // verus!

anchor_kernel!(verified);