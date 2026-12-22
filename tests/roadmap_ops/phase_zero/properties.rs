//! Property tests for phase-zero numbering transitions across rewriting commands.

use std::fmt::{self, Write as _};

use mapsplice::run_from_args;
use proptest::{
    prelude::*,
    test_runner::{Config, TestCaseError, TestCaseResult},
};

use super::{super::support::create_workspace, Workspace};

const ADDED_PHASE: &str = concat!(
    "## 9. Added phase\n\n",
    "### 9.1. Added step\n\n",
    "- [ ] 9.1.1. Added task. Requires 9.1.1.\n",
);
const ZERO_PHASE_FRAGMENT: &str = concat!(
    "## 0. Inserted zero phase\n\n",
    "### 0.1. Added step\n\n",
    "- [ ] 0.1.1. Added task. Requires 0.1.1.\n",
);
const INSERTED_TASK: &str = "- [ ] 9.9.9. Inserted task.\n";
const REPLACED_TASK: &str = "- [ ] 9.9.9. Replaced task.\n";
const INSERT_TASK_EXPECTED: &[&str] = &[
    "- [ ] 0.1.2. Inserted task.",
    "- [ ] 0.1.3. Phase zero task 1-2.",
];
const REPLACE_TASK_EXPECTED: &[&str] = &["- [ ] 0.1.2. Replaced task."];

/// One fragment edit addressed to a task under phase zero.
#[derive(Clone, Copy)]
struct TaskEdit<'a> {
    /// Rewriting command to invoke.
    command: &'a str,
    /// Whether insertion uses the `--after` option.
    after: bool,
    /// Fragment contents written to the temporary workspace.
    fragment: &'a str,
    /// Anchor addressed by the edit.
    anchor: &'a str,
    /// Rendered fragments that must appear after the edit.
    expected: &'a [&'a str],
}

const INSERT_TASK_EDIT: TaskEdit<'static> = TaskEdit {
    command: "insert",
    after: true,
    fragment: INSERTED_TASK,
    anchor: "0.1.1",
    expected: INSERT_TASK_EXPECTED,
};
const REPLACE_TASK_EDIT: TaskEdit<'static> = TaskEdit {
    command: "replace",
    after: false,
    fragment: REPLACED_TASK,
    anchor: "0.1.2",
    expected: REPLACE_TASK_EXPECTED,
};

#[test]
#[serial_test::serial(observability_metrics)]
fn phase_zero_commands_keep_origin_and_references() -> TestCaseResult {
    let config = Config {
        cases: 64,
        failure_persistence: None,
        ..Config::default()
    };
    let mut runner = proptest::test_runner::TestRunner::new(config);
    let strategy = (1usize..=4, 1usize..=3, 2usize..=4);
    runner
        .run(&strategy, |(positive_phases, steps, tasks)| {
            let roadmap = zero_origin_roadmap(positive_phases, steps, tasks)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let workspace = create_workspace().expect("workspace fixture should initialize");
            workspace
                .write_target(&roadmap)
                .expect("target should be written");

            check_append(&workspace, positive_phases)?;
            check_insert_phase_after_zero(&workspace, positive_phases)?;
            check_task_edit(&workspace, positive_phases, INSERT_TASK_EDIT)?;
            check_task_edit(&workspace, positive_phases, REPLACE_TASK_EDIT)?;
            check_delete_task(&workspace, positive_phases, tasks)?;
            check_complete(&workspace, positive_phases)?;
            check_insert_before_zero_rejected(&workspace, &roadmap)?;
            Ok(())
        })
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    Ok(())
}

#[test]
fn inserting_zero_phase_before_positive_establishes_origin() -> TestCaseResult {
    let config = Config {
        cases: 64,
        failure_persistence: None,
        ..Config::default()
    };
    let mut runner = proptest::test_runner::TestRunner::new(config);
    let strategy = (1usize..=4, 1usize..=3, 1usize..=4);
    runner
        .run(&strategy, |(positive_phases, steps, tasks)| {
            let roadmap = positive_roadmap(positive_phases, steps, tasks)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let workspace = create_workspace().expect("workspace fixture should initialize");
            workspace
                .write_target(&roadmap)
                .expect("target should be written");
            workspace
                .write_fragment(ZERO_PHASE_FRAGMENT)
                .expect("fragment should be written");

            let output = run_from_args([
                "mapsplice",
                "insert",
                workspace.target.as_str(),
                "1",
                workspace.fragment.as_str(),
            ])
            .expect("inserting phase zero before phase one should succeed")
            .stdout
            .expect("rendered document");

            prop_assert_contains(&output, "## 0. Inserted zero phase")?;
            prop_assert_contains(&output, "## 1. Phase 1")?;
            for phase in 2..=positive_phases {
                prop_assert_contains(&output, &format!("## {phase}. Phase {phase}"))?;
            }
            prop_assert_contains(&output, "- [ ] 0.1.1. Added task. Requires 0.1.1.")?;
            Ok(())
        })
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    Ok(())
}

