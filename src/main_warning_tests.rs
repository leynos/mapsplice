//! Tests for warning emission, tracing, and failure silence in the binary.

use std::{
    io::{self, Write},
    process::ExitCode,
    sync::{Arc, Mutex},
};

use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs_utf8::Dir};
use mapsplice::{RunOutcome, run_from_args};

use super::{diagnostic_tracing_tests::SharedWriter, emit_outcome_with};

/// Document whose task 1.1.2 body carries an anchorless `Requires` clause.
const ANCHORLESS_TARGET: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "- [ ] 1.1.2. Second task.\n\n",
    "  - Requires none.\n",
);

/// In-memory writer that fails every write with a chosen error kind.
struct FailingWriter(io::ErrorKind);

impl Write for FailingWriter {
    fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(self.0, "writer failed"))
    }

    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

/// Build a successful delete outcome carrying one anchorless warning.
fn anchorless_outcome() -> Result<(RunOutcome, String), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let root = Utf8PathBuf::from_path_buf(temp.path().to_path_buf())
        .map_err(|path| format!("temporary path is not UTF-8: {}", path.display()))?;
    let dir = Dir::open_ambient_dir(&root, ambient_authority())?;
    dir.write("target.md", ANCHORLESS_TARGET)?;
    let target = root.join("target.md");
    let outcome = run_from_args([
        "mapsplice".to_owned(),
        "delete".to_owned(),
        target.to_string(),
        "1.1.1".to_owned(),
    ])?;
    Ok((outcome, target.to_string()))
}

/// Run `action` under a capturing subscriber and return its result and trace.
fn with_captured_tracing<T>(action: impl FnOnce() -> T) -> (T, Vec<u8>) {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(SharedWriter(Arc::clone(&captured)))
        .finish();
    let result = tracing::subscriber::with_default(subscriber, action);
    let trace = captured
        .lock()
        .map_or_else(|_| Vec::new(), |guard| guard.clone());
    (result, trace)
}

#[test]
fn warning_is_traced_by_code_without_path() {
    let (outcome, target) = anchorless_outcome().expect("anchorless outcome should be built");
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let (exit_code, trace_bytes) =
        with_captured_tracing(|| emit_outcome_with(&outcome, &mut stdout, &mut stderr));

    assert_eq!(
        exit_code,
        ExitCode::SUCCESS,
        "warning outcome should succeed"
    );
    let rendered = String::from_utf8(stdout).expect("stdout should be UTF-8");
    assert!(
        rendered.contains("- [ ] 1.1.1. Second task."),
        "stdout should carry the renumbered roadmap: {rendered}"
    );
    let stderr_text = String::from_utf8(stderr).expect("stderr should be UTF-8");
    assert_eq!(
        stderr_text.lines().count(),
        1,
        "stderr should contain exactly one warning line: {stderr_text:?}"
    );
    assert!(
        stderr_text.contains(":10:5: warning: task 1.1.1 (was 1.1.2): "),
        "warning line should follow the D6 format: {stderr_text:?}"
    );
    let trace_output = String::from_utf8(trace_bytes).expect("trace should be UTF-8");
    assert!(
        trace_output.contains("warning_code=\"mapsplice::dependency::anchorless_clause\""),
        "trace omitted the stable warning code: {trace_output:?}"
    );
    assert!(
        trace_output.contains("mapsplice command warning"),
        "trace omitted the static warning message: {trace_output:?}"
    );
    assert!(
        !trace_output.contains(&target),
        "trace must omit the warning path: {trace_output:?}"
    );
}

#[test]
fn non_pipe_stdout_failure_suppresses_warnings() {
    let (outcome, _) = anchorless_outcome().expect("anchorless outcome should be built");
    let mut stdout = FailingWriter(io::ErrorKind::PermissionDenied);
    let mut stderr = Vec::new();
    let (exit_code, trace_bytes) =
        with_captured_tracing(|| emit_outcome_with(&outcome, &mut stdout, &mut stderr));

    assert_eq!(
        exit_code,
        ExitCode::FAILURE,
        "non-pipe stdout failure should fail"
    );
    let stderr_text = String::from_utf8(stderr).expect("stderr should be UTF-8");
    assert_eq!(
        stderr_text, "writer failed\n",
        "stderr should carry only the stdout failure diagnostic"
    );
    let trace_output = String::from_utf8(trace_bytes).expect("trace should be UTF-8");
    assert!(
        trace_output.contains("error_class=\"stdout\""),
        "trace should record the stdout failure: {trace_output:?}"
    );
    assert!(
        !trace_output.contains("warning_code"),
        "stdout failure must not trace a warning: {trace_output:?}"
    );
}

#[test]
fn closed_pipe_stdout_still_writes_warnings() {
    let (outcome, _) = anchorless_outcome().expect("anchorless outcome should be built");
    let mut stdout = FailingWriter(io::ErrorKind::BrokenPipe);
    let mut stderr = Vec::new();
    let exit_code = emit_outcome_with(&outcome, &mut stdout, &mut stderr);

    assert_eq!(
        exit_code,
        ExitCode::SUCCESS,
        "closed pipe should still succeed"
    );
    let stderr_text = String::from_utf8(stderr).expect("stderr should be UTF-8");
    assert!(
        stderr_text.contains(":10:5: warning: task 1.1.1 (was 1.1.2): "),
        "closed pipe should still write the warning: {stderr_text:?}"
    );
}
