//! Context and lexical boundaries for candidates within dependency text.
//!
//! The borrowed source view keeps keyword ownership, clause termination and
//! citation protection together for both anchor and document scanning.

use super::{
    ByteCursor,
    ClauseSeparator,
    DEPENDENCY_KEYWORD,
    DependencyText,
    is_nonlocal_reference_context,
};

impl DependencyText<'_> {
    /// Return the latest keyword before a candidate when it is boundary-delimited.
    pub(super) fn owning_keyword_before(&self, start: usize) -> Option<usize> {
        let position = self.latest_keyword_before(start)?;
        self.is_keyword_boundary(position, DEPENDENCY_KEYWORD.len())
            .then_some(position)
    }

    /// Return whether the candidate span has standalone anchor boundaries.
    pub(super) fn has_anchor_candidate_boundaries(&self, start: usize, end: usize) -> bool {
        let bytes = self.source.as_bytes();
        bytes
            .get(start)
            .is_some_and(|_| ByteCursor::at(bytes, start).is_anchor_start())
            && ByteCursor::at(bytes, end).is_anchor_end()
    }

    /// Return whether the candidate is immediately preceded by a section sigil.
    pub(super) fn has_section_sigil(&self, start: usize) -> bool {
        self.source
            .get(..start)
            .and_then(|prefix| prefix.chars().next_back())
            .is_some_and(|character| character == '§')
    }

    /// Find the latest dependency keyword before an anchor candidate.
    pub(super) fn latest_keyword_before(&self, start: usize) -> Option<usize> {
        let prefix = self.source.get(..start)?;
        let latest = prefix.rfind(DEPENDENCY_KEYWORD)?;
        if latest == 0 {
            return Some(latest);
        }
        let documents = self.external_reference_ranges();
        prefix
            .rmatch_indices(DEPENDENCY_KEYWORD)
            .find(|(position, _)| !documents.iter().any(|range| range.contains(position)))
            .map(|(position, _)| position)
    }

    /// Find consumed document spans without asking keyword ownership recursively.
    ///
    /// A forward pass retains the last keyword outside each consumed document.
    /// The lexical scanner can then consume internal labels such as `Requires1` or `Requires-1`
    /// before they can replace the clause's owning keyword.
    pub(super) fn external_reference_ranges(&self) -> &[std::ops::Range<usize>] {
        self.documents.get_or_init(|| self.scan_document_ranges())
    }

    /// Collect external spans in source order without consulting the cache.
    fn scan_document_ranges(&self) -> Vec<std::ops::Range<usize>> {
        // An internal label can contain the keyword anywhere in its letters.
        // Only a second occurrence can be inside an owned document.
        if self
            .source
            .match_indices(DEPENDENCY_KEYWORD)
            .nth(1)
            .is_none()
        {
            return Vec::new();
        }
        let mut ranges = Vec::new();
        let mut keyword = None;
        let mut index = 0;
        while index < self.source.len() {
            if self
                .source
                .get(index..)
                .is_some_and(|tail| tail.starts_with(DEPENDENCY_KEYWORD))
                && self.is_keyword_boundary(index, DEPENDENCY_KEYWORD.len())
            {
                keyword = Some(index);
            }
            let document_end =
                keyword.and_then(|owner| self.external_end_after_keyword(owner, index));
            if let Some(end) = document_end {
                ranges.push(index..end);
                index = end;
            } else {
                index += 1;
            }
        }
        ranges
    }

    /// Consume a lexical document only in the current local clause.
    fn external_end_after_keyword(&self, keyword: usize, index: usize) -> Option<usize> {
        let end = match super::super::dependency_external::scan(self.source, index) {
            Ok(Some(reference)) => reference.end,
            Err(error) => error.range.end,
            Ok(None) => return None,
        };
        (!self.has_section_sigil(index)
            && self.clause_separator(keyword + DEPENDENCY_KEYWORD.len(), index)
                == ClauseSeparator::Local)
            .then_some(end)
    }

    /// Return whether a dependency keyword is bounded as a word.
    pub(in crate::roadmap::ops) fn is_keyword_boundary(
        &self,
        position: usize,
        length: usize,
    ) -> bool {
        let bytes = self.source.as_bytes();
        !bytes
            .get(position.wrapping_sub(1))
            .is_some_and(u8::is_ascii_alphanumeric)
            && !bytes
                .get(position + length)
                .is_some_and(u8::is_ascii_alphanumeric)
    }

    /// Classify the text between a keyword and an anchor candidate as a separator.
    pub(super) fn clause_separator(
        &self,
        after_keyword: usize,
        anchor_start: usize,
    ) -> ClauseSeparator {
        let Some(between) = self.source.get(after_keyword..anchor_start) else {
            return ClauseSeparator::NotClause;
        };
        if DependencyText::new(between).has_dependency_clause_terminator() {
            return ClauseSeparator::NotClause;
        }
        if !between.contains(':') && !between.chars().any(char::is_whitespace) {
            return ClauseSeparator::NotClause;
        }
        if is_nonlocal_reference_context(between) {
            ClauseSeparator::Nonlocal
        } else {
            ClauseSeparator::Local
        }
    }

    /// Return whether text contains a dependency-clause terminator.
    pub(super) fn has_dependency_clause_terminator(&self) -> bool {
        self.source.char_indices().any(|(index, character)| {
            character == ';'
                || (character == '.'
                    && !ByteCursor::at(self.source.as_bytes(), index).is_dot_between_digits())
        })
    }

    /// Return whether a position is inside a local dependency clause.
    ///
    /// External references are recognized only in a local clause, matching the
    /// anchor scanner: a section sigil or a non-local cue such as a project
    /// qualifier leaves the document text as prose.
    pub(in crate::roadmap::ops) fn is_dependency_context(&self, start: usize) -> bool {
        !self.has_section_sigil(start)
            && self.owning_keyword_before(start).is_some_and(|keyword| {
                matches!(
                    self.clause_separator(keyword + DEPENDENCY_KEYWORD.len(), start),
                    ClauseSeparator::Local
                )
            })
    }

    /// Find the next anchor-shaped token with leading and trailing boundaries.
    pub(super) fn next_anchor_candidate(&self, start_at: usize) -> Option<(usize, usize)> {
        (start_at..self.source.len()).find_map(|start| {
            super::super::dependency_bytes::anchor_candidate_at(self.source, start)
        })
    }
}