fn check_append(workspace: &Workspace, positive_phases: usize) -> TestCaseResult {
    workspace
        .write_fragment(ADDED_PHASE)
        .expect("fragment should be written");
    let output = run_edit(&[
        "append",
        workspace.target.as_str(),
        workspace.fragment.as_str(),
    ])
    .expect("append should succeed");
    assert_phase_headings(&output, positive_phases)?;
    let appended = positive_phases + 1;
    prop_assert_contains(&output, &format!("## {appended}. Added phase"))?;
    prop_assert!(
        output.contains("0.1.1. Phase zero task 1-1. Requires 1.1.1."),
        "phase zero task must retain its anchor and rewritten dependency:\n{output}"
    );
    prop_assert_contains(
        &output,
        &format!("- [ ] {appended}.1.1. Added task. Requires {appended}.1.1."),
    )?;
    Ok(())
}

fn check_insert_phase_after_zero(workspace: &Workspace, positive_phases: usize) -> TestCaseResult {
    workspace
        .write_fragment(ADDED_PHASE)
        .expect("fragment should be written");
    let output = run_edit(&[
        "insert",
        "--after",
        workspace.target.as_str(),
        "0",
        workspace.fragment.as_str(),
    ])
    .expect("insert after phase zero should succeed");
    prop_assert_contains(&output, "## 0. Phase 0")?;
    prop_assert_contains(&output, "## 1. Added phase")?;
    for phase in 1..=positive_phases {
        prop_assert_contains(&output, &format!("## {}. Phase {phase}", phase + 1))?;
    }
    prop_assert_contains(&output, "- [ ] 0.1.1. Phase zero task 1-1. Requires 2.1.1.")?;
    prop_assert_contains(&output, "- [ ] 2.1.1. Positive task 1-1. Requires 0.1.1.")?;
    Ok(())
}

fn check_task_edit(
    workspace: &Workspace,
    positive_phases: usize,
    edit: TaskEdit<'_>,
) -> TestCaseResult {
    workspace
        .write_fragment(edit.fragment)
        .expect("fragment should be written");
    let mut args = vec![edit.command];
    if edit.after {
        args.push("--after");
    }
    args.push(workspace.target.as_str());
    args.push(edit.anchor);
    args.push(workspace.fragment.as_str());
    let output = run_edit(&args).expect("task edit under phase zero should succeed");
    assert_phase_headings(&output, positive_phases)?;
    for expected in edit.expected {
        prop_assert_contains(&output, expected)?;
    }
    assert_phase_zero_references(&output)?;
    Ok(())
}

fn check_delete_task(
    workspace: &Workspace,
    positive_phases: usize,
    tasks: usize,
) -> TestCaseResult {
    let output = run_edit(&["delete", workspace.target.as_str(), "0.1.2"])
        .expect("deleting a leaf task under phase zero should succeed");
    assert_phase_headings(&output, positive_phases)?;
    assert_phase_zero_references(&output)?;
    prop_assert!(
        !output.contains("Phase zero task 1-2."),
        "the deleted task must be absent:\n{output}"
    );
    if tasks >= 3 {
        prop_assert_contains(&output, "- [ ] 0.1.2. Phase zero task 1-3.")?;
    }
    Ok(())
}

fn check_complete(workspace: &Workspace, positive_phases: usize) -> TestCaseResult {
    let output = run_edit(&["complete", workspace.target.as_str(), "0.1.1"])
        .expect("completing a task under phase zero should succeed");
    assert_phase_headings(&output, positive_phases)?;
    prop_assert_contains(&output, "- [x] 0.1.1. Phase zero task 1-1. Requires 1.1.1.")?;
    assert_phase_zero_references(&output)?;
    Ok(())
}

fn check_insert_before_zero_rejected(workspace: &Workspace, roadmap: &str) -> TestCaseResult {
    workspace
        .write_fragment(ADDED_PHASE)
        .expect("fragment should be written");
    for in_place in [false, true] {
        let mut args = vec!["mapsplice"];
        if in_place {
            args.push("--in-place");
        }
        args.extend([
            "insert",
            workspace.target.as_str(),
            "0",
            workspace.fragment.as_str(),
        ]);
        let error = run_from_args(args).expect_err("inserting before phase zero must be rejected");
        prop_assert!(
            error.to_string().contains("before phase 0"),
            "rejection must explain that nothing precedes phase zero: {error} \
             (in_place={in_place})"
        );
        prop_assert_eq!(
            workspace.read_target().expect("target should be readable"),
            roadmap.to_owned(),
            "a rejected insert must leave the target byte-identical (in_place={})",
            in_place
        );
    }
    Ok(())
}

