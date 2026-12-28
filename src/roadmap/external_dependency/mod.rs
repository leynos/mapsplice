//! Interpret project-qualified roadmap prerequisites before export or rewriting.
//!
//! A selector keeps parsed anchors and its validated project alias in the
//! roadmap domain. Export translates it to strings. The dependency scanner
//! uses the same alias rule to leave foreign anchors untouched during a local
//! renumber. Neither operation resolves a project or reads another roadmap.

use super::{RoadmapAnchor, parse_anchor};

mod project_context;
pub(crate) use project_context::is_project_alias_at;

/// Why a project-qualified dependency clause cannot be exported.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub(crate) enum ExternalClauseError {
    /// The apparent project name does not satisfy the alias grammar.
    #[error("invalid project alias `{0}`")]
    InvalidAlias(String),
    /// One member of a project-qualified selector list is malformed.
    #[error("invalid selector `{0}`")]
    InvalidSelector(String),
}

/// A project name that can qualify anchors in `Depends on` prose.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ProjectAlias(String);

impl ProjectAlias {
    /// Parse an alias, for example `Tools_1`, rejecting `2-Tools`.
    fn parse(value: &str) -> Option<Self> {
        AliasInput(value).is_valid().then(|| Self(value.to_owned()))
    }

    /// Return the source spelling for the JSON export.
    pub(crate) fn into_string(self) -> String { self.0 }
}

/// Validate a candidate alias without allocating an owned project name.
#[derive(Clone, Copy)]
struct AliasInput<'a>(&'a str);

impl AliasInput<'_> {
    /// Check the shared ASCII alias grammar without allocating a name.
    fn is_valid(self) -> bool {
        let mut characters = self.0.chars();
        let Some(first) = characters.next() else {
            return false;
        };
        if !first.is_ascii_alphabetic() {
            return false;
        }
        characters.all(is_alias_tail)
    }
}

/// Keep alias punctuation narrower than ordinary prose to avoid false matches.
const fn is_alias_tail(character: char) -> bool {
    matches!(character, 'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_')
}

/// A single foreign anchor or an inclusive range in another roadmap.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ExternalSelector {
    /// Validated project name from the task's direct prose.
    pub(crate) project: ProjectAlias,
    /// Single anchor or inclusive first anchor.
    pub(crate) start: RoadmapAnchor,
    /// Inclusive range end when present.
    pub(crate) end: Option<RoadmapAnchor>,
}

impl ExternalSelector {
    /// Parse a complete clause, for example `Depends on Tools 2.1 through 2.3.`.
    ///
    /// Ordinary prose is `Ok(None)`; a malformed qualified list is an error.
    pub(crate) fn parse_clause(value: &str) -> Result<Option<Vec<Self>>, ExternalClauseError> {
        let text = value.strip_prefix("and ").unwrap_or(value);
        let Some(raw_body) = text
            .strip_prefix("Depends on ")
            .or_else(|| text.strip_prefix("depends on "))
        else {
            return Ok(None);
        };
        let body = raw_body.trim_start();
        let Some(alias) = body.split_whitespace().next() else {
            return Ok(None);
        };
        let selectors = body.get(alias.len()..).unwrap_or_default().trim_start();
        if !selectors
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_digit())
        {
            return Ok(None);
        }
        // A numeric token immediately after `Depends on` is a local anchor,
        // not a project name. It belongs to the ordinary Requires scanner.
        if parse_anchor(alias.trim_end_matches('.')).is_ok() {
            return Ok(None);
        }
        let project = ProjectAlias::parse(alias)
            .ok_or_else(|| ExternalClauseError::InvalidAlias(alias.to_owned()))?;
        // A full stop followed by whitespace starts another sentence. Keep
        // its prose in the exported entry instead of parsing it as a member.
        let selector_list = selectors
            .match_indices('.')
            .find_map(|(index, _)| {
                let tail = selectors.get(index + 1..)?;
                if tail.starts_with(char::is_whitespace) {
                    selectors.get(..=index)
                } else {
                    None
                }
            })
            .unwrap_or(selectors);
        let normalized = selector_list
            .strip_suffix('.')
            .unwrap_or(selector_list)
            .replace(", and ", ", ")
            .replace(" and ", ", ");
        let parsed = normalized
            .split(", ")
            .map(|selector| Self::parse_member(project.clone(), selector))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(parsed))
    }

    /// Parse one member without inventing an endpoint for malformed ranges.
    fn parse_member(project: ProjectAlias, selector: &str) -> Result<Self, ExternalClauseError> {
        let (start, end) = selector
            .split_once(" through ")
            .map_or((selector, None), |(first, last)| (first, Some(last)));
        let malformed = || ExternalClauseError::InvalidSelector(selector.to_owned());
        Ok(Self {
            project,
            start: parse_anchor(start).map_err(|_| malformed())?,
            end: end.map(parse_anchor).transpose().map_err(|_| malformed())?,
        })
    }
}

