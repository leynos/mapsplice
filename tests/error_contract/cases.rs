//! Public failure scenarios and their expected diagnostic contract.
//!
//! Each builder obtains a failure through public behaviour, converts it into
//! `MapspliceError` at the boundary, and records the exact `Display` text, the
//! stable class, and whether a typed source is present. The table lets the
//! contract test run unchanged before and after the domain error split.

use mapsplice::{
    CliRequest,
    CommandKind,
    GlobalOptions,
    MapspliceError,
    RoadmapError,
    RoadmapOperation,
    apply_command,
    parse_anchor,
    parse_fragment,
    parse_roadmap,
    render_roadmap,
    run_request,
};

use crate::{
    boundary_cases::{
        drift_contract,
        missing_committed_export_contract,
        missing_roadmap_contract,
        serialization_contract,
    },
    completion_cases::{
        detail_out_of_range_contract,
        unsafe_completion_edit_contract,
        unsupported_anchor_level_contract,
    },
    fixtures::{
        DANGLING_TARGET,
        MINIMAL_ROADMAP,
        NESTED_NUMBERED_DETAIL,
        PHASE_FRAGMENT,
        RENDER_FAILURE_TARGET,
        TASK_FRAGMENT,
    },
    support::{line_and_column, require_error},
    workspace::{TestResult, create_workspace},
};

/// One expected diagnostic triple for a public failure scenario.
pub(crate) struct Contract {
    /// Scenario name used in assertion diagnostics.
    pub(crate) name: &'static str,
    /// Error converted to the CLI-boundary type.
    pub(crate) error: MapspliceError,
    /// Exact expected `Display` output.
    pub(crate) display: String,
    /// Exact expected stable class.
    pub(crate) class: &'static str,
    /// Whether the error exposes a typed source.
    pub(crate) has_source: bool,
}

/// Contract for an invalid anchor rejected by the public parser.
fn invalid_anchor_contract() -> TestResult<Contract> {
    let error = require_error(
        parse_anchor("not.an.anchor"),
        "invalid anchors must be rejected",
    )?;
    let boundary: MapspliceError = error.into();
    Ok(Contract {
        name: "invalid_anchor",
        error: boundary,
        display: "invalid roadmap anchor `not.an.anchor`".to_owned(),
        class: "invalid_anchor",
        has_source: false,
    })
}

/// Contract for an unlocated roadmap grammar failure.
fn unlocated_invalid_roadmap_contract() -> TestResult<Contract> {
    let error = require_error(
        parse_roadmap(""),
        "an empty document must not parse as a roadmap",
    )?;
    let boundary: MapspliceError = error.into();
    Ok(Contract {
        name: "unlocated_invalid_roadmap",
        error: boundary,
        display: "roadmap must contain at least one numbered phase".to_owned(),
        class: "invalid_roadmap",
        has_source: false,
    })
}

/// Contract for a roadmap grammar failure that carries a source location.
fn located_invalid_roadmap_contract() -> TestResult<Contract> {
    let error = require_error(
        parse_roadmap(NESTED_NUMBERED_DETAIL),
        "nested numbered details must be rejected during parsing",
    )?;
    let boundary: MapspliceError = error.into();
    Ok(Contract {
        name: "located_invalid_roadmap",
        error: boundary,
        display: concat!(
            "line 7, column 5: numbered checkbox details are not valid beneath a checkbox ",
            "detail"
        )
        .to_owned(),
        class: "invalid_roadmap",
        has_source: false,
    })
}

/// Contract for a parser failure surfaced directly by the public variant.
fn markdown_contract() -> Contract {
    let error = RoadmapError::Markdown {
        message: "parser fixture".to_owned(),
    };
    let boundary: MapspliceError = error.into();
    Contract {
        name: "markdown",
        error: boundary,
        display: "failed to parse markdown: parser fixture".to_owned(),
        class: "markdown",
        has_source: false,
    }
}

/// Contract for a command that requires a fragment but receives none.
fn missing_fragment_contract() -> TestResult<Contract> {
    let mut roadmap = parse_roadmap(MINIMAL_ROADMAP)?;
    let error = require_error(
        apply_command(&mut roadmap, RoadmapOperation::Append, None),
        "append without a fragment must fail",
    )?;
    let boundary: MapspliceError = error.into();
    Ok(Contract {
        name: "missing_fragment",
        error: boundary,
        display: "command `append` requires a fragment file".to_owned(),
        class: "missing_fragment",
        has_source: false,
    })
}

/// Contract for an unexpected fragment constructed directly.
fn unexpected_fragment_contract() -> Contract {
    let error = RoadmapError::UnexpectedFragment { command: "delete" };
    let boundary: MapspliceError = error.into();
    Contract {
        name: "unexpected_fragment",
        error: boundary,
        display: "command `delete` does not accept a fragment file".to_owned(),
        class: "unexpected_fragment",
        has_source: false,
    }
}