fn assert_phase_headings(rendered: &str, positive_phases: usize) -> TestCaseResult {
    prop_assert_contains(rendered, "## 0. Phase 0")?;
    for phase in 1..=positive_phases {
        prop_assert_contains(rendered, &format!("## {phase}. Phase {phase}"))?;
    }
    Ok(())
}

fn assert_phase_zero_references(rendered: &str) -> TestCaseResult {
    prop_assert!(
        rendered.contains("0.1.1. Phase zero task 1-1. Requires 1.1.1."),
        "phase zero task must retain its anchor and rewritten positive dependency:\n{rendered}"
    );
    prop_assert_contains(rendered, "- [ ] 1.1.1. Positive task 1-1. Requires 0.1.1.")?;
    Ok(())
}

fn prop_assert_contains(rendered: &str, needle: &str) -> TestCaseResult {
    prop_assert!(
        rendered.contains(needle),
        "expected `{needle}` in rendered roadmap:\n{rendered}"
    );
    Ok(())
}

fn run_edit(args: &[&str]) -> mapsplice::Result<String> {
    let mut full = vec!["mapsplice"];
    full.extend_from_slice(args);
    run_from_args(full).map(|outcome| outcome.stdout.unwrap_or_default())
}

/// One phase block to render into a generated roadmap.
#[derive(Clone, Copy)]
struct PhaseSpec<'a> {
    /// Phase number rendered in the heading and anchors.
    phase: usize,
    /// Number of steps beneath the phase.
    steps: usize,
    /// Number of tasks beneath each step.
    tasks: usize,
    /// Clause attached to the first task of the phase.
    requires_first: Option<&'a str>,
    /// Title prefix for each generated task.
    prefix: &'a str,
}

fn zero_origin_roadmap(
    positive_phases: usize,
    steps: usize,
    tasks: usize,
) -> Result<String, fmt::Error> {
    let mut document = String::from("# Generated roadmap\n\n");
    push_phase(
        &mut document,
        PhaseSpec {
            phase: 0,
            steps,
            tasks,
            requires_first: Some("Requires 1.1.1."),
            prefix: "Phase zero task",
        },
    )?;
    for phase in 1..=positive_phases {
        push_phase(
            &mut document,
            PhaseSpec {
                phase,
                steps,
                tasks,
                requires_first: (phase == 1).then_some("Requires 0.1.1."),
                prefix: "Positive task",
            },
        )?;
    }
    Ok(document)
}

fn positive_roadmap(
    positive_phases: usize,
    steps: usize,
    tasks: usize,
) -> Result<String, fmt::Error> {
    let mut document = String::from("# Generated roadmap\n\n");
    for phase in 1..=positive_phases {
        push_phase(
            &mut document,
            PhaseSpec {
                phase,
                steps,
                tasks,
                requires_first: None,
                prefix: "Positive task",
            },
        )?;
    }
    Ok(document)
}

fn push_phase(document: &mut String, spec: PhaseSpec<'_>) -> fmt::Result {
    writeln!(document, "## {}. Phase {}\n", spec.phase, spec.phase)?;
    for step in 1..=spec.steps {
        push_step(document, &spec, step)?;
    }
    Ok(())
}

fn push_step(document: &mut String, spec: &PhaseSpec<'_>, step: usize) -> fmt::Result {
    writeln!(
        document,
        "### {}.{step}. Step {}-{step}\n",
        spec.phase, spec.phase
    )?;
    for task in 1..=spec.tasks {
        push_task(document, spec, step, task)?;
    }
    writeln!(document)
}

fn push_task(document: &mut String, spec: &PhaseSpec<'_>, step: usize, task: usize) -> fmt::Result {
    let requires = requires_suffix(spec, step, task);
    writeln!(
        document,
        "- [ ] {}.{step}.{task}. {} {step}-{task}.{requires}",
        spec.phase, spec.prefix
    )
}

fn requires_suffix(spec: &PhaseSpec<'_>, step: usize, task: usize) -> String {
    if step == 1 && task == 1 {
        spec.requires_first
            .map_or_else(String::new, |clause| format!(" {clause}"))
    } else {
        String::new()
    }
}