/// The scanner's bounded view before the candidate anchor.
///
/// Only selector-list syntax after an archive or project cue protects the
/// candidate. Other prose marks the end of that non-local span.
#[derive(Clone, Copy)]
struct ReferenceContext<'a>(&'a str);

impl ReferenceContext<'_> {
    /// Find a valid project cue whose selector list reaches this candidate.
    fn has_project_qualified_prefix(self) -> bool {
        ["depends on ", "Depends on "]
            .into_iter()
            .flat_map(|phrase| {
                self.0
                    .match_indices(phrase)
                    .map(move |(position, _)| (position, phrase.len()))
            })
            .any(|(position, phrase_length)| {
                self.is_qualified_selector_start(position, phrase_length)
            })
    }

    /// Check the alias and intervening selector syntax for one project cue.
    fn is_qualified_selector_start(self, position: usize, phrase_length: usize) -> bool {
        if !self.is_phrase_start(position) {
            return false;
        }
        let context = self
            .0
            .get(position + phrase_length..)
            .unwrap_or_default()
            .trim_start();
        let Some(alias) = context.split_whitespace().next() else {
            return false;
        };
        let tail = context.get(alias.len()..).unwrap_or_default();
        AliasInput(alias).is_valid() && ReferenceContext(tail).is_selector_list_prefix()
    }

    /// Keep a qualifier from matching inside a longer prose word.
    fn is_phrase_start(self, position: usize) -> bool {
        self.0
            .get(..position)
            .and_then(|prefix| prefix.chars().next_back())
            .is_none_or(|character| !character.is_alphanumeric())
    }

    /// Accept only selector-list syntax between a qualifier and its next anchor.
    fn is_selector_list_prefix(self) -> bool {
        self.0.split_whitespace().all(|word| {
            let number = word.trim_end_matches(',');
            matches!(word, "and" | "through" | ",") || parse_anchor(number).is_ok()
        })
    }

    /// Protect archive-citation numbers, but not later prose.
    fn has_archive_work_prefix(self) -> bool {
        self.0.match_indices("archive work ").any(|(position, _)| {
            if !self.is_phrase_start(position) {
                return false;
            }
            let tail = self
                .0
                .get(position + "archive work ".len()..)
                .unwrap_or_default();
            ReferenceContext(tail).is_selector_list_prefix()
        })
    }

    /// Protect a dotted internal reference whose suffix looks like an anchor.
    ///
    /// A document reference followed by an incomplete internal-reference prefix
    /// such as `G-` owns the digits after that hyphen, so `RFC-0002 G-2.1.1`
    /// stays documentary prose instead of yielding a local `2.1.1` anchor.
    /// Whitespace and commas separate reference-list tokens, matching the
    /// external lexer even in compact forms such as `RFC-0002 G1,G-2.1.1`, and
    /// punctuation around a token is ignored just as the lexer's word boundary
    /// ignores it, so `(RFC-0002 G-2.1.1)` is protected too. Ordinary
    /// hyphenated text such as `task-2.1.1` has no preceding document reference
    /// and is left to the base anchor scanner.
    fn has_document_reference_prefix(self) -> bool {
        // The candidate begins immediately after this context. A separator
        // after the hyphen ends the incomplete reference instead of owning
        // the candidate's digits.
        if !self.0.ends_with('-') {
            return false;
        }
        let mut words: Vec<ContextToken<'_>> = self
            .0
            .split_whitespace()
            .flat_map(|word| word.split_inclusive(','))
            .map(ContextToken::normalized)
            .filter(|word| !word.0.is_empty())
            .collect();
        words.pop().is_some_and(ContextToken::is_reference_prefix)
            && has_document_before_references(&mut words)
    }

    /// Decide whether this candidate is owned by a foreign or document cue.
    ///
    /// The hyphenated cues cover dotted citations such as `RFC-1.1.3`, whose
    /// document prefix is not a complete document number but whose numeric
    /// suffix must still stay out of local renumbering. Punctuation around
    /// the cue, such as the opening parenthesis in `(RFC-2.1.1)`, does not
    /// remove its documentary meaning.
    fn is_nonlocal(self) -> bool {
        if self.has_project_qualified_prefix() {
            return true;
        }
        if self.has_direct_document_cue() {
            return true;
        }
        if self.has_document_reference_prefix() {
            return true;
        }
        self.has_archive_work_prefix()
    }

    /// Return whether the context ends with a direct document-type cue.
    ///
    /// Leading punctuation is allowed, as in `(RFC 2.1.1)`, but trailing
    /// punctuation is not: `RFC,` ends the document type, so the number after
    /// it is an ordinary anchor. A hyphen attached to the candidate accepts
    /// both the `RFC-` and spaced `RFC -` spellings; a whitespace-separated
    /// hyphen such as `RFC - 2.1.1` is malformed and does not create a cue.
    fn has_direct_document_cue(self) -> bool {
        if let Some(before_hyphen) = self.0.strip_suffix('-') {
            return before_hyphen
                .split_whitespace()
                .next_back()
                .map(ContextToken::leading_punctuation_removed)
                .is_some_and(ContextToken::is_document_type);
        }
        self.0
            .split_whitespace()
            .next_back()
            .map(ContextToken::leading_punctuation_removed)
            .is_some_and(ContextToken::is_document_type)
    }
}

