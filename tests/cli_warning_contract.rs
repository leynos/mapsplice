//! Process-level contracts for edit-time warnings on standard error.

#![cfg(target_os = "linux")]

#[path = "support/process.rs"]
mod process;

use process::{
    TestResult,
    cli_command,
    collect_child_output,
    isolated_workspace,
    run_cli,
    verify,
    verify_exit_code,
};

/// Golden fixture target whose edit produces an anchorless target clause.
const TARGET: &str = include_str!("fixtures/golden/c3_anchorless_requires_warning/target.md");
/// Golden fixture fragment whose inserted task has an anchorless clause.
const FRAGMENT: &str = include_str!("fixtures/golden/c3_anchorless_requires_warning/fragment.md");
/// Golden fixture expected standard output.
const EXPECTED_STDOUT: &str =
    include_str!("fixtures/golden/c3_anchorless_requires_warning/expected.md");

/// Document with one anchorless clause in task 1.1.2, used by the tracing case.
const SINGLE_WARNING_TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task.\n\n",
    "  - Requires none.\n",
);

/// Message shared by the anchorless warning line and the D6 fixtures.
const ANCHORLESS_MESSAGE: &str = "`Requires` clause has no recognizable dependency anchors";

#[test]
fn golden_fixture_writes_exact_stdout_and_warning_stderr() -> TestResult {
    let workspace = isolated_workspace()?;
    workspace.directory.write("target.md", TARGET)?;
    workspace.directory.write("fragment.md", FRAGMENT)?;
    let output = run_cli(&workspace, &["insert", "target.md", "1", "fragment.md"])?;
    verify_exit_code(&output, 0, "warning golden fixture")?;
    let stdout = String::from_utf8(output.stdout)?;
    let stderr = String::from_utf8(output.stderr)?;
    let expected_stderr = format!(
        concat!(
            "fragment.md:5:31: warning: task 1.1.1: {message}\n",
            "target.md:8:27: warning: task 2.1.2 (was 1.1.2): {message}\n"
        ),
        message = ANCHORLESS_MESSAGE,
    );

    verify(
        stdout == EXPECTED_STDOUT,
        format!("warning golden stdout differed\nexpected:\n{EXPECTED_STDOUT}\nactual:\n{stdout}"),
    )?;
    verify(
        stderr == expected_stderr,
        format!("warning golden stderr differed\nexpected:\n{expected_stderr}\nactual:\n{stderr}"),
    )
}

#[test]
fn warn_tracing_emits_code_without_path_and_one_warning_line() -> TestResult {
    let workspace = isolated_workspace()?;
    workspace
        .directory
        .write("target.md", SINGLE_WARNING_TARGET)?;
    let mut command = cli_command(&workspace, &["delete", "target.md", "1.1.1"]);
    command.env("RUST_LOG", "warn");
    let output = collect_child_output(command.spawn()?)?;
    verify_exit_code(&output, 0, "tracing warning case")?;
    let stderr = String::from_utf8(output.stderr)?;
    let lines: Vec<&str> = stderr.lines().collect();
    let expected_warning =
        format!("target.md:10:5: warning: task 1.1.1 (was 1.1.2): {ANCHORLESS_MESSAGE}");

    verify(
        lines.len() == 2,
        format!("expected one tracing line and one warning line, got: {stderr:?}"),
    )?;
    let trace_line = lines.first().copied().unwrap_or_default();
    let warning_line = lines.get(1).copied().unwrap_or_default();
    verify(
        trace_line.contains("warning_code=\"mapsplice::dependency::anchorless_clause\"")
            && trace_line.contains("mapsplice command warning"),
        format!("tracing line missing warning code or message: {trace_line:?}"),
    )?;
    verify(
        !trace_line.contains("target.md"),
        format!("tracing line must omit the file path: {trace_line:?}"),
    )?;
    verify(
        warning_line == expected_warning,
        format!("warning line differed\nexpected: {expected_warning:?}\nactual: {warning_line:?}"),
    )
}
