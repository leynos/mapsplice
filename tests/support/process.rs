//! Reusable subprocess isolation helpers for CLI process-level tests.
//!
//! Each test owns a capability-scoped temporary workspace and runs the compiled
//! binary with inherited configuration replaced, so assertions on output
//! channels and exit codes do not depend on the host environment.

use std::{
    error::Error,
    fmt::Display,
    io,
    process::{Child, Command, Output, Stdio},
    time::Duration,
};

use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs_utf8::Dir};
use tempfile::TempDir;
use wait_timeout::ChildExt;

/// Bound each subprocess wait so a regression cannot hang the test suite.
const CHILD_TIMEOUT: Duration = Duration::from_secs(10);

/// Error type used by process-level CLI tests.
pub(crate) type TestResult<T = ()> = Result<T, Box<dyn Error>>;

/// Isolated current directory with capability-scoped fixture files.
pub(crate) struct IsolatedWorkspace {
    /// Capability-scoped directory rooted at the isolated workspace.
    pub(crate) directory: Dir,
    /// UTF-8 path to the isolated workspace directory.
    pub(crate) path: Utf8PathBuf,
    /// Temporary directory retained for the lifetime of the workspace.
    _temporary_directory: TempDir,
}

/// Create a temporary workspace with capability-scoped fixture access.
pub(crate) fn isolated_workspace() -> TestResult<IsolatedWorkspace> {
    let temporary_directory = tempfile::tempdir()?;
    let root = Utf8PathBuf::from_path_buf(temporary_directory.path().to_path_buf())
        .map_err(|path| format!("temporary path is not UTF-8: {}", path.display()))?;
    let root_directory = Dir::open_ambient_dir(&root, ambient_authority())?;
    root_directory.create_dir("workspace")?;
    let path = root.join("workspace");
    let directory = root_directory.open_dir("workspace")?;
    Ok(IsolatedWorkspace {
        directory,
        path,
        _temporary_directory: temporary_directory,
    })
}

/// Replace inherited configuration, locale, colour, and tracing inputs.
pub(crate) fn configure_child(command: &mut Command, workspace: &IsolatedWorkspace) {
    command
        .env_clear()
        .env("HOME", workspace.path.join("home").as_str())
        .env(
            "XDG_CONFIG_HOME",
            workspace.path.join("xdg-config").as_str(),
        )
        .env("CARGO_HOME", workspace.path.join("cargo-home").as_str())
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .env("NO_COLOR", "1")
        .env("CLICOLOR", "0")
        .env("CLICOLOR_FORCE", "0")
        .env("TERM", "dumb")
        .env("RUST_LOG", "off")
        .current_dir(workspace.path.as_std_path());
}

/// Build an isolated invocation of the compiled CLI binary.
pub(crate) fn cli_command(workspace: &IsolatedWorkspace, arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mapsplice"));
    command.args(arguments);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    configure_child(&mut command, workspace);
    command
}

/// Wait for a child, reaping it after a timeout before returning an error.
pub(crate) fn collect_child_output(mut child: Child) -> io::Result<Output> {
    match child.wait_timeout(CHILD_TIMEOUT) {
        Ok(Some(_)) => {}
        Ok(None) => {
            let kill_result = child.kill();
            let reap_result = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    concat!(
                        "CLI child exceeded {timeout:?}; kill: {kill_result:?}; ",
                        "reap: {reap_result:?}"
                    ),
                    timeout = CHILD_TIMEOUT,
                    kill_result = kill_result,
                    reap_result = reap_result,
                ),
            ));
        }
        Err(error) => {
            let kill_result = child.kill();
            let reap_result = child.wait();
            return Err(io::Error::other(format!(
                concat!(
                    "waiting for CLI child failed: {error}; kill: {kill_result:?}; ",
                    "reap: {reap_result:?}"
                ),
                error = error,
                kill_result = kill_result,
                reap_result = reap_result,
            )));
        }
    }
    child.wait_with_output()
}

/// Run a configured CLI command and collect its captured output.
pub(crate) fn run_cli(workspace: &IsolatedWorkspace, arguments: &[&str]) -> io::Result<Output> {
    let child = cli_command(workspace, arguments).spawn()?;
    collect_child_output(child)
}

/// Return a test error when an observed CLI contract is not satisfied.
pub(crate) fn verify(condition: bool, message: impl Display) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.to_string().into())
    }
}

/// Require one process exit code while keeping each output contract distinct.
pub(crate) fn verify_exit_code(output: &Output, expected: i32, operation: &str) -> TestResult {
    verify(
        output.status.code() == Some(expected),
        format!(
            "{operation} exit was {:?}, expected {expected}",
            output.status.code()
        ),
    )
}
