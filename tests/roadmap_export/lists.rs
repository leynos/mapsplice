//! Exercise list ownership and version migration through the export command.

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
        "# Roadmap\n\n## 1. Phase\n\n{intro}\n\n- {first}\n- {second}\n\n### 1.1. Step\n\n- [ ] \
         1.1.1. Task.\n"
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
        "## 1. Phase\n\n### 1.1. Step\n\n{intro}\n\n- 1\\.1.1. Example\n- &#49;.1.2. \
         Text\n\nReady?\n\n- [ ] 1.1.1. Task.\n"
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
#[case::version_two(2)]
#[case::version_four(4)]
fn regenerate_an_older_export(
    workspace: TestResult<Workspace>,
    #[case] version: u32,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target("## 1. Phase\n\n- First\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n")?;
    let old = json!({"format_version":version,"phases":[]});
    let path = write_committed_export(&fixture, &old.to_string())?;
    let check = || {
        run_from_args([
            "mapsplice",
            "export",
            "--check",
            path.as_str(),
            fixture.target.as_str(),
        ])
    };
    let drift = check().expect_err("old versions must require regeneration");
    require_contains(
        &drift.to_string(),
        &format!("~ format_version: {version} -> 5"),
    )?;
    let fresh = export(&fixture)?;
    write_committed_export(&fixture, &fresh)?;
    require_equal(
        &check()?.stdout,
        &None,
        "regenerated export should check silently",
    )?;
    fixture.write_target("## 1. Phase\n\n- Changed\n\n### 1.1. Step\n\n- [ ] 1.1.1. Task.\n")?;
    let changed = check().expect_err("a changed child must cause drift");
    require_contains(
        &changed.to_string(),
        "~ phase 1 entry 1 entry 1 value: \"First\" -> \"Changed\"",
    )
}
