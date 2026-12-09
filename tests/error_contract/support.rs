//! Shared result helpers for the public error contract cases.

use crate::workspace::TestResult;

/// Return the one-based line and column of the first occurrence of `needle`.
pub(crate) fn line_and_column(source: &str, needle: &str) -> (usize, usize) {
    let line = source
        .lines()
        .position(|line_text| line_text.contains(needle))
        .map_or_else(
            || panic!("fixture should contain {needle:?}"),
            |index| index + 1,
        );
    let column = source
        .lines()
        .nth(line - 1)
        .and_then(|line_text| line_text.find(needle))
        .map_or_else(
            || panic!("fixture line should contain {needle:?}"),
            |index| index + 1,
        );
    (line, column)
}

/// Return the failure from `result`, or an error when it unexpectedly succeeded.
///
/// `clippy::panic_in_result_fn` is denied across the workspace, so a helper that
/// returns `Result` must not unwrap an expected failure.
pub(crate) fn require_error<T, E>(result: Result<T, E>, context: &str) -> TestResult<E> {
    match result {
        Ok(_) => Err(format!("{context}: the operation unexpectedly succeeded").into()),
        Err(error) => Ok(error),
    }
}
