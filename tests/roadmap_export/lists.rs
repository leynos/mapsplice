//! Exercise list ownership and version migration through the export command.
//!
//! Use the roadmap workspace to check nested bullets, question selection,
//! task recognition and semantic drift against committed JSON.

use serde_json::json;

use super::*;

#[rstest]
#[case::design_links(
    "This phase delivers the platform. See the following design sections for\ncontext:",
    (Some("This phase delivers the platform. See the following design sections for context"), Some("")),
    ["[System design](design.md)", "[Data model](design.md#data-model)"]
)]
#[case::exit_criteria(
    "This phase delivers the platform described in the design.",
    (None, Some("This phase delivers the platform described in the design.")),
    ["Exit criterion one.", "Exit criterion two."]
)]
#[case::standalone("", (None, None), ["First", "Second"])]
fn phase_lists_retain_the_intro_and_both_items(
    workspace: TestResult<Workspace>,
    #[case] intro: &str,
    #[case] parent: (Option<&str>, Option<&str>),
    #[case] items: [&str; 2],
) -> TestResult {
    let fixture = workspace?;
    let (key, value) = parent;
    let [first, second] = items;
    fixture.write_target(&format!(
        concat!(
            "# Roadmap\n\n## 1. Phase\n\n{intro}\n\n- {first}\n- {second}\n\n",
            "### 1.1. Step\n\n- [ ] 1.1.1. Task.\n",
        ),
        intro = intro,
        first = first,
        second = second,
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let children = items.map(|item| json!({"key":null,"value":item,"entries":[],"table":null}));
    require_equal(
        &document.pointer("/phases/0/entries"),
        &Some(&json!([{"key":key,"value":value,"entries":children,"table":null}])),
        "phase introduction and ordered children",
    )
}

#[rstest]
#[case::bare("", None)]
#[case::intro(
    "It implements the following boundaries.",
    Some("It implements the following boundaries.")
)]
fn step_lists_preserve_question_and_numbered_task(
    workspace: TestResult<Workspace>,
    #[case] intro: &str,
    #[case] value: Option<&str>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(&format!(
        concat!(
            "## 1. Phase\n\n### 1.1. Step\n\n{intro}\n\n",
            "- 1\\.1.1. Example\n- &#49;.1.2. Text\n\nReady?\n\n- [ ] 1.1.1. Task.\n",
        ),
        intro = intro,
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let step = document
        .pointer("/phases/0/steps/0")
        .ok_or("missing step")?;
    require_equal(
        &step.get("question"),
        &Some(&json!("Ready?")),
        "step question",
    )?;
    require_equal(
        &step.get("entries"),
        &Some(&json!([{
            "key":null,"value":value,"table":null,"entries":[
                {"key":null,"value":"1.1.1. Example","entries":[],"table":null},
                {"key":null,"value":"1.1.2. Text","entries":[],"table":null}
            ]
        }])),
        "escaped and encoded prose",
    )?;
    require_equal(
        &step.pointer("/tasks/0/number"),
        &Some(&json!("1.1.1")),
        "task number",
    )?;
    require_equal(
        &step.pointer("/tasks/0/title"),
        &Some(&json!("Task.")),
        "task title",
    )
}

#[rstest]
fn dependency_list_retains_its_introduction_and_step_requirement(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Phase\n\n### 1.1. Step\n\nCriteria.\n\n",
        "- Requires 1.1.1.\n\nReady?\n\n- [ ] 1.1.1. Task.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let step = document
        .pointer("/phases/0/steps/0")
        .ok_or("missing step")?;
    require_equal(
        &step.get("question"),
        &Some(&json!("Ready?")),
        "step question",
    )?;
    require_equal(
        &step.get("entries"),
        &Some(&json!([{
            "key":null,"value":"Criteria.","entries":[],"table":null
        }])),
        "introduction without visible children",
    )?;
    require_equal(
        &step.get("requires"),
        &Some(&json!(["1.1.1"])),
        "step dependencies",
    )
}

/// The version 2 golden file predates task external requirements (15fdd52).
/// Version 4 used the current golden shape for this particular roadmap.
#[rstest]
#[case::original_two(include_str!("../roadmap_golden/export_v2.json"), "unsupported format_version 2")]
#[case::decodable_two(&json!({"format_version":2,"phases":[]}).to_string(), "~ format_version: 2 -> 5")]
#[case::original_four(&GOLDEN_JSON.replacen("\"format_version\": 5", "\"format_version\": 4", 1), "~ format_version: 4 -> 5")]
fn regenerate_an_older_export(
    workspace: TestResult<Workspace>,
    #[case] old: &str,
    #[case] diagnostic: &str,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(BASIC_ROADMAP)?;
    let path = write_committed_export(&fixture, old)?;
    let check = || {
        run_from_args([
            "mapsplice",
            "export",
            "--check",
            path.as_str(),
            fixture.target.as_str(),
        ])
    };
    let error = check().expect_err("old versions must require regeneration");
    require_contains(&error.to_string(), diagnostic)?;
    let fresh = export(&fixture)?;
    require_equal(&fresh.as_str(), &GOLDEN_JSON, "regenerated version 5 bytes")?;
    write_committed_export(&fixture, &fresh)?;
    require_equal(
        &check()?.stdout,
        &None,
        "regenerated export should check silently",
    )
}

#[rstest]
#[case::child(
    "- Changed",
    r#"~ phase 1 entry 1 entry 1 value: "First" -> "Changed""#
)]
#[case::parent(
    "Intro.\n\n- First",
    r#"~ phase 1 entry 1 value: None -> Some("Intro.")"#
)]
fn edited_list_reports_drift(
    workspace: TestResult<Workspace>,
    #[case] edited: &str,
    #[case] expected: &str,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target("## 1. Phase\n\n- First\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n")?;
    let path = write_committed_export(&fixture, &export(&fixture)?)?;
    fixture.write_target(&format!(
        "## 1. Phase\n\n{edited}\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n"
    ))?;
    let changed = run_from_args([
        "mapsplice",
        "export",
        "--check",
        path.as_str(),
        fixture.target.as_str(),
    ])
    .expect_err("a changed list must cause drift");
    require_contains(&changed.to_string(), expected)
}
