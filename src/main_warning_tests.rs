//! Tests for warning emission, tracing, and failure silence in the binary.

use std::{
    fmt::Debug,
    io::{self, Write},
    process::ExitCode,
    sync::{Arc, Mutex},
};

use camino::Utf8PathBuf;
use cap_std::{ambient_authority, fs_utf8::Dir};
use mapsplice::{RunOutcome, run_from_args};
use rstest::{fixture, rstest};

use super::{diagnostic_tracing_tests::SharedWriter, emit_outcome_with};

/// Result type used by warning-emission tests.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Return an error when `condition` is false.
fn require(condition: bool, message: impl Into<String>) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into().into())
    }
}

/// Return an error when `actual` differs from `expected`.
fn require_eq<T: Debug + PartialEq>(actual: &T, expected: &T, context: &str) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{context}: expected {expected:?}, got {actual:?}").into())
    }
}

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

/// Writer that accepts bytes but fails on flush with a chosen error kind.
struct FlushFailingWriter(io::ErrorKind);

impl Write for FlushFailingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> { Ok(buffer.len()) }

    fn flush(&mut self) -> io::Result<()> { Err(io::Error::new(self.0, "flush failed")) }
}

/// Shared event log for ordering buffered stdout writes against warnings.
#[derive(Clone)]
struct SharedLog(Arc<Mutex<Vec<String>>>);

/// Writer that records each write and flush against a shared event log.
struct LoggingWriter {
    /// Shared event log recording writes and flushes.
    log: SharedLog,
    /// Stream name recorded with each event.
    tag: &'static str,
}

impl Write for LoggingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let mut events = self
            .log
            .0
            .lock()
            .map_err(|_| io::Error::other("event log was poisoned"))?;
        events.push(format!(
            "{0}:write:{1}",
            self.tag,
            String::from_utf8_lossy(buffer)
        ));
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut events = self
            .log
            .0
            .lock()
            .map_err(|_| io::Error::other("event log was poisoned"))?;
        events.push(format!("{}:flush", self.tag));
        Ok(())
    }
}

/// Build a successful delete outcome carrying one anchorless warning.
#[fixture]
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

/// Which stream operation fails in emission tests.
#[derive(Clone, Copy, Debug)]
enum FailureStage {
    /// The stream rejects `write_all`.
    Write,
    /// The stream accepts writes but rejects `flush`.
    Flush,
}

/// Emit `outcome` through a writer that fails at `stage` with `kind`.
fn emit_with_failure(
    outcome: &RunOutcome,
    stage: FailureStage,
    kind: io::ErrorKind,
) -> Result<(ExitCode, String, Vec<u8>), Box<dyn std::error::Error>> {
    let mut stdout: Box<dyn Write> = match stage {
        FailureStage::Write => Box::new(FailingWriter(kind)),
        FailureStage::Flush => Box::new(FlushFailingWriter(kind)),
    };
    let mut stderr = Vec::new();
    let (exit_code, trace_bytes) =
        with_captured_tracing(|| emit_outcome_with(outcome, &mut stdout, &mut stderr));
    Ok((exit_code, String::from_utf8(stderr)?, trace_bytes))
}

#[rstest]
fn warning_is_traced_by_code_without_path(
    anchorless_outcome: Result<(RunOutcome, String), Box<dyn std::error::Error>>,
) -> TestResult {
    let (outcome, target) = anchorless_outcome?;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let (exit_code, trace_bytes) =
        with_captured_tracing(|| emit_outcome_with(&outcome, &mut stdout, &mut stderr));

    require_eq(
        &exit_code,
        &ExitCode::SUCCESS,
        "warning outcome should succeed",
    )?;
    let rendered = String::from_utf8(stdout)?;
    require(
        rendered.contains("- [ ] 1.1.1. Second task."),
        format!("stdout should carry the renumbered roadmap: {rendered}"),
    )?;
    let stderr_text = String::from_utf8(stderr)?;
    require_eq(
        &stderr_text.lines().count(),
        &1,
        &format!("stderr should contain exactly one warning line: {stderr_text:?}"),
    )?;
    require(
        stderr_text.contains(":10:5: warning: task 1.1.1 (was 1.1.2): "),
        format!("warning line should follow the D6 format: {stderr_text:?}"),
    )?;
    let trace_output = String::from_utf8(trace_bytes)?;
    require(
        trace_output.contains("warning_code=\"mapsplice::dependency::anchorless_clause\""),
        format!("trace omitted the stable warning code: {trace_output:?}"),
    )?;
    require(
        trace_output.contains("mapsplice command warning"),
        format!("trace omitted the static warning message: {trace_output:?}"),
    )?;
    require(
        !trace_output.contains(&target),
        format!("trace must omit the warning path: {trace_output:?}"),
    )?;
    Ok(())
}

