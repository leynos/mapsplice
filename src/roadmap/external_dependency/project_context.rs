//! Recognize a project alias position before scanning design-document tokens.

use super::AliasInput;

/// Check whether `start` begins the alias in a project-qualified clause.
///
/// `Depends on RFC-0002 99.1` names a project, so its alias must not become a
/// design-document requirement. The selector only needs to begin with a digit
/// here. Complete selector validation remains with `ExternalSelector` so an
/// invalid selector still produces the existing export diagnostic.
pub(crate) fn is_project_alias_at(value: &str, start: usize) -> bool {
    let Some(raw_prefix) = value.get(..start) else {
        return false;
    };
    let prefix = raw_prefix.trim_end();
    let Some(before_phrase) = prefix
        .strip_suffix("Depends on")
        .or_else(|| prefix.strip_suffix("depends on"))
    else {
        return false;
    };
    if before_phrase
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
    {
        return false;
    }
    let Some(tail) = value.get(start..) else {
        return false;
    };
    let Some(alias) = tail.split_whitespace().next() else {
        return false;
    };
    AliasInput(alias).is_valid()
        && tail
            .get(alias.len()..)
            .unwrap_or_default()
            .trim_start()
            .starts_with(|character: char| character.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    //! Distinguish project alias positions from design-document references.

    use rstest::rstest;

    #[rstest]
    #[case::rfc("Requires Depends on RFC-0002 99.1.", "RFC-0002", true)]
    #[case::adr("Requires depends on ADR-003 99.1.", "ADR-003", true)]
    #[case::document("Requires RFC-0002 G1.", "RFC-0002", false)]
    #[case::boundary("Requires independsonDepends on RFC-0002 99.1.", "RFC-0002", false)]
    fn document_shaped_alias_positions_require_a_project_cue(
        #[case] source: &str,
        #[case] alias: &str,
        #[case] expected: bool,
    ) {
        let offset = source.find(alias).expect("case should contain its alias");
        assert_eq!(
            super::is_project_alias_at(source, offset),
            expected,
            "project ownership should follow the Depends on cue in {source:?}"
        );
    }
}
