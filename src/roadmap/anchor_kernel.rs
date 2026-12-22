//! Verifiable anchor parsing, rendering and source-prefix recognition.
//!
//! The parser decides whether a heading, task or sub-task begins with a
//! canonical anchor, and the renderer writes the same anchors back out. Both
//! decisions used to live in `super::anchor` and `super::parse`, where a
//! property test could sample them and a proof could not reach them.
//!
//! This module owns the executable implementation. The bodies are written once
//! in [`anchor_kernel.macro.rs`] and expanded in ordinary Rust here and in the
//! verified form by `verus/anchor_proofs.rs`. The domain owns the kernel and
//! the proof reaches into `src/` for it, so production names no proof path.
//!
//! Recognition reads the original source bytes. A decoded Markdown value can
//! read like an anchor after a backslash escape or a character reference has
//! been resolved, while the source still spells a literal. The kernel therefore
//! takes byte ranges and separators, and the adapter supplies the span of the
//! opening text node.
//!
//! Byte offsets are the unit throughout; no scalar index or display column is
//! accepted or produced.

include!("verified_function.macro.rs");
include!("anchor_kernel_types.macro.rs");
include!("anchor_kernel.macro.rs");

anchor_kernel!(exec);
#[cfg(test)]
mod render_contract {
    //! Witness that the shared renderer prints the same decimal spelling as
    //! the standard library, which is the adapter relation behind the
    //! parse-of-print lemma while the value relation remains sampled rather
    //! than proved.

    use proptest::prelude::*;
    use rstest::rstest;

    use super::render_component;
    use crate::roadmap::parse_anchor;

    /// Render one value through the kernel and return the digit slice.
    fn rendered(value: u32) -> Vec<u8> {
        let mut buffer = [0u8; 10];
        let (start, length) = render_component(value, &mut buffer);
        buffer
            .get(start..start + length)
            .expect("the renderer must return an in-bounds slice")
            .to_vec()
    }

    #[rstest]
    #[case(1)]
    #[case(9)]
    #[case(10)]
    #[case(99)]
    #[case(100)]
    #[case(1_000)]
    #[case(10_000)]
    #[case(100_000)]
    #[case(1_000_000)]
    #[case(10_000_000)]
    #[case(100_000_000)]
    #[case(1_000_000_000)]
    #[case(1_010_101)]
    #[case(4_294_967_295)]
    fn deterministic_rendering_boundaries(#[case] value: u32) {
        let expected = value.to_string();
        let actual = rendered(value);
        assert_eq!(
            actual.as_slice(),
            expected.as_bytes(),
            "digit-count boundary {value} must render as its standard spelling"
        );
    }

    proptest! {
        /// No dotted component may start with `0`.
        ///
        /// This is the property behind the anchor grammar over one to four
        /// components: padding any single component with a leading `0` is
        /// rejected, while the canonical spelling of the same anchor is
        /// accepted.
        #[test]
        fn a_leading_zero_component_is_always_rejected(
            components in prop::collection::vec(1u32..=u32::MAX, 1..=4),
            position in 0usize..4,
        ) {
            let index = position.min(components.len().saturating_sub(1));
            let canonical = components
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(".");
            let padded = components
                .iter()
                .enumerate()
                .map(|(offset, value)| {
                    if offset == index {
                        format!("0{value}")
                    } else {
                        value.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(".");
            prop_assert!(
                parse_anchor(&canonical).is_ok(),
                "canonical {canonical} must parse",
            );
            prop_assert!(
                parse_anchor(&padded).is_err(),
                "leading-zero {padded} must be rejected",
            );
        }

        #[test]
        fn kernel_rendering_matches_the_standard_library(value in 1u32..=u32::MAX) {
            let expected = value.to_string();
            let actual = rendered(value);
            prop_assert_eq!(
                actual.as_slice(),
                expected.as_bytes(),
                "rendered digits must match the standard decimal spelling",
            );
        }
    }
}
