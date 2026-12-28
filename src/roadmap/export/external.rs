//! Translate direct task prose into project-qualified JSON prerequisites.
//!
//! The roadmap domain validates aliases and parses complete `Depends on`
//! clauses into typed anchors. This adapter skips keyed entries and maps those
//! selectors to the versioned `ExternalRequirement` schema. `export/mod.rs`
//! uses `requirements` to populate each task's `external_requires` field.

use super::schema::{ExportEntry, ExternalRequirement};
use crate::roadmap::external_dependency::{ExternalClauseError, ExternalSelector};

/// Convert the domain selector to the serialized contract.
fn to_requirement(selector: ExternalSelector) -> ExternalRequirement {
    ExternalRequirement {
        project: selector.project.into_string(),
        start: selector.start.to_string(),
        end: selector.end.map(|anchor| anchor.to_string()),
    }
}

/// Collect direct prose only. Nested checkboxes own their own dependencies.
pub(super) fn requirements(
    entries: &[ExportEntry],
) -> Result<Vec<ExternalRequirement>, ExternalClauseError> {
    let mut requirements = Vec::new();
    for value in entries
        .iter()
        .filter(|entry| entry.key.is_none())
        .filter_map(|entry| entry.value.as_deref())
    {
        if let Some(selectors) = ExternalSelector::parse_clause(value)? {
            requirements.extend(selectors.into_iter().map(to_requirement));
        }
    }
    Ok(requirements)
}

#[cfg(test)]
mod tests {
    //! Check which task entries contribute selectors to the JSON export.

    use rstest::rstest;

    use super::{ExportEntry, requirements};

    #[rstest]
    #[case::keyed_clause(Some("Dependency"), "Depends on Tools 2.1.", 0)]
    #[case::ordinary_prose(None, "Depends on the migration in phase 2.", 0)]
    #[case::qualified_clause(None, "Depends on Tools 2.1.", 1)]
    fn only_direct_qualified_prose_contributes_selectors(
        #[case] key: Option<&str>,
        #[case] value: &str,
        #[case] expected_count: usize,
    ) {
        let standalone = ExportEntry {
            key: None,
            value: None,
            entries: Vec::new(),
            table: None,
        };
        let entries = [
            standalone,
            super::super::schema::empty_entry(key.map(str::to_owned), value.to_owned()),
        ];
        let selectors = requirements(&entries).expect("valid prose should export");
        assert_eq!(
            selectors.len(),
            expected_count,
            "only direct qualified clauses should export selectors"
        );
    }

    #[rstest]
    #[case::invalid_alias("Depends on 2-ortho 2.1.")]
    #[case::invalid_member("Depends on Tools 2.x.")]
    fn malformed_qualified_prose_reports_an_error(#[case] value: &str) {
        let entries = [ExportEntry {
            key: None,
            value: Some(value.to_owned()),
            entries: Vec::new(),
            table: None,
        }];
        assert!(
            requirements(&entries).is_err(),
            "malformed clause `{value}` should fail export"
        );
    }
}
