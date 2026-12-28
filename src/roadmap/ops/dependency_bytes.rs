//! Byte-level helpers shared by the dependency-clause scanners.
//!
//! The anchor scanner and the external-reference scanner both walk the same
//! text value one byte at a time. Keeping the primitive reads and the digit and
//! whitespace runs in one place means the two scanners agree on what a
//! separator and a word boundary are, which is what stops an external
//! document number from being read as a roadmap anchor.

/// A position in dependency source bytes used by both lexical scanners.
#[derive(Clone, Copy)]
pub(super) struct ByteCursor<'a> {
    /// Entire source being scanned.
    bytes: &'a [u8],
    /// Byte offset in the source.
    index: usize,
}

impl<'a> ByteCursor<'a> {
    /// Associate a source slice with the offset being inspected.
    pub(super) const fn at(bytes: &'a [u8], index: usize) -> Self { Self { bytes, index } }
    /// Return the byte at `index`, or `None` past the end of the slice.
    pub(super) fn byte_at(self) -> Option<u8> { self.bytes.get(self.index).copied() }

    /// Return whether `needle` begins at `index`.
    pub(super) fn starts_with(self, needle: &[u8]) -> bool {
        self.bytes
            .get(self.index..self.index.saturating_add(needle.len()))
            == Some(needle)
    }

    /// Consume consecutive ASCII digits from `index`.
    pub(super) fn consume_digits(self) -> usize {
        let mut end = self.index;
        while self.bytes.get(end).is_some_and(u8::is_ascii_digit) {
            end = end.saturating_add(1);
        }
        end
    }

    /// Return whether `index` starts a word rather than continuing one.
    ///
    /// Alphanumeric continuation is the only word boundary here, matching the
    /// pre-change anchor scanner. A digit after a hyphen such as `task-2.1.1`
    /// still starts an anchor; document citations are protected by the external
    /// lexer and non-local context instead of by narrowing this boundary.
    pub(super) fn is_word_start(self) -> bool {
        !self
            .bytes
            .get(self.index.wrapping_sub(1))
            .is_some_and(u8::is_ascii_alphanumeric)
    }

    /// Return whether a dot is part of a dotted numeric token.
    pub(super) fn is_dot_between_digits(self) -> bool {
        self.bytes
            .get(self.index.wrapping_sub(1))
            .is_some_and(u8::is_ascii_digit)
            && self
                .bytes
                .get(self.index + 1)
                .is_some_and(u8::is_ascii_digit)
    }

    /// Return whether an anchor candidate ends before another alphanumeric byte.
    pub(super) fn is_anchor_end(self) -> bool {
        !self
            .bytes
            .get(self.index)
            .is_some_and(u8::is_ascii_alphanumeric)
    }

    /// Return whether a byte can start an anchor candidate.
    pub(super) fn is_anchor_start(self) -> bool {
        self.byte_at().is_some_and(|byte| byte.is_ascii_digit()) && self.is_word_start()
    }

    /// Consume a dotted numeric anchor candidate from its starting byte.
    pub(super) fn consume_anchor(self) -> usize {
        let mut end = self.consume_digits();
        while Self::at(self.bytes, end).is_dotted_continuation() {
            end = Self::at(self.bytes, end + 1).consume_digits();
        }
        end
    }

    /// Return whether a dot is followed by another digit segment.
    pub(super) fn is_dotted_continuation(self) -> bool {
        matches!(
            (self.bytes.get(self.index), self.bytes.get(self.index + 1)),
            (Some(b'.'), Some(next)) if next.is_ascii_digit()
        )
    }
}

/// Return an anchor candidate that starts exactly at `start`.
pub(super) fn anchor_candidate_at(value: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = value.as_bytes();
    let cursor = ByteCursor::at(bytes, start);
    if !cursor.is_anchor_start() {
        return None;
    }
    let end = cursor.consume_anchor();
    ByteCursor::at(bytes, end)
        .is_anchor_end()
        .then_some((start, end))
}
