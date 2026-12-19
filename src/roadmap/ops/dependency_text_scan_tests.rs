//! Property tests for the dependency-clause scanner and rewriter.
//!
//! Generated checks that an external reference stays one token with no anchor
//! bleeding into its span, and that rewriting preserves foreign, citation and
//! archive anchors while moving only local anchors.

use proptest::prelude::*;

use super::rewrite_text_value;
use crate::roadmap::{
    model::{RenumberPlan, SourceId},
    parse_anchor,
};

fn generated_task_anchor() -> impl Strategy<Value = String> {
    (1_u32..=999, 1_u32..=999, 1_u32..=999)
        .prop_map(|(phase, step, task)| format!("{phase}.{step}.{task}"))
}

mod clause_scan_properties {
    //! Generated checks that external references and anchors stay disjoint.

    use proptest::prelude::*;

    use super::super::{ClauseTokenKind, clause_tokens};

    /// A generated external reference: type, padding, and reference names.
    #[derive(Clone, Debug)]
    struct Generated {
        /// Document type, `RFC` or `ADR`.
        kind: &'static str,
        /// Zero padding width of the document number.
        width: usize,
        /// Internal reference names, each `LETTER`-digits.
        refs: Vec<String>,
    }

    /// Generate an external reference with optional padding and references.
    fn generated() -> impl Strategy<Value = Generated> {
        (
            prop_oneof![Just("RFC"), Just("ADR")],
            1usize..4,
            prop::collection::vec("[A-Z]{1,2}-?[0-9]{1,3}", 0..4),
        )
            .prop_map(|(kind, width, refs)| Generated { kind, width, refs })
    }

    /// Render the generated reference and the clause that contains it.
    fn clause(generated: &Generated, separator: &str) -> (String, String) {
        let number = format!("{:0>width$}", 2, width = generated.width);
        let document = format!("{}-{number}", generated.kind);
        let mut reference = format!("{}{separator}{number}", generated.kind);
        for name in &generated.refs {
            reference.push_str(", ");
            reference.push_str(name);
        }
        (format!("Requires {reference} and 1.1.1."), document)
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

        /// The document number never leaks out as an anchor, and the trailing
        /// roadmap anchor is still found exactly once.
        #[test]
        fn external_references_do_not_yield_anchor_tokens(
            generated in generated(),
            separator in prop_oneof![Just("-"), Just(" ")],
        ) {
            let (value, document) = clause(&generated, separator);
            let tokens = clause_tokens(&value);
            // The whole sequence must be exactly one external token followed by
            // the trailing anchor. Filtering by kind would let a stray
            // `Anchor(None)` through, which export rejects and so must the scan.
            prop_assert_eq!(tokens.len(), 2, "exactly two tokens in {:?}", value);
            let external = tokens
                .first()
                .map(|token| (&token.kind, token.range.clone()));
            match external {
                Some((ClauseTokenKind::External(reference), external_range)) => {
                    prop_assert_eq!(&reference.document, &document, "normalized document");
                    prop_assert_eq!(reference.refs.len(), generated.refs.len(), "ref count");
                    prop_assert_eq!(external_range.start, "Requires ".len(), "external start");
                }
                other => prop_assert!(false, "unexpected first token {other:?}"),
            }
            match tokens.get(1).map(|token| &token.kind) {
                Some(ClauseTokenKind::Anchor(Some(anchor))) => {
                    prop_assert_eq!(anchor.to_string(), "1.1.1".to_owned(), "trailing anchor");
                }
                other => prop_assert!(false, "unexpected second token {other:?}"),
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        .. ProptestConfig::default()
    })]

    #[test]
    fn rewrite_preserves_foreign_and_citation_anchors(
        local_components in (1_u32..=50, 1_u32..=999, 1_u32..=999),
        project_alias in "[A-Za-z][A-Za-z0-9_-]{0,8}",
        foreign_end in generated_task_anchor(),
        citation_kind in prop_oneof![Just("RFC"), Just("ADR")],
        citation_anchor in generated_task_anchor(),
        archive_anchor in generated_task_anchor(),
        local_before_foreign in any::<bool>(),
    ) {
        let (phase, step, task) = local_components;
        let old_anchor = format!("{phase}.{step}.{task}");
        let new_anchor = format!("{}.{step}.{task}", phase + 50);
        let foreign_clause = format!(
            "Depends on {project_alias} {old_anchor} through {foreign_end}"
        );
        let citation = format!("{citation_kind} {citation_anchor}");
        let archive_citation = format!("archive work {archive_anchor}");
        let (local_and_foreign, rewritten_local_and_foreign) = if local_before_foreign {
            (
                format!("{old_anchor} and {foreign_clause}"),
                format!("{new_anchor} and {foreign_clause}"),
            )
        } else {
            (
                format!("{foreign_clause} and local prerequisite {old_anchor}"),
                format!("{foreign_clause} and local prerequisite {new_anchor}"),
            )
        };
        let source = format!(
            "Requires {local_and_foreign} and {citation} and reuses prototype {archive_citation} and local task {old_anchor}."
        );
        let expected = format!(
            "Requires {rewritten_local_and_foreign} and {citation} and reuses prototype {archive_citation} and local task {new_anchor}."
        );
        let old = parse_anchor(&old_anchor)
            .map_err(|error| TestCaseError::fail(format!("generated local anchor should parse: {error}")))?;
        let new = parse_anchor(&new_anchor)
            .map_err(|error| TestCaseError::fail(format!("generated mapped anchor should parse: {error}")))?;
        let mut plan = RenumberPlan::default();
        plan.record_mapping(SourceId::Target, old, new)
            .map_err(|error| TestCaseError::fail(format!("generated anchor mapping should be recorded: {error}")))?;

        let report = rewrite_text_value(&source, SourceId::Target, &plan);

        prop_assert_eq!(
            &report.value,
            &expected,
            "only the two local anchors should change in generated clause {:?}",
            source,
        );
        prop_assert!(
            report.value.contains(&foreign_clause),
            "foreign selector list should remain byte-identical in {:?}",
            source,
        );
        prop_assert!(
            report.value.contains(&citation),
            "{citation_kind} citation should remain byte-identical in {:?}",
            source,
        );
        prop_assert!(
            report.value.contains(&archive_citation),
            "archive-work citation should remain byte-identical in {:?}",
            source,
        );
        prop_assert_eq!(
            report.rewrite_count,
            u64::from(old_anchor != new_anchor) * 2,
            "rewrite count should equal the number of changed local anchors in {:?}",
            source,
        );
        prop_assert!(
            report.unresolved.is_empty(),
            "mapped local anchors should leave no unresolved references in {:?}",
            source,
        );
    }
}
