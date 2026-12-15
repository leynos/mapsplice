//! Translate direct task prose into project-qualified JSON prerequisites.
//!
//! The roadmap domain validates aliases and parses complete `Depends on`
//! clauses into typed anchors. This adapter skips keyed entries and maps those
//! selectors to the versioned `ExternalRequirement` schema. `export/mod.rs`
//! uses `requirements` to populate each task's `external_requires` field.

use super::schema::{ExportEntry, ExternalRequirement};
use crate::roadmap::external_dependency::ExternalSelector;

/// Convert the domain selector to the serialized contract.
fn to_requirement(selector: ExternalSelector) -> ExternalRequirement {
    ExternalRequirement {
        project: selector.project.into_string(),
        start: selector.start.to_string(),
        end: selector.end.map(|anchor| anchor.to_string()),
    }
}

/// Collect direct prose only. Nested checkboxes own their own dependencies.
pub(super) fn requirements(entries: &[ExportEntry]) -> Vec<ExternalRequirement> {
    entries
        .iter()
        .filter(|entry| entry.key.is_none())
        .filter_map(|entry| ExternalSelector::parse_clause(&entry.value))
        .flatten()
        .map(to_requirement)
        .collect()
}

#[cfg(test)]
mod tests {
    //! Check which task entries contribute selectors to the JSON export.

    use super::{ExportEntry, requirements};

    #[test]
    fn keyed_entries_are_content_even_when_they_look_like_clauses() {
        let entries = [ExportEntry {
            key: Some("Dependency".to_owned()),
            value: "Depends on Tools 2.1.".to_owned(),
            entries: Vec::new(),
            table: None,
        }];
        assert_eq!(requirements(&entries), []);
    }
}
