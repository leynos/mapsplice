//! Interpret project-qualified roadmap prerequisites before export or rewriting.
//!
//! A selector keeps parsed anchors and its validated project alias in the
//! roadmap domain. Export translates it to strings. The dependency scanner
//! uses the same alias rule to leave foreign anchors untouched during a local
//! renumber. Neither operation resolves a project or reads another roadmap.

use super::{RoadmapAnchor, parse_anchor};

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

    /// Decide whether this candidate is owned by a foreign or document cue.
    ///
    /// The hyphenated cues cover dotted citations such as `RFC-1.1.3`, whose
    /// document prefix is not a complete document number but whose numeric
    /// suffix must still stay out of local renumbering.
    fn is_nonlocal(self) -> bool {
        if self.has_project_qualified_prefix() {
            return true;
        }
        if matches!(
            self.0.split_whitespace().next_back(),
            Some("RFC" | "ADR" | "RFC-" | "ADR-")
        ) {
            return true;
        }
        self.has_archive_work_prefix()
    }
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