#[rstest]
#[case::write_failure(FailureStage::Write, "writer failed\n")]
#[case::flush_failure(FailureStage::Flush, "flush failed\n")]
fn non_pipe_stdout_failure_suppresses_warnings(
    anchorless_outcome: Result<(RunOutcome, String), Box<dyn std::error::Error>>,
    #[case] stage: FailureStage,
    #[case] expected_stderr: &str,
) -> TestResult {
    let (outcome, _) = anchorless_outcome?;
    let (exit_code, stderr_text, trace_bytes) =
        emit_with_failure(&outcome, stage, io::ErrorKind::PermissionDenied)?;

    require_eq(
        &exit_code,
        &ExitCode::FAILURE,
        "non-pipe stdout failure should fail",
    )?;
    require(
        stderr_text == expected_stderr,
        format!("stderr should carry only the stdout failure diagnostic: {stderr_text:?}"),
    )?;
    let trace_output = String::from_utf8(trace_bytes)?;
    require(
        trace_output.contains("error_class=\"stdout\""),
        format!("trace should record the stdout failure: {trace_output:?}"),
    )?;
    require(
        !trace_output.contains("warning_code"),
        format!("stdout failure must not trace a warning: {trace_output:?}"),
    )?;
    Ok(())
}

#[rstest]
#[case::write_failure(FailureStage::Write)]
#[case::flush_failure(FailureStage::Flush)]
fn closed_pipe_stdout_still_writes_warnings(
    anchorless_outcome: Result<(RunOutcome, String), Box<dyn std::error::Error>>,
    #[case] stage: FailureStage,
) -> TestResult {
    let (outcome, _) = anchorless_outcome?;
    let (exit_code, stderr_text, _) =
        emit_with_failure(&outcome, stage, io::ErrorKind::BrokenPipe)?;

    require_eq(
        &exit_code,
        &ExitCode::SUCCESS,
        "closed pipe should still succeed",
    )?;
    require(
        stderr_text.contains(":10:5: warning: task 1.1.1 (was 1.1.2): "),
        format!("closed pipe should still write the warning: {stderr_text:?}"),
    )?;
    Ok(())
}

#[rstest]
fn buffered_stdout_flushes_before_warnings(
    anchorless_outcome: Result<(RunOutcome, String), Box<dyn std::error::Error>>,
) -> TestResult {
    let (outcome, _) = anchorless_outcome?;
    let log = SharedLog(Arc::new(Mutex::new(Vec::new())));
    let mut stdout = io::BufWriter::with_capacity(
        4_096,
        LoggingWriter {
            log: log.clone(),
            tag: "stdout",
        },
    );
    let mut stderr = LoggingWriter {
        log: log.clone(),
        tag: "stderr",
    };
    let exit_code = emit_outcome_with(&outcome, &mut stdout, &mut stderr);

    require_eq(
        &exit_code,
        &ExitCode::SUCCESS,
        "buffered stdout should succeed",
    )?;
    let events = log
        .0
        .lock()
        .map_err(|_| io::Error::other("event log was poisoned"))?;
    let stdout_write = events
        .iter()
        .position(|event| event.starts_with("stdout:write:"));
    let stdout_flush = events.iter().position(|event| event == "stdout:flush");
    let stderr_write = events
        .iter()
        .position(|event| event.starts_with("stderr:write:"));
    require(
        matches!(
            (stdout_write, stdout_flush, stderr_write),
            (Some(write), Some(flush), Some(warning)) if write < flush && flush < warning
        ),
        format!("stdout should be written and flushed before warnings: {events:?}"),
    )?;
    Ok(())
}
