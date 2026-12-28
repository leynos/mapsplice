//! Integration coverage for project-qualified selectors.

use super::*;

/// Project names scope every member of a list, including both range endpoints.
#[rstest]
fn qualified_dependencies_stay_outside_local_anchors(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "This step draws on these references:\n\n- [RFC](rfc.md)\n\n<!-- separate -->\n\n",
        "- [ ] 1.1.1. Emit JSON.\n",
        "  - Requires 1.1.2 and depends on Other 6.1, 7.1.1 through 7.2.2 and 8.1.\n",
        "  - Depends on Tools 2.1.1.\n",
        "- [ ] 1.1.2. Check JSON.\n  - Requires 1.1.1 and RFC 0002.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = document
        .pointer("/phases/0/steps/0/tasks/0")
        .ok_or("missing task")?;
    require_equal(
        &task.get("requires"),
        &Some(&serde_json::json!(["1.1.2"])),
        "local prerequisites",
    )?;
    require_equal(
        &task.get("external_requires"),
        &Some(&serde_json::json!([
            {"project":"Other","start":"6.1","end":null},
            {"project":"Other","start":"7.1.1","end":"7.2.2"},
            {"project":"Other","start":"8.1","end":null},
            {"project":"Tools","start":"2.1.1","end":null}
        ])),
        "qualified prerequisites",
    )
}

#[rstest]
#[case::numeric_alias("Depends on 2-ortho 6.1.")]
#[case::hyphenated_alias("Depends on -ortho 7.1.")]
#[case::punctuated_alias("Depends on Ortho.Config 8.1.")]
#[case::malformed_anchor("Depends on Tools 10.x.")]
#[case::partial_range("Depends on Tools 11.1 through.")]
fn malformed_external_clauses_fail_at_the_owning_task(
    workspace: TestResult<Workspace>,
    #[case] dependency: &str,
) -> TestResult {
    let fixture = workspace?;
    let roadmap = format!(
        concat!(
            "## 1. Planning\n\n### 1.1. Export\n\n",
            "- [ ] 1.1.1. Validate selectors.\n",
            "  - {}\n",
        ),
        dependency,
    );
    fixture.write_target(&roadmap)?;

    let error = export(&fixture).expect_err("malformed external clauses should fail export");
    let diagnostic = error.to_string();

    require_contains(&diagnostic, "invalid external dependency clause")?;
    require_contains(&diagnostic, "line 5")?;
    Ok(())
}

#[rstest]
fn unqualified_numeric_depends_on_text_remains_non_clause(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "- [ ] 1.1.1. Preserve unqualified text.\n",
        "  - Depends on  9.1.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = task_value(&document, 0)?;

    require_equal(
        &task.get("external_requires"),
        &Some(&serde_json::json!([])),
        "unqualified numeric Depends on text should not become an external selector",
    )
}

#[rstest]
fn valid_project_aliases_export_external_selectors(workspace: TestResult<Workspace>) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "- [ ] 1.1.1. Validate selectors.\n",
        "  - Depends on OrthoConfig-2 3.1.\n",
        "  - Depends on Tools_1 4.1.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = task_value(&document, 0)?;

    require_equal(
        &task.get("external_requires"),
        &Some(&serde_json::json!([
            {"project":"OrthoConfig-2","start":"3.1","end":null},
            {"project":"Tools_1","start":"4.1","end":null}
        ])),
        "valid aliases should retain their external selectors",
    )
}

#[rstest]
fn a_sentence_after_an_external_selector_remains_task_prose(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "- [ ] 1.1.1. Validate selectors.\n",
        "  - Depends on Tools 2.1. It must land first.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = task_value(&document, 0)?;

    require_equal(
        &task.get("external_requires"),
        &Some(&serde_json::json!([
            {"project":"Tools","start":"2.1","end":null}
        ])),
        "the first sentence should export its external selector",
    )?;
    require_equal(
        &task.pointer("/entries/0/value"),
        &Some(&serde_json::json!(
            "Depends on Tools 2.1. It must land first."
        )),
        "the following sentence should remain in the task entry",
    )
}

#[rstest]
fn foreign_selectors_do_not_fail_local_anchor_validation(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "- [ ] 1.1.1. Use a foreign task.\n",
        "  - Requires 1.1.2 and Depends on Weaver 99.8.7.\n",
        "- [ ] 1.1.2. Local prerequisite.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = task_value(&document, 0)?;

    require_equal(
        &task.get("requires"),
        &Some(&serde_json::json!(["1.1.2"])),
        "local prerequisites",
    )?;
    require_equal(
        &task.get("external_requires"),
        &Some(&serde_json::json!([
            {"project":"Weaver","start":"99.8.7","end":null}
        ])),
        "foreign selector",
    )
}

