// The anchor-kernel value types, shared between the product and the proof.
//
// `anchor_kernel!` invokes this macro once per build mode, so the executable
// and the verified expansion declare the same fields and variants. The proof
// reaches the type through the same text the product compiles.
//
// Byte offsets are relative to the range the scan was given, never absolute
// source offsets; the adapter that supplies the range owns the translation.

/// Emit the anchor-kernel types for one build mode.
macro_rules! anchor_kernel_types {
    (exec) => {
        /// Maximum number of components in a roadmap anchor.
        pub(crate) const MAX_ANCHOR_COMPONENTS: usize = 4;

        /// A canonically parsed anchor, in component order.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) struct AnchorParts {
            /// One-based decimal components; unused trailing slots hold zero.
            pub(crate) components: [u32; MAX_ANCHOR_COMPONENTS],
            /// Number of meaningful components, from one to four.
            pub(crate) count: usize,
        }

        impl AnchorParts {
            /// Return the component at `index`, or `None` past the count.
            #[must_use]
            pub(crate) fn component(&self, index: usize) -> Option<u32> {
                self.components.get(index).copied().filter(|_| index < self.count)
            }
        }

        /// Why a byte range is not a canonical anchor.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) enum AnchorError {
            /// The range is empty.
            Empty,
            /// A component contains no digits.
            EmptyComponent,
            /// A component starts with `0`, or a byte is neither digit nor dot.
            NonCanonical,
            /// A component's decimal value does not fit in `u32`.
            Overflow,
            /// More than four components were supplied.
            TooManyComponents,
        }
    };
    (verified) => {
        verus! {
            /// Maximum number of components in a roadmap anchor.
            pub const MAX_ANCHOR_COMPONENTS: usize = 4;

            /// A canonically parsed anchor, in component order.
            #[derive(Clone, Copy, Debug, Eq, PartialEq)]
            pub struct AnchorParts {
                /// One-based decimal components; unused trailing slots hold zero.
                pub components: [u32; MAX_ANCHOR_COMPONENTS],
                /// Number of meaningful components, from one to four.
                pub count: usize,
            }

            /// Why a byte range is not a canonical anchor.
            #[derive(Clone, Copy, Debug, Eq, PartialEq)]
            pub enum AnchorError {
                /// The range is empty.
                Empty,
                /// A component contains no digits.
                EmptyComponent,
                /// A component starts with `0`, or a byte is neither digit nor dot.
                NonCanonical,
                /// A component's decimal value does not fit in `u32`.
                Overflow,
                /// More than four components were supplied.
                TooManyComponents,
            }
        }
    };
}