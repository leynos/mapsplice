//! Exercise source-aware task detection through the export command.
//!
//! The generated prefixes render identically. Only the literal form should
//! require a checkbox, even when the item begins with an invisible comment.

use proptest::prelude::*;
use serde_json::Value;

use crate::export_workspace::export_source;

/// Generate task-shaped prose with literal, escaped and entity-encoded prefixes.
fn task_prefixes() -> impl Strategy<Value = [String; 3]> {
    (1u8..10, 1u8..100, 1u8..100).prop_map(|(phase, step, task)| {
        let digit = u32::from(b'0') + u32::from(phase);
        [
            format!("{phase}.{step}.{task}."),
            format!(r"{phase}\.{step}.{task}."),
            format!("&#{digit};.{step}.{task}."),
        ]
    })
}

/// Put the generated bullet before a separate, valid numbered task list.
fn roadmap(prefix: &str, comment: &str) -> String {
    format!(
        concat!(
            "## 1. Phase\n\n### 1.1. Step\n\n- {comment}{prefix} Example\n\nReady?",
            "\n\n- [ ] 1.1.1. Task.\n",
        ),
        comment = comment,
        prefix = prefix,
    )
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    /// Compare three source spellings under the same comment and task context.
    #[test]
    fn only_a_literal_number_requires_a_checkbox(
        prefixes in task_prefixes(),
        comment in prop_oneof![Just(""), Just("<!-- note -->\n  ")],
    ) {
        let [literal, escaped, encoded] = prefixes;
        let error = export_source(&roadmap(&literal, comment))
            .expect_err("a literal task number needs a checkbox");
        prop_assert!(
            error.to_string().contains("numbered tasks require a checkbox"),
            "unexpected error for {:?}: {}", literal, error
        );
        let expected = format!("{literal} Example");
        for prefix in [escaped, encoded] {
            let json = export_source(&roadmap(&prefix, comment))
                .expect("escaped and encoded numbers should remain prose");
            let document: Value = serde_json::from_str(&json).expect("export should be JSON");
            let bullet = document.pointer("/phases/0/steps/0/entries/0/entries/0/value");
            prop_assert_eq!(
                bullet.and_then(Value::as_str), Some(expected.as_str()),
                "rendered text for {:?}", prefix
            );
        }
    }
}
