//! Generate phase and step regions from groups with known list owners.
//!
//! Build expected entries directly from each group before rendering Markdown.
//! This checks grouping and question selection independently of the adapter's
//! incremental tracking of a candidate question.

use proptest::prelude::*;

use super::markdown_nodes;
use crate::roadmap::export::{
    region::{entries, step_content, trailing},
    schema::{ExportEntry, ExportTable, empty_entry},
};

/// A visible boundary between runs of bullets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Boundary {
    /// An unlabelled paragraph that could become the question.
    Plain,
    /// An empty label that also permits trailing bullets.
    Label,
    /// A table that cannot own bullets.
    Table,
}

/// Generate each boundary independently of its following bullets.
fn boundary() -> impl Strategy<Value = Boundary> {
    prop_oneof![
        Just(Boundary::Plain),
        Just(Boundary::Label),
        Just(Boundary::Table)
    ]
}

/// Each pair places a transparent block before a visible or dependency-only bullet.
type Bullets = Vec<(&'static str, bool)>;

/// Vary which invisible blocks separate a list from its owner or another list.
fn bullets() -> impl Strategy<Value = Bullets> {
    let gap = prop_oneof![
        Just(""),
        Just("---"),
        Just("Requires 1.1.1."),
        Just("[^note]: Context.")
    ];
    prop::collection::vec((gap, any::<bool>()), 0..5)
}

/// Render the bullet run and collect only the children with visible content.
fn render_bullets(source: &mut String, group: usize, run: &Bullets) -> Vec<ExportEntry> {
    let mut children = Vec::new();
    for (index, (gap, visible)) in run.iter().enumerate() {
        source.push_str(gap);
        source.push_str("\n\n- ");
        if *visible {
            let item = format!("Item {group} in position {index}");
            source.push_str(&item);
            children.push(empty_entry(None, item));
        } else {
            source.push_str("Requires 1.1.1.");
        }
        source.push_str("\n\n");
    }
    children
}

/// Render the group boundary and return the expected entry, if any.
fn render_boundary(source: &mut String, kind: Boundary, group: usize) -> ExportEntry {
    match kind {
        Boundary::Plain => {
            let text = format!("Paragraph {group}.");
            source.push_str(&text);
            source.push_str("\n\n");
            empty_entry(None, text)
        }
        Boundary::Label => {
            source.push_str("See:\n\n");
            empty_entry(Some("See".to_owned()), String::new())
        }
        Boundary::Table => {
            source.push_str("| Heading |\n| --- |\n| Cell |\n\n");
            ExportEntry {
                table: Some(ExportTable {
                    header: vec!["Heading".to_owned()],
                    rows: vec![vec!["Cell".to_owned()]],
                }),
                ..empty_entry(None, String::new())
            }
        }
    }
}

/// A standalone run contributes no parent when all its bullets are dependencies.
fn standalone(children: Vec<ExportEntry>) -> Option<ExportEntry> {
    (!children.is_empty()).then_some(ExportEntry {
        key: None,
        value: None,
        entries: children,
        table: None,
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// List ownership follows source groups even when no bullet emits text.
    #[test]
    fn lists_keep_their_owner_and_the_first_eligible_question(
        leading in bullets(),
        groups in prop::collection::vec((boundary(), bullets()), 1..8),
    ) {
        let mut source = String::new();
        let mut expected = Vec::new();
        let mut question = None;
        expected.extend(standalone(render_bullets(&mut source, 0, &leading)));
        for (index, (kind, run)) in groups.iter().enumerate() {
            let mut parent = render_boundary(&mut source, *kind, index + 1);
            let children = render_bullets(&mut source, index + 1, run);
            if *kind == Boundary::Plain && run.is_empty() {
                question.get_or_insert(expected.len());
            }
            if *kind == Boundary::Table {
                expected.push(parent);
                expected.extend(standalone(children));
            } else {
                parent.entries = children;
                expected.push(parent);
            }
        }

        let nodes = markdown_nodes(&source);
        let phase = entries(&nodes).expect("generated phase content should export");
        prop_assert_eq!(&phase, &expected, "phase list ownership for {:?}", source);
        let valid_trailing = leading.is_empty() && groups.iter().all(|(kind, run)| {
            *kind == Boundary::Label || run.is_empty()
        });
        prop_assert_eq!(trailing(&nodes).is_ok(), valid_trailing, "trailing rule for {:?}", source);
        let expected_question = question.and_then(|index| expected.remove(index).value);
        let step = step_content(&nodes).expect("generated step content should export");
        prop_assert_eq!(step, (expected_question, expected), "step question and lists for {:?}", source);
    }
}
