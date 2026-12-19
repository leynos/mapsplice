//! Process-level contracts for CLI output channels and write failures.

#![cfg(target_os = "linux")]

use std::{
    io::{self, Write},
    process::{Command, Output, Stdio},
};

use cap_std::{
    ambient_authority,
    fs_utf8::{Dir, OpenOptions},
};

#[path = "support/process.rs"]
mod process;

use process::{
    IsolatedWorkspace,
    TestResult,
    cli_command,
    collect_child_output,
    configure_child,
    isolated_workspace,
    run_cli,
    verify,
    verify_exit_code,
};

#[derive(Clone, Copy)]
enum OutputStream {
    Stdout,
    Stderr,
}

struct FullDeviceCase {
    label: &'static str,
    arguments: &'static [&'static str],
    needs_inputs: bool,
    stream: OutputStream,
}

/// Valid fixture roadmap used to exercise successful command output.
const TARGET_ROADMAP: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
);

/// Valid phase fragment used by append output cases.
const PHASE_FRAGMENT: &str = concat!(
    "## 2. Phase two\n\n",
    "### 2.1. Step two\n\n",
    "- [ ] 2.1.1. Second task.\n",
);

/// Write the valid roadmap and fragment used by successful edit operations.
fn write_valid_inputs(workspace: &IsolatedWorkspace) -> io::Result<()> {
    workspace.directory.write("target.md", TARGET_ROADMAP)?;
    workspace.directory.write("fragment.md", PHASE_FRAGMENT)
}

/// Open Linux's deterministic failing output device through a capability dir.
fn full_device() -> io::Result<Stdio> {
    let device_directory = Dir::open_ambient_dir("/dev", ambient_authority())?;
    device_directory
        .open_with("full", OpenOptions::new().write(true))
        .map(|file| Stdio::from(file.into_std()))
}

fn run_with_full_device(
    workspace: &IsolatedWorkspace,
    arguments: &[&str],
    stream: OutputStream,
) -> io::Result<Output> {
    let mut command = cli_command(workspace, arguments);
    match stream {
        OutputStream::Stdout => command.stdout(full_device()?),
        OutputStream::Stderr => command.stderr(full_device()?),
    };
    collect_child_output(command.spawn()?)
}

#[test]
fn top_level_and_command_help_use_stdout_without_diagnostics() -> TestResult {
    let workspace = isolated_workspace()?;

    for arguments in [&["--help"][..], &["append", "--help"][..]] {
        let output = run_cli(&workspace, arguments)?;
        let stdout = String::from_utf8_lossy(&output.stdout);

        verify_exit_code(&output, 0, "help")?;
        verify(
            stdout.starts_with("Usage:"),
            format!("help stdout was {stdout:?}"),
        )?;
        verify(
            output.stderr.is_empty(),
            format!("help stderr was {:?}", output.stderr),
        )?;
    }
    Ok(())
}

#[test]
fn invalid_input_has_only_a_stderr_diagnostic_and_fails() -> TestResult {
    let workspace = isolated_workspace()?;
    let output = run_cli(&workspace, &["--invalid-option"])?;
    let stderr = String::from_utf8_lossy(&output.stderr);

    verify_exit_code(&output, 1, "invalid input")?;
    verify(output.stdout.is_empty(), "invalid input wrote stdout")?;
    verify(
        stderr.starts_with("error:"),
        format!("invalid-input stderr was {stderr:?}"),
    )?;
    Ok(())
}

#[test]
fn ordinary_command_failures_have_only_a_stderr_diagnostic_and_fail() -> TestResult {
    let workspace = isolated_workspace()?;
    write_valid_inputs(&workspace)?;
    let output = run_cli(&workspace, &["delete", "target.md", "99"])?;
    let stderr = String::from_utf8_lossy(&output.stderr);

    verify_exit_code(&output, 1, "missing-anchor command")?;
    verify(output.stdout.is_empty(), "failed command wrote stdout")?;
    verify(
        stderr.contains("anchor"),
        format!("command diagnostic was {stderr:?}"),
    )?;

    // An anchor the value parser rejects must render the same diagnostic the
    // library reports, rather than a bare parse failure or a panic.
    let invalid_output = run_cli(&workspace, &["delete", "target.md", "not-an-anchor"])?;
    let invalid_stderr = String::from_utf8_lossy(&invalid_output.stderr);
    verify_exit_code(&invalid_output, 1, "invalid-anchor command")?;
    verify(
        invalid_output.stdout.is_empty(),
        "invalid-anchor command wrote stdout",
    )?;
    verify(
        invalid_stderr.contains("invalid roadmap anchor `not-an-anchor`"),
        format!("invalid-anchor diagnostic was {invalid_stderr:?}"),
    )?;
    Ok(())
}

