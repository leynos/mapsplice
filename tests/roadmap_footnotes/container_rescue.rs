//! Removing a section rescues citations from non-task containers in source order.

use markdown::mdast::{ListItem, Node};

use super::*;

const TARGET: &str = concat!(
    "## 1. Removed phase\n\n",
    "### 1.1. Removed step\n\n",
    "> Discard this quote.\n>\n",
    "> [^n]:   Quoted first.\n>\n",
    ">     [^inner]:   Nested once.\n\n",
    "- Discard this bullet.\n\n",
    "  [^n]:   Listed second.\n\n",
    "[^n]: Last standalone.\n\n",
    "- [ ] 1.1.1. Discard this task.\n\n",
    "  [^task]: Task-owned definition.\n\n",
    "### 1.2. Other step\n\n",
    "- [ ] 1.2.1. Other task.\n\n",
    "## 2. Surviving phase\n\n",
    "### 2.1. Survivor\n\n",
    "- [ ] 2.1.1. Read.[^n][^inner]\n",
);

#[rstest]
#[case::delete_step("1.1", None)]
#[case::delete_phase("1", None)]
#[case::replace_step("1.1", Some("### 9.1. Replacement\n\n- [ ] 9.1.1. New.\n"))]
#[case::replace_phase("1", Some(PHASE_FRAGMENT))]
fn section_edits_rescue_container_definitions(
    workspace: TestResult<Workspace>,
    #[case] anchor: &str,
    #[case] fragment: Option<&str>,
) -> TestResult {
    let edit = Rewrite {
        command: if fragment.is_some() {
            "replace"
        } else {
            "delete"
        },
        options: &[anchor],
        fragment,
    };
    let output = rewrite(&workspace?, TARGET, &edit)?;
    assert_rescued_source(&output);
    Ok(())
}

/// Inspect complete definition lines so a leftover quote prefix also fails.
fn assert_rescued_source(output: &str) {
    let definitions = output
        .lines()
        .filter(|line| line.contains("]:"))
        .collect::<Vec<_>>();
    assert_eq!(
        definitions,
        [
            "[^n]:   Quoted first.",
            "    [^inner]:   Nested once.",
            "[^n]:   Listed second.",
            "[^n]: Last standalone.",
        ],
        "each rescued definition must occur once in source order:\n{output}"
    );
    assert_contains(output, "Read.[^n][^inner]");
    assert!(
        !output.contains("Discard this"),
        "removed prose survived:\n{output}"
    );
}

/// Replacing the first child of a list item must keep the list opener,
/// without repeating it on a promoted definition's continuation lines.
#[rstest]
#[case::non_breaking_space("", "\n      \u{a0}\n\n      Keep.", &["\u{a0}", "Keep."])]
#[case::quoted_paragraph("> > ", "    >>\n    >>   Keep this list item.", &["Keep this list item."])]
#[case::tab_indented_paragraph("", "\n\t  Keep this list item.", &["Keep this list item."])]
#[case::surviving_paragraph("", "\n      Keep this list item.", &["Keep this list item."])]
#[case::quoted_promotion(
    "> ",
    "    >\n    >       [^keep]: First.\n    >\n    >           Second.",
    &["First.", "Second."],
)]
#[case::promoted_definition(
    "",
    "\n          [^keep]: First.\n\n              Second.",
    &["First.", "Second."],
)]
fn replacing_a_list_opener_keeps_one_item(
    workspace: TestResult<Workspace>,
    #[case] quotes: &str,
    #[case] continuation: &str,
    #[case] paragraphs: &[&str],
) -> TestResult {
    let target = format!(
        concat!(
            "## 1. Phase\n\n### 1.1. Removed step\n\n",
            "- [ ] 1.1.1. Task.\n\n",
            "[^outer]: Outer.\n\n",
            "    {}- [^drop]: Old definition.\n{}\n\n",
            "### 1.2. Survivor\n\n- [ ] 1.2.1. Read.[^outer]\n",
        ),
        quotes, continuation,
    );
    let edit = Rewrite {
        command: "replace",
        options: &["1.1"],
        fragment: Some(concat!(
            "### 9.9. Replacement\n\n- [ ] 9.9.1. Read.[^drop]\n\n",
            "[^drop]: New definition.\n",
        )),
    };
    let original = outer_list_item(&target, quotes)?;
    let Some(Node::FootnoteDefinition(first)) = original.children.first() else {
        return Err("fixture must start the list item with a definition".into());
    };
    if first.identifier != "drop" {
        return Err("fixture must replace the opener".into());
    }

    let output = rewrite(&workspace?, &target, &edit)?;
    mapsplice::parse_roadmap(&output)?;
    assert_contains(&output, "[^drop]: New definition.");
    if output.contains("Old definition.") {
        return Err(format!("old definition survived in {output}").into());
    }
    if continuation.contains('\u{a0}') {
        assert_contains(&output, "    - \u{a0}\n\n      Keep.");
    }
    let promoted = continuation.contains("[^keep]");
    if promoted && !quotes.is_empty() {
        assert_contains(
            &output,
            "    > - [^keep]: First.\n    >\n    >       Second.\n",
        );
    }
    let item = outer_list_item(&output, quotes)?;
    assert_item_paragraphs(&item, paragraphs, promoted)
}

/// Reparse the outer definition and require exactly one list with one item.
fn outer_list_item(source: &str, quotes: &str) -> TestResult<ListItem> {
    let root = markdown::to_mdast(source, &markdown::ParseOptions::gfm())
        .map_err(|error| error.to_string())?;
    let outer = root
        .children()
        .into_iter()
        .flatten()
        .find_map(|node| match node {
            Node::FootnoteDefinition(note) if note.identifier == "outer" => Some(note),
            _ => None,
        })
        .ok_or("missing outer definition")?;
    let [Node::Paragraph(_), container] = outer.children.as_slice() else {
        return Err("expected one block after the outer paragraph".into());
    };
    let block = inside_quotes(container, quotes.matches('>').count())?;
    let Node::List(list) = block else {
        return Err(format!("expected a list inside the outer definition in {source}").into());
    };
    let [Node::ListItem(item)] = list.children.as_slice() else {
        return Err(format!("expected one surviving list item in {source}").into());
    };
    Ok(item.clone())
}

/// Require exactly the original quote depth around the surviving list.
fn inside_quotes(mut block: &Node, depth: usize) -> TestResult<&Node> {
    for _ in 0..depth {
        let Node::Blockquote(quote) = block else {
            return Err("missing enclosing quote".into());
        };
        let [child] = quote.children.as_slice() else {
            return Err("expected one block inside the quote".into());
        };
        block = child;
    }
    Ok(block)
}

/// Verify the surviving paragraphs belong to the correct parent after pruning.
fn assert_item_paragraphs(item: &ListItem, expected: &[&str], promoted: bool) -> TestResult {
    let children = match item.children.as_slice() {
        [Node::FootnoteDefinition(note)] if promoted && note.identifier == "keep" => {
            note.children.as_slice()
        }
        [Node::Paragraph(_), ..] if !promoted => item.children.as_slice(),
        _ => return Err(format!("unexpected list item contents: {item:?}").into()),
    };
    let actual = children
        .iter()
        .map(|child| match child {
            Node::Paragraph(_) => Ok(child.to_string()),
            _ => Err("expected a paragraph in the surviving definition"),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if actual != expected {
        return Err(format!("expected paragraphs {expected:?}, found {actual:?}").into());
    }
    Ok(())
}
