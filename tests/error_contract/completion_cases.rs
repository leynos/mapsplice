//! Contract cases for completion failures reached through `run_request`.
//!
//! Completion bypasses `apply_command`, so its two domain failures are observed
//! through the public request entry point: a phase anchor has no checkbox, and
//! a suffix that cannot be placed must fail closed. The builders live beside,
//! rather than inside, the main table so every test file stays under the
//! repository's size limit.

use mapsplice::{CliRequest, CommandKind, GlobalOptions, parse_anchor, run_request};

use crate::{
    cases::Contract,
    fixtures::{MINIMAL_ROADMAP, ONE_DETAIL_TARGET, UNSAFE_COMPLETION_TARGET},
    support::{line_and_column, require_error},
    workspace::{TestResult, create_workspace},
};

/// Contract for completing a phase anchor, which has no checkbox.
pub(crate) fn unsupported_anchor_level_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(MINIMAL_ROADMAP)?;
    let anchor = parse_anchor("1")?;
    let error = require_error(
        run_request(CliRequest {
            global: GlobalOptions::default(),
            target: fixture.target.clone(),
            command: CommandKind::Complete {
                anchor,
                suffix: None,
                detail: None,
            },
        }),
        "completing a phase anchor must fail",
    )?;
    Ok(Contract {
        name: "unsupported_anchor_level",
        error,
        // Main's completion work now attaches the heading's location, so the
        // diagnostic carries its `line N, column M:` prefix.
        display: concat!(
            "line 1, column 4: cannot complete phase anchor `1`: ",
            "only tasks and addendum sub-tasks have checkboxes"
        )
        .to_owned(),
        class: "unsupported_anchor_level",
        has_source: false,
    })
}

/// Contract for a suffix that cannot be placed without rewriting the title.
pub(crate) fn unsafe_completion_edit_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(UNSAFE_COMPLETION_TARGET)?;
    let anchor = parse_anchor("1.1.1")?;
    let error = require_error(
        run_request(CliRequest {
            global: GlobalOptions::default(),
            target: fixture.target.clone(),
            command: CommandKind::Complete {
                anchor,
                suffix: Some("[done.](https://example.org)".to_owned()),
                detail: None,
            },
        }),
        "a suffix that cannot be placed must fail closed",
    )?;
    Ok(Contract {
        name: "unsafe_completion_edit",
        error,
        display: concat!(
            "cannot complete item `1.1.1` safely: ",
            "the suffix cannot be placed without rewriting the title"
        )
        .to_owned(),
        class: "unsafe_completion_edit",
        has_source: false,
    })
}

/// Contract for a detail ordinal past the item's unnumbered detail count.
pub(crate) fn detail_out_of_range_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(ONE_DETAIL_TARGET)?;
    let anchor = parse_anchor("1.1.1")?;
    let error = require_error(
        run_request(CliRequest {
            global: GlobalOptions::default(),
            target: fixture.target.clone(),
            command: CommandKind::Complete {
                anchor,
                suffix: None,
                detail: Some(2),
            },
        }),
        "an out-of-range detail ordinal must fail",
    )?;
    // The diagnostic carries the item's own source location, which points at
    // the task title inside the checkbox line, then the wrapped variant's
    // message. Pin the whole thing so a dropped prefix or a changed count
    // fails here.
    let (line, column) = line_and_column(ONE_DETAIL_TARGET, "A task.");
    Ok(Contract {
        name: "detail_out_of_range",
        error,
        display: format!(
            "line {line}, column {column}: anchor `1.1.1` has unnumbered checkbox detail count 1; \
             detail 2 cannot be addressed"
        ),
        class: "detail_out_of_range",
        has_source: false,
    })
}