#[test]
fn complete_preview_reports_the_checked_task_on_stdout_only() -> TestResult {
    let workspace = isolated_workspace()?;
    workspace.directory.write("target.md", TARGET_ROADMAP)?;
    let output = run_cli(&workspace, &["complete", "target.md", "1.1.1"])?;
    let stdout = String::from_utf8_lossy(&output.stdout);

    verify_exit_code(&output, 0, "complete preview")?;
    verify(
        stdout.contains("- [x] 1.1.1. First task."),
        format!("complete preview stdout was {stdout:?}"),
    )?;
    verify(
        output.stderr.is_empty(),
        format!("complete preview stderr was {:?}", output.stderr),
    )?;
    Ok(())
}

#[test]
fn complete_phase_anchor_has_only_a_stderr_diagnostic_and_fails() -> TestResult {
    let workspace = isolated_workspace()?;
    workspace.directory.write("target.md", TARGET_ROADMAP)?;
    let output = run_cli(&workspace, &["--in-place", "complete", "target.md", "1"])?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let target = workspace.directory.read_to_string("target.md")?;

    verify_exit_code(&output, 1, "complete phase-anchor command")?;
    verify(
        output.stdout.is_empty(),
        "failed complete command wrote stdout",
    )?;
    verify(
        stderr.contains("only tasks and addendum sub-tasks have checkboxes"),
        format!("complete diagnostic was {stderr:?}"),
    )?;
    verify(
        target == TARGET_ROADMAP,
        "failed complete command rewrote the target",
    )?;
    Ok(())
}

#[test]
fn non_broken_pipe_write_failures_are_reported_and_fail() -> TestResult {
    let cases = [
        FullDeviceCase {
            label: "roadmap output",
            arguments: &["append", "target.md", "fragment.md"],
            needs_inputs: true,
            stream: OutputStream::Stdout,
        },
        FullDeviceCase {
            label: "help output",
            arguments: &["--help"],
            needs_inputs: false,
            stream: OutputStream::Stdout,
        },
        FullDeviceCase {
            label: "argument diagnostic",
            arguments: &["--invalid-option"],
            needs_inputs: false,
            stream: OutputStream::Stderr,
        },
        FullDeviceCase {
            label: "command diagnostic",
            arguments: &["delete", "target.md", "99"],
            needs_inputs: true,
            stream: OutputStream::Stderr,
        },
    ];

    for case in cases {
        verify_full_device_case(&case)?;
    }
    Ok(())
}

/// Run one full-device case and verify the exit code and any required stderr diagnostic.
fn verify_full_device_case(case: &FullDeviceCase) -> TestResult {
    let workspace = isolated_workspace()?;
    if case.needs_inputs {
        write_valid_inputs(&workspace)?;
    }
    let output = run_with_full_device(&workspace, case.arguments, case.stream)?;
    verify_exit_code(&output, 1, case.label)?;
    if matches!(case.stream, OutputStream::Stdout) {
        verify(
            !output.stderr.is_empty(),
            format!(
                "{} write failure should report a stderr diagnostic",
                case.label
            ),
        )?;
    }
    Ok(())
}

/// Start the CLI only after the parent has closed its stdout reader.
fn run_with_closed_stdout(workspace: &IsolatedWorkspace, arguments: &[&str]) -> io::Result<Output> {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg("IFS= read -r _; exec \"$@\"")
        .arg("mapsplice-test-gate")
        .arg(env!("CARGO_BIN_EXE_mapsplice"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    configure_child(&mut command, workspace);
    let mut child = command.spawn()?;
    drop(child.stdout.take());

    let release_result = child.stdin.as_mut().map_or_else(
        || Err(io::Error::other("gated child stdin was not piped")),
        |stdin| stdin.write_all(b"start\n"),
    );
    if let Err(error) = release_result {
        let kill_result = child.kill();
        let reap_result = child.wait();
        return Err(io::Error::other(format!(
            "could not release gated CLI child: {error}; kill: {kill_result:?}; reap: \
             {reap_result:?}"
        )));
    }
    drop(child.stdin.take());
    collect_child_output(child)
}

#[test]
fn broken_stdout_pipes_succeed_for_roadmap_output_and_help() -> TestResult {
    for (arguments, needs_inputs) in [
        (&["append", "target.md", "fragment.md"][..], true),
        (&["--help"][..], false),
    ] {
        let workspace = isolated_workspace()?;
        if needs_inputs {
            write_valid_inputs(&workspace)?;
        }
        let output = run_with_closed_stdout(&workspace, arguments)?;

        verify_exit_code(&output, 0, &format!("closed-pipe command {arguments:?}"))?;
    }
    Ok(())
}
