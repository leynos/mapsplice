// The source-coordinate value types, shared between the product and the proof.
//
// `source_coordinate_kernel!` invokes this macro once per build mode, so the
// executable and the verified expansion declare the same fields and variants.
// The proof reaches the types through the same text the product compiles.
//
// A `SourcePoint` is a one-based line and column; `PositionFold` carries the
// points for a batch of requested byte offsets and the number of bytes the
// cursor actually advanced across, which lets a caller prove it stopped at the
// final request instead of rescanning.

/// Emit the source-coordinate types for one build mode.
macro_rules! source_coordinate_types {
    (exec) => {
        /// The physical role of one source byte in line terminations.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) enum Terminator {
            /// An ordinary byte that neither starts nor ends a line ending.
            Content,
            /// A carriage return not followed by a line feed.
            LoneCr,
            /// A line feed not preceded by a carriage return.
            LoneLf,
            /// The carriage return of a CRLF pair; the line has not ended yet.
            CrLfLead,
            /// The line feed of a CRLF pair; the line ends here.
            CrLfTail,
        }

        /// The byte at which a caller advances to the next line.
        ///
        /// The choice is an observation convention, not a physical property:
        /// `markdown::Location` advances at the LF of a CRLF pair, while the
        /// legacy dependency locator advances at the CR.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) enum LineAdvance {
            /// Advance the line at the LF, so the CR stays on the prior line.
            AtLf,
            /// Advance the line at the CR, suppressing the following LF.
            AtCr,
        }

        /// How a tab byte changes a one-based column.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) enum ColumnWidth {
            /// Count every byte singly; tab bytes count as one column.
            Bytes,
            /// Expand a tab to the next four-column stop.
            TabStops,
        }

        /// Conventions for folding source bytes into coordinates.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) struct CoordinateRules {
            /// The byte at which a CRLF pair advances the line.
            pub(crate) advance: LineAdvance,
            /// How a tab byte changes the column.
            pub(crate) width: ColumnWidth,
        }

        /// One source byte with its adjacent-byte line-ending context.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) struct ByteContext {
            /// The byte at the cursor.
            pub(crate) byte: u8,
            /// Whether the previous byte is a carriage return.
            pub(crate) prev_cr: bool,
            /// Whether the next byte is a line feed.
            pub(crate) next_lf: bool,
        }

        /// A one-based source position.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub(crate) struct SourcePoint {
            /// One-based source line.
            pub(crate) line: usize,
            /// One-based source column.
            pub(crate) column: usize,
        }

        /// Coordinates for a sorted batch of requested byte offsets.
        #[derive(Debug, Eq, PartialEq)]
        pub(crate) struct PositionFold {
            /// One coordinate for each request, in request order.
            pub(crate) points: Vec<SourcePoint>,
            /// The byte offset the shared cursor reached.
            pub(crate) bytes_advanced: usize,
        }
    };
    (verified) => {
        verus! {
            /// The physical role of one source byte in line terminations.
            #[derive(Clone, Copy, Debug, Eq, PartialEq)]
            pub enum Terminator {
                /// An ordinary byte that neither starts nor ends a line ending.
                Content,
                /// A carriage return not followed by a line feed.
                LoneCr,
                /// A line feed not preceded by a carriage return.
                LoneLf,
                /// The carriage return of a CRLF pair; the line has not ended yet.
                CrLfLead,
                /// The line feed of a CRLF pair; the line ends here.
                CrLfTail,
            }

            /// The byte at which a caller advances to the next line.
            ///
            /// The choice is an observation convention, not a physical property:
            /// `markdown::Location` advances at the LF of a CRLF pair, while the
            /// legacy dependency locator advances at the CR.
            #[derive(Clone, Copy, Debug, Eq, PartialEq)]
            pub enum LineAdvance {
                /// Advance the line at the LF, so the CR stays on the prior line.
                AtLf,
                /// Advance the line at the CR, suppressing the following LF.
                AtCr,
            }

            /// How a tab byte changes a one-based column.
            #[derive(Clone, Copy, Debug, Eq, PartialEq)]
            pub enum ColumnWidth {
                /// Count every byte singly; tab bytes count as one column.
                Bytes,
                /// Expand a tab to the next four-column stop.
                TabStops,
            }

            /// Conventions for folding source bytes into coordinates.
            pub struct CoordinateRules {
                /// The byte at which a CRLF pair advances the line.
                pub advance: LineAdvance,
                /// How a tab byte changes the column.
                pub width: ColumnWidth,
            }

            /// One source byte with its adjacent-byte line-ending context.
            pub struct ByteContext {
                /// The byte at the cursor.
                pub byte: u8,
                /// Whether the previous byte is a carriage return.
                pub prev_cr: bool,
                /// Whether the next byte is a line feed.
                pub next_lf: bool,
            }

            /// A one-based source position.
            #[derive(Clone, Copy, Debug, Eq, PartialEq)]
            pub struct SourcePoint {
                /// One-based source line.
                pub line: usize,
                /// One-based source column.
                pub column: usize,
            }

            /// Coordinates for a sorted batch of requested byte offsets.
            #[derive(Debug, Eq, PartialEq)]
            pub struct PositionFold {
                /// One coordinate for each request, in request order.
                pub points: Vec<SourcePoint>,
                /// The byte offset the shared cursor reached.
                pub bytes_advanced: usize,
            }
        }
    };
}