#[rstest]
fn rfc_and_adr_citations_are_not_exported_as_local_requirements(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "- [ ] 1.1.1. Check citations.\n",
        "  - Requires 1.1.2 and RFC 1.1.3 and ADR 1.1.4.\n",
        "- [ ] 1.1.2. Local prerequisite.\n",
        "- [ ] 1.1.3. RFC-like anchor.\n",
        "- [ ] 1.1.4. ADR-like anchor.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = task_value(&document, 0)?;

    require_equal(
        &task.get("requires"),
        &Some(&serde_json::json!(["1.1.2"])),
        "local prerequisites exclude citation identifiers",
    )?;
    require_equal(
        &task.get("design_document_requires"),
        &Some(&serde_json::json!([])),
        "dotted citations are not external design documents",
    )?;
    require_equal(
        &task.pointer("/entries/0/value"),
        &Some(&serde_json::json!("and RFC 1.1.3 and ADR 1.1.4.")),
        "dotted citations remain in recovered task prose",
    )
}

#[rstest]
fn nested_foreign_selectors_remain_owned_by_their_checkbox_detail(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "- [ ] 1.1.1. Parent task.\n",
        "  - Depends on Tools 6.1.\n",
        "  - [ ] Nested detail.\n",
        "    - Depends on Other 8.1.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = task_value(&document, 0)?;
    let nested_detail = task
        .pointer("/details/0")
        .ok_or("missing nested checkbox detail")?;

    require_equal(
        &task.get("external_requires"),
        &Some(&serde_json::json!([
            {"project":"Tools","start":"6.1","end":null}
        ])),
        "parent-owned foreign selector",
    )?;
    require_equal(
        &nested_detail.get("entries"),
        &Some(&serde_json::json!([
            {"key":null,"value":"Depends on Other 8.1.","entries":[],"table":null}
        ])),
        "nested detail content",
    )
}

#[rstest]
fn multi_sentence_introductory_labels_own_the_following_reference_list(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    let introduction =
        "This migration reads two design records. Each reference captures a separate constraint:";
    let label = introduction
        .strip_suffix(':')
        .ok_or("the introductory paragraph should end in a colon")?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "This migration reads two design records. Each reference captures a separate ",
        "constraint:\n\n",
        "- Architecture overview\n",
        "- Migration notes\n\n<!-- separate -->\n\n",
        "- [ ] 1.1.1. Emit JSON.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let step = document
        .pointer("/phases/0/steps/0")
        .ok_or("missing exported step")?;

    require_equal(
        &step.get("question"),
        &Some(&serde_json::json!(null)),
        "step question",
    )?;
    require_equal(
        &step.get("entries"),
        &Some(&serde_json::json!([
            {
                "key":label,
                "value":"",
                "entries":[
                    {"key":null,"value":"Architecture overview","entries":[],"table":null},
                    {"key":null,"value":"Migration notes","entries":[],"table":null}
                ],
                "table":null
            }
        ])),
        "labelled reference list",
    )
}

#[rstest]
fn an_introductory_paragraph_without_an_immediate_list_keeps_step_question_behaviour(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    let introduction =
        "This migration reads two design records. Each reference captures a separate constraint:";
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "This migration reads two design records. Each reference captures a separate ",
        "constraint:\n\n",
        "- [ ] 1.1.1. Emit JSON.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let step = document
        .pointer("/phases/0/steps/0")
        .ok_or("missing exported step")?;

    require_equal(
        &step.get("question"),
        &Some(&serde_json::json!(introduction)),
        "unlabelled introductory paragraph",
    )?;
    require_equal(
        &step.get("entries"),
        &Some(&serde_json::json!([])),
        "step entries without an immediate reference list",
    )
}

/// A document-shaped project alias keeps its qualified selectors and prose.
#[rstest]
#[case::rfc("RFC-0002")]
#[case::adr("ADR-003")]
fn document_shaped_project_aliases_keep_project_ownership(
    workspace: TestResult<Workspace>,
    #[case] alias: &str,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(&format!(
        concat!(
            "## 1. Planning\n\n### 1.1. Export\n\n",
            "- [ ] 1.1.1. Use a project.\n",
            "  - Requires Depends on {} 99.1.\n",
        ),
        alias,
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = task_value(&document, 0)?;
    require_equal(
        &task.get("external_requires"),
        &Some(&serde_json::json!([{"project":alias,"start":"99.1","end":null}])),
        "document-shaped aliases must retain project prerequisites",
    )?;
    require_equal(
        &task.get("design_document_requires"),
        &Some(&serde_json::json!([])),
        "project aliases must not create design-document requirements",
    )?;
    require_equal(
        &task.pointer("/entries/0/value"),
        &Some(&serde_json::json!(format!("Depends on {alias} 99.1."))),
        "qualified prose must retain its Depends on clause",
    )
}
