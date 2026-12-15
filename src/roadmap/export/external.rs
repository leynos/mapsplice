//! Project-qualified task prerequisites in task-owned prose.

use super::schema::{ExportEntry, ExternalRequirement};
use crate::roadmap::parse_anchor;

/// Check project aliases, for example `OrthoConfig-2` is valid and `2-ortho` is not.
fn is_valid_project_alias(alias: &str) -> bool {
    let mut characters = alias.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    characters.all(is_valid_project_alias_character)
}

/// Accept only ASCII letters, digits, hyphens, and underscores after the first
/// letter.
const fn is_valid_project_alias_character(character: char) -> bool {
    matches!(character, 'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_')
}

/// Parse a complete list, keeping ranges intact until the target revision is known.
///
/// For example, `Depends on Tools 2.1 through 2.3 and 4.1.` yields two
/// selectors. Ordinary prose and partial matches stay in the original entry.
fn clause(value: &str) -> Option<Vec<ExternalRequirement>> {
    let text = value.strip_prefix("and ").unwrap_or(value);
    let body = text
        .strip_prefix("Depends on ")
        .or_else(|| text.strip_prefix("depends on "))?;
    let (project, selectors) = body.split_once(' ')?;
    if !is_valid_project_alias(project) {
        return None;
    }
    let normalized = selectors
        .strip_suffix('.')
        .unwrap_or(selectors)
        .replace(", and ", ", ")
        .replace(" and ", ", ");
    normalized
        .split(", ")
        .map(|selector| {
            let (start, end) = selector
                .split_once(" through ")
                .map_or((selector, None), |(first, last)| (first, Some(last)));
            Some(ExternalRequirement {
                project: project.to_owned(),
                start: parse_anchor(start).ok()?.to_string(),
                end: end
                    .map(parse_anchor)
                    .transpose()
                    .ok()?
                    .map(|anchor| anchor.to_string()),
            })
        })
        .collect()
}

/// Collect direct prose only. Nested checkboxes own their own dependencies.
pub(super) fn requirements(entries: &[ExportEntry]) -> Vec<ExternalRequirement> {
    entries
        .iter()
        .filter(|entry| entry.key.is_none())
        .filter_map(|entry| clause(&entry.value))
        .flatten()
        .collect()
}