/// Contract for appending a fragment at the wrong structural level.
fn append_level_mismatch_contract() -> TestResult<Contract> {
    let mut roadmap = parse_roadmap(MINIMAL_ROADMAP)?;
    let fragment = parse_fragment(TASK_FRAGMENT)?;
    let error = require_error(
        apply_command(&mut roadmap, RoadmapOperation::Append, Some(fragment)),
        "append must reject task-level content",
    )?;
    let boundary: MapspliceError = error.into();
    Ok(Contract {
        name: "append_level_mismatch",
        error: boundary,
        display: "cannot append task content; append expects phase content".to_owned(),
        class: "append_level_mismatch",
        has_source: false,
    })
}

/// Contract for inserting a fragment whose level differs from the anchor.
fn level_mismatch_contract() -> TestResult<Contract> {
    let mut roadmap = parse_roadmap(MINIMAL_ROADMAP)?;
    let anchor = parse_anchor("1")?;
    let fragment = parse_fragment(TASK_FRAGMENT)?;
    let error = require_error(
        apply_command(
            &mut roadmap,
            RoadmapOperation::Insert {
                anchor,
                after: true,
            },
            Some(fragment),
        ),
        "insert must reject a fragment at the wrong level",
    )?;
    let boundary: MapspliceError = error.into();
    Ok(Contract {
        name: "level_mismatch",
        error: boundary,
        display: "cannot use task content with phase anchor `1`".to_owned(),
        class: "level_mismatch",
        has_source: false,
    })
}

/// Contract for an operation whose anchor is absent.
fn anchor_not_found_contract() -> TestResult<Contract> {
    let mut roadmap = parse_roadmap(MINIMAL_ROADMAP)?;
    let anchor = parse_anchor("9")?;
    let error = require_error(
        apply_command(&mut roadmap, RoadmapOperation::Delete { anchor }, None),
        "delete must reject an absent anchor",
    )?;
    let boundary: MapspliceError = error.into();
    Ok(Contract {
        name: "anchor_not_found",
        error: boundary,
        display: "anchor `9` was not found in the target roadmap".to_owned(),
        class: "anchor_not_found",
        has_source: false,
    })
}

/// Contract for a located dangling dependency reached through `run_request`.
fn dangling_dependency_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(DANGLING_TARGET)?;
    fixture.write_fragment(PHASE_FRAGMENT)?;
    let error = require_error(
        run_request(CliRequest {
            global: GlobalOptions::default(),
            target: fixture.target.clone(),
            command: CommandKind::Append {
                fragment: fixture.fragment.clone(),
            },
        }),
        "an unresolved dependency must fail the splice",
    )?;
    let (line, column) = line_and_column(DANGLING_TARGET, "99.1.1");
    let display = format!(
        concat!(
            "line {0}, column {1}: dependency anchor `99.1.1` was not found in the ",
            "target roadmap"
        ),
        line, column
    );
    Ok(Contract {
        name: "dangling_dependency",
        error,
        display,
        class: "dangling_dependency",
        has_source: false,
    })
}

/// Contract for an inline node the rewrite renderer rejects.
fn renderer_failure_contract() -> TestResult<Contract> {
    let roadmap = parse_roadmap(RENDER_FAILURE_TARGET)?;
    let error = require_error(
        render_roadmap(&roadmap),
        "the renderer must reject an image node",
    )?;
    let (line, column) = line_and_column(RENDER_FAILURE_TARGET, "![unsupported]");
    let display = format!(
        "line {line}, column {column}: unsupported inline node `image` in rendered roadmap"
    );
    let boundary: MapspliceError = error.into();
    Ok(Contract {
        name: "renderer_failure",
        error: boundary,
        display,
        class: "invalid_roadmap",
        has_source: false,
    })
}

/// Build the full contract table.
pub(crate) fn contracts() -> TestResult<Vec<Contract>> {
    Ok(vec![
        invalid_anchor_contract()?,
        unlocated_invalid_roadmap_contract()?,
        located_invalid_roadmap_contract()?,
        markdown_contract(),
        missing_fragment_contract()?,
        unexpected_fragment_contract(),
        append_level_mismatch_contract()?,
        level_mismatch_contract()?,
        anchor_not_found_contract()?,
        unsupported_anchor_level_contract()?,
        detail_out_of_range_contract()?,
        unsafe_completion_edit_contract()?,
        dangling_dependency_contract()?,
        renderer_failure_contract()?,
        missing_roadmap_contract()?,
        missing_committed_export_contract()?,
        drift_contract()?,
        serialization_contract(),
    ])
}
