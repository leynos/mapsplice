//! Interpret project-qualified roadmap prerequisites before export or rewriting.
//!
//! A selector keeps parsed anchors and its validated project alias in the
//! roadmap domain. Export translates it to strings. The dependency scanner
//! uses the same alias rule to leave foreign anchors untouched during a local
//! renumber. Neither operation resolves a project or reads another roadmap.

use super::{RoadmapAnchor, parse_anchor};

/// A project name that can qualify anchors in `Depends on` prose.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ProjectAlias(String);

impl ProjectAlias {
    /// Parse an alias, for example `Tools_1`, rejecting `2-Tools`.
    fn parse(value: &str) -> Option<Self> { Self::is_valid(value).then(|| Self(value.to_owned())) }

    /// Check the shared ASCII alias grammar without allocating a name.
    fn is_valid(value: &str) -> bool {
        let mut characters = value.chars();
        let Some(first) = characters.next() else {
            return false;
        };
        if !first.is_ascii_alphabetic() {
            return false;
        }
        characters.all(is_alias_tail)
    }

    /// Return the source spelling for the JSON export.
    pub(crate) fn into_string(self) -> String { self.0 }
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
    /// A malformed member rejects the whole list. The original prose remains
    /// available to the exporter even when no selector can be extracted.
    pub(crate) fn parse_clause(value: &str) -> Option<Vec<Self>> {
        let text = value.strip_prefix("and ").unwrap_or(value);
        let body = text
            .strip_prefix("Depends on ")
            .or_else(|| text.strip_prefix("depends on "))?;
        let (alias, selectors) = body.split_once(' ')?;
        let project = ProjectAlias::parse(alias)?;
        let normalized = selectors
            .strip_suffix('.')
            .unwrap_or(selectors)
            .replace(", and ", ", ")
            .replace(" and ", ", ");
        normalized
            .split(", ")
            .map(|selector| Self::parse_member(project.clone(), selector))
            .collect()
    }

    /// Parse one member without inventing an endpoint for malformed ranges.
    fn parse_member(project: ProjectAlias, selector: &str) -> Option<Self> {
        let (start, end) = selector
            .split_once(" through ")
            .map_or((selector, None), |(first, last)| (first, Some(last)));
        Some(Self {
            project,
            start: parse_anchor(start).ok()?,
            end: end.map(parse_anchor).transpose().ok()?,
        })
    }
}

/// Recognize a project qualifier before the anchor currently being scanned.
///
/// The scanner supplies the text between `Requires` and a candidate anchor.
/// A numeric token after `depends on` remains local because it is no alias.
pub(crate) fn has_project_qualified_prefix(between: &str) -> bool {
    let mut words = between.split_whitespace();
    while let Some(word) = words.next() {
        if !matches!(word, "depends" | "Depends") {
            continue;
        }
        if words.next() != Some("on") {
            continue;
        }
        if words.next().is_some_and(ProjectAlias::is_valid) {
            return true;
        }
    }
    false
}

/// Exclude references that name another roadmap or documentary provenance.
///
/// RFC and ADR numbers identify documents, while archive work names earlier
/// provenance. They cannot be resolved against this roadmap's task anchors.
pub(crate) fn is_nonlocal_reference_context(between: &str) -> bool {
    if has_project_qualified_prefix(between) {
        return true;
    }
    let mut words = between.split_whitespace().rev();
    if matches!(words.clone().next(), Some("RFC" | "ADR")) {
        return true;
    }
    while let Some(word) = words.next() {
        if word == "work" && words.clone().next() == Some("archive") {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    //! Exercise the grammar and the boundary between local and foreign anchors.

    use super::{
        ExternalSelector,
        ProjectAlias,
        has_project_qualified_prefix,
        is_nonlocal_reference_context,
    };

    #[test]
    fn aliases_have_one_shared_ascii_grammar() {
        for alias in ["OrthoConfig-2", "Tools_1", "Tools"] {
            assert!(ProjectAlias::parse(alias).is_some(), "accepted {alias}");
        }
        for alias in ["2-ortho", "-ortho", "Ortho.2", "", "Équipe"] {
            assert!(ProjectAlias::parse(alias).is_none(), "rejected {alias}");
        }
    }

    #[test]
    fn complete_clauses_keep_order_and_range_endpoints() {
        let selectors =
            ExternalSelector::parse_clause("and depends on Tools_1 2.1, 3.1 through 3.2, and 4.1.")
                .expect("complete list");
        let [first, range, last]: [ExternalSelector; 3] =
            selectors.try_into().expect("three selectors");
        assert_eq!(first.project.into_string(), "Tools_1");
        assert_eq!(first.start.to_string(), "2.1");
        assert_eq!(
            range.end.map(|anchor| anchor.to_string()),
            Some("3.2".to_owned())
        );
        assert_eq!(last.start.to_string(), "4.1");
        let joined = ExternalSelector::parse_clause("Depends on Tools 5.1 and 5.2.")
            .expect("plain and list");
        assert_eq!(joined.len(), 2);
    }

    #[test]
    fn malformed_or_partial_clauses_do_not_export_selectors() {
        for value in [
            "depends on Tools 2.x.",
            "Depends on Tools 2.1 through .",
            "Depends on 2-ortho 2.1.",
            "Tools 2.1.",
            "Depends on Tools 2.1, and 3.x.",
        ] {
            assert!(
                ExternalSelector::parse_clause(value).is_none(),
                "rejected {value}"
            );
        }
    }

    #[test]
    fn only_a_valid_project_name_protects_foreign_anchors() {
        assert!(has_project_qualified_prefix(
            "Requires 2.1 and Depends on Tools_1 "
        ));
        assert!(has_project_qualified_prefix(
            "Requires 2.1 and depends on Tools_1 3.1 through "
        ));
        assert!(!has_project_qualified_prefix(
            "Requires 2.1 and depends on "
        ));
        assert!(!has_project_qualified_prefix(
            "Requires 2.1 and depends on 2.1 "
        ));
    }

    #[test]
    fn document_and_archive_citations_have_no_local_anchor_identity() {
        for context in [
            "Requires 2.1 and RFC ",
            "Requires 2.1 and ADR ",
            "See archive work ",
        ] {
            assert!(is_nonlocal_reference_context(context), "citation {context}");
        }
        assert!(!is_nonlocal_reference_context(
            "Requires 2.1 and depends on 2.1 "
        ));
    }
}