/// A borrowed citation token with its own normalization and lexical grammar.
#[derive(Clone, Copy)]
struct ContextToken<'a>(&'a str);

impl<'a> ContextToken<'a> {
    /// Strip punctuation around a context token without losing a hyphen that
    /// belongs to a spaced number or an incomplete internal-reference prefix.
    fn normalized(token: &'a str) -> Self {
        // A spaced document type must be followed directly by whitespace.
        // Preserve punctuation after the type, but allow commas between refs.
        if !token.bytes().any(|byte| byte.is_ascii_alphanumeric()) {
            return Self(token.trim_matches(','));
        }
        let leading = Self::leading_punctuation_removed(token);
        let clean = Self(
            leading
                .0
                .trim_end_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-'),
        );
        if clean.is_document_type() {
            leading
        } else {
            clean
        }
    }

    /// Strip opening punctuation from a token that directly precedes a candidate.
    fn leading_punctuation_removed(token: &'a str) -> Self {
        Self(token.trim_start_matches(|character: char| !character.is_ascii_alphanumeric()))
    }

    /// Return whether `token` names an RFC or ADR document type.
    fn is_document_type(self) -> bool { matches!(self.0, "RFC" | "ADR") }

    /// Return whether `token` is a letters-then-hyphen prefix such as `G-`.
    fn is_reference_prefix(self) -> bool {
        let Some(letters) = self.0.strip_suffix('-') else {
            return false;
        };
        !letters.is_empty() && letters.bytes().all(|byte| byte.is_ascii_alphabetic())
    }

    /// Return whether `token` is empty or the connective `and`.
    fn is_reference_list_filler(self) -> bool { matches!(self.0, "" | "and") }

    /// Return whether `token` is a hyphenated document reference such as `RFC-0002`.
    fn is_document_token(self) -> bool {
        ["RFC-", "ADR-"].into_iter().any(|prefix| {
            self.0
                .strip_prefix(prefix)
                .is_some_and(|number| Self(number).is_ascii_digits())
        })
    }

    /// Check whether this numeric token follows a separated document type.
    fn is_spaced_document_tail(self, words: &[Self]) -> bool {
        Self(self.0.strip_prefix('-').unwrap_or(self.0)).is_ascii_digits()
            && words.last().is_some_and(|kind| kind.is_document_type())
    }

    /// Return whether `token` is a complete or dotted internal reference such as `G1`,
    /// `G-2`, or `G-2.1`.
    fn is_internal_reference_token(self) -> bool {
        let letters = self.0.bytes().take_while(u8::is_ascii_alphabetic).count();
        if letters == 0 {
            return false;
        }
        let tail = self.0.get(letters..).unwrap_or_default();
        let digits = tail.strip_prefix('-').unwrap_or(tail);
        Self(digits).is_dotted_digits()
    }

    /// Return whether `value` is one or more dot-separated ASCII digit runs.
    fn is_dotted_digits(self) -> bool {
        !self.0.is_empty()
            && self
                .0
                .split('.')
                .all(|number| Self(number).is_ascii_digits())
    }

    /// Return whether `value` is a non-empty run of ASCII digits.
    fn is_ascii_digits(self) -> bool {
        !self.0.is_empty() && self.0.bytes().all(|byte| byte.is_ascii_digit())
    }
}

/// Walk a reference list backwards until its document or a prose boundary.
fn has_document_before_references(words: &mut Vec<ContextToken<'_>>) -> bool {
    while let Some(word) = words.pop() {
        if word.is_document_token() || word.is_spaced_document_tail(words) {
            return true;
        }
        if !word.is_reference_list_filler() && !word.is_internal_reference_token() {
            return false;
        }
    }
    false
}

/// Exclude references that name another roadmap or documentary provenance.
///
/// RFC and ADR numbers identify documents, while archive work names earlier
/// provenance. They cannot be resolved against this roadmap's task anchors.
pub(crate) fn is_nonlocal_reference_context(between: &str) -> bool {
    ReferenceContext(between).is_nonlocal()
}

#[cfg(test)]
mod properties;

#[cfg(test)]
mod tests;
