//! Unit tests for drift in external-requirement arrays.
//!
//! These cover the two external-requirement arrays an exported task or detail
//! can carry: the project-qualified `external_requires` selectors and the
//! design-document `design_document_requires` references. They live apart from
//! the structural drift tests to keep each module within the repository's
//! file-size limit.

use rstest::rstest;

use super::drift::{detail, detail_mut, document, phase, task_mut};
use crate::roadmap::export::{
    drift::differences,
    schema::{ExportExternalRequirement, ExternalRequirement},
};

#[rstest]
fn a_detail_external_requirement_change_is_reported() {
    let mut committed = document(vec![phase("1")]);
    task_mut(&mut committed).details =
        vec![detail(Some("1.1.1.1"), "Detail", Vec::new(), Vec::new())];
    detail_mut(&mut committed).design_document_requires = vec![ExportExternalRequirement {
        document: "RFC-0002".to_owned(),
        refs: vec!["G1".to_owned()],
    }];

    let mut fresh = committed.clone();
    if let Some(requirement) = detail_mut(&mut fresh).design_document_requires.first_mut() {
        requirement.refs = vec!["G2".to_owned()];
    }

    let reported = differences(&committed, &fresh);

    assert!(
        reported.contains(
            &"~ sub-task 1.1.1.1 design_document_requires: RFC-0002 [G1] -> RFC-0002 [G2]"
                .to_owned()
        ),
        "a detail-level external requirement change should be reported: {reported:?}"
    );
}

#[rstest]
fn external_requirement_changes_are_reported_only_when_they_differ() {
    let mut committed = document(vec![phase("1")]);
    task_mut(&mut committed).external_requires = vec![ExternalRequirement {
        project: "Tools".to_owned(),
        start: "6.1".to_owned(),
        end: None,
    }];

    let mut fresh = committed.clone();
    assert_eq!(
        differences(&committed, &fresh),
        Vec::<String>::new(),
        "equal external selectors should produce no drift"
    );
    task_mut(&mut fresh)
        .external_requires
        .first_mut()
        .expect("one selector")
        .end = Some("6.2".to_owned());

    let reported = differences(&committed, &fresh);

    assert_eq!(
        reported,
        vec!["~ task 1.1.1 external_requires changed".to_owned()],
        "changing a selector endpoint should produce exactly one drift line"
    );
}
