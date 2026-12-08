//! Contract tests for the public error diagnostics.
//!
//! These tests pin the `Display` text, the stable `class()` string, and the
//! presence of a typed `source()` for every public failure scenario. They are
//! written against the public behaviour of the library and convert each error
//! into `MapspliceError` at the boundary, so the same table passes before and
//! after the roadmap-domain error split and proves that the split preserves the
//! observable contract.

#[path = "support/workspace.rs"]
mod workspace;

use std::error::Error as _;

use camino::Utf8PathBuf;
use mapsplice::{
    CliRequest,
    CommandKind,
    ExportError,
    GlobalOptions,
    MapspliceError,
    RoadmapOperation,
    apply_command,
    parse_anchor,
    parse_fragment,
    parse_roadmap,
    render_roadmap,
    run_from_args,
    run_request,
};
use workspace::{TestResult, Workspace, create_workspace};

/// A minimal valid roadmap used by scenarios that need a target document.
const MINIMAL_ROADMAP: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
);

/// A phase fragment accepted by append.
const PHASE_FRAGMENT: &str = concat!(
    "## 2. Phase two\n\n",
    "### 2.1. Step two\n\n",
    "- [ ] 2.1.1. Second task.\n",
);

/// A task fragment used to provoke a level mismatch.
const TASK_FRAGMENT: &str = "- [ ] 9.1.1. Task.\n";

/// A roadmap whose task body carries an unresolved dependency.
const DANGLING_TARGET: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task. Requires 99.1.1.\n",
);

/// A roadmap rejected during parsing: a numbered checkbox nested under another
/// checkbox detail.
const NESTED_NUMBERED_DETAIL: &str = concat!(
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. Parent task.\n",
    "  - [ ] Unnumbered detail.\n",
    "    - [ ] 1.1.1.1. Nested numbered detail.\n",
);

/// The renderer-failure golden fixture.
const RENDER_FAILURE_TARGET: &str =
    include_str!("fixtures/golden/f5_render_failure_in_place/target.md");

/// One expected diagnostic triple for a public failure scenario.
struct Contract {
    /// Scenario name used in assertion diagnostics.
    name: &'static str,
    /// Error converted to the CLI-boundary type.
    error: MapspliceError,
    /// Exact expected `Display` output.
    display: String,
    /// Exact expected stable class.
    class: &'static str,
    /// Whether the error exposes a typed source.
    has_source: bool,
}

impl Contract {
    /// Convert a scenario error at the boundary and record its expectation.
    fn new<E: Into<MapspliceError>>(
        name: &'static str,
        error: E,
        display: String,
        class: &'static str,
        has_source: bool,
    ) -> Self {
        let boundary: MapspliceError = error.into();
        Self {
            name,
            error: boundary,
            display,
            class,
            has_source,
        }
    }
}

/// Return the one-based line and column of the first occurrence of `needle`.
fn line_and_column(source: &str, needle: &str) -> (usize, usize) {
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

/// Contract for an invalid anchor rejected by the public parser.
fn invalid_anchor_contract() -> Contract {
    let error = parse_anchor("not.an.anchor").expect_err("invalid anchors must be rejected");
    Contract::new(
        "invalid_anchor",
        error,
        "invalid roadmap anchor `not.an.anchor`".to_owned(),
        "invalid_anchor",
        false,
    )
}

/// Contract for an unlocated roadmap grammar failure.
fn unlocated_invalid_roadmap_contract() -> Contract {
    let error = parse_roadmap("").expect_err("an empty document must not parse as a roadmap");
    Contract::new(
        "unlocated_invalid_roadmap",
        error,
        "roadmap must contain at least one numbered phase".to_owned(),
        "invalid_roadmap",
        false,
    )
}

/// Contract for a roadmap grammar failure that carries a source location.
fn located_invalid_roadmap_contract() -> Contract {
    let error = parse_roadmap(NESTED_NUMBERED_DETAIL)
        .expect_err("nested numbered details must be rejected during parsing");
    Contract::new(
        "located_invalid_roadmap",
        error,
        concat!(
            "line 7, column 5: numbered checkbox details are not valid beneath a checkbox ",
            "detail"
        )
        .to_owned(),
        "invalid_roadmap",
        false,
    )
}

/// Contract for a parser failure surfaced directly by the public variant.
fn markdown_contract() -> Contract {
    let error = MapspliceError::Markdown {
        message: "parser fixture".to_owned(),
    };
    Contract::new(
        "markdown",
        error,
        "failed to parse markdown: parser fixture".to_owned(),
        "markdown",
        false,
    )
}

/// Contract for a command that requires a fragment but receives none.
fn missing_fragment_contract() -> TestResult<Contract> {
    let mut roadmap = parse_roadmap(MINIMAL_ROADMAP)?;
    let error = apply_command(&mut roadmap, RoadmapOperation::Append, None)
        .expect_err("append without a fragment must fail");
    Ok(Contract::new(
        "missing_fragment",
        error,
        "command `append` requires a fragment file".to_owned(),
        "missing_fragment",
        false,
    ))
}

/// Contract for an unexpected fragment constructed directly.
fn unexpected_fragment_contract() -> Contract {
    let error = MapspliceError::UnexpectedFragment { command: "delete" };
    Contract::new(
        "unexpected_fragment",
        error,
        "command `delete` does not accept a fragment file".to_owned(),
        "unexpected_fragment",
        false,
    )
}

/// Contract for appending a fragment at the wrong structural level.
fn append_level_mismatch_contract() -> TestResult<Contract> {
    let mut roadmap = parse_roadmap(MINIMAL_ROADMAP)?;
    let fragment = parse_fragment(TASK_FRAGMENT)?;
    let error = apply_command(&mut roadmap, RoadmapOperation::Append, Some(fragment))
        .expect_err("append must reject task-level content");
    Ok(Contract::new(
        "append_level_mismatch",
        error,
        "cannot append task content; append expects phase content".to_owned(),
        "append_level_mismatch",
        false,
    ))
}

/// Contract for inserting a fragment whose level differs from the anchor.
fn level_mismatch_contract() -> TestResult<Contract> {
    let mut roadmap = parse_roadmap(MINIMAL_ROADMAP)?;
    let anchor = parse_anchor("1")?;
    let fragment = parse_fragment(TASK_FRAGMENT)?;
    let error = apply_command(
        &mut roadmap,
        RoadmapOperation::Insert {
            anchor,
            after: true,
        },
        Some(fragment),
    )
    .expect_err("insert must reject a fragment at the wrong level");
    Ok(Contract::new(
        "level_mismatch",
        error,
        "cannot use task content with phase anchor `1`".to_owned(),
        "level_mismatch",
        false,
    ))
}

/// Contract for an operation whose anchor is absent.
fn anchor_not_found_contract() -> TestResult<Contract> {
    let mut roadmap = parse_roadmap(MINIMAL_ROADMAP)?;
    let anchor = parse_anchor("9")?;
    let error = apply_command(&mut roadmap, RoadmapOperation::Delete { anchor }, None)
        .expect_err("delete must reject an absent anchor");
    Ok(Contract::new(
        "anchor_not_found",
        error,
        "anchor `9` was not found in the target roadmap".to_owned(),
        "anchor_not_found",
        false,
    ))
}

/// Contract for a located dangling dependency reached through `run_request`.
fn dangling_dependency_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(DANGLING_TARGET)?;
    fixture.write_fragment(PHASE_FRAGMENT)?;
    let error = run_request(CliRequest {
        global: GlobalOptions::default(),
        target: fixture.target.clone(),
        command: CommandKind::Append {
            fragment: fixture.fragment.clone(),
        },
    })
    .expect_err("an unresolved dependency must fail the splice");
    let (line, column) = line_and_column(DANGLING_TARGET, "99.1.1");
    let display = format!(
        "line {line}, column {column}: dependency anchor `99.1.1` was not found in the target \
         roadmap"
    );
    Ok(Contract::new(
        "dangling_dependency",
        error,
        display,
        "dangling_dependency",
        false,
    ))
}

/// Contract for an inline node the rewrite renderer rejects.
fn renderer_failure_contract() -> TestResult<Contract> {
    let roadmap = parse_roadmap(RENDER_FAILURE_TARGET)?;
    let error = render_roadmap(&roadmap).expect_err("the renderer must reject an image node");
    let (line, column) = line_and_column(RENDER_FAILURE_TARGET, "![unsupported]");
    let display = format!(
        "line {line}, column {column}: unsupported inline node `image` in rendered roadmap"
    );
    Ok(Contract::new(
        "renderer_failure",
        error,
        display,
        "invalid_roadmap",
        false,
    ))
}

/// Contract for a target file that cannot be read.
fn missing_roadmap_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    let error = run_from_args(["mapsplice", "delete", fixture.target.as_str(), "1"])
        .expect_err("a missing target must fail");
    let display = format!(
        "failed to read `{}`: {}",
        fixture.target,
        std::io::Error::from_raw_os_error(2)
    );
    Ok(Contract::new("missing_roadmap", error, display, "io", true))
}

/// Contract for a committed export that cannot be read.
fn missing_committed_export_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(MINIMAL_ROADMAP)?;
    let export = fixture.target.with_file_name("committed.json");
    let error = run_from_args([
        "mapsplice",
        "export",
        "--check",
        export.as_str(),
        fixture.target.as_str(),
    ])
    .expect_err("a missing committed export must fail validation");
    let display = format!(
        "invalid export `{export}`: failed to read `{export}`: {}",
        std::io::Error::from_raw_os_error(2)
    );
    Ok(Contract::new(
        "missing_committed_export",
        error,
        display,
        "invalid_export",
        false,
    ))
}

/// Write a committed export for `source` and return its path.
fn committed_export(fixture: &Workspace, source: &str) -> TestResult<Utf8PathBuf> {
    let stale_target = fixture.target.with_file_name("stale.md");
    fixture.dir.write("stale.md", source)?;
    let outcome = run_from_args(["mapsplice", "export", stale_target.as_str()])?;
    let json = outcome
        .stdout
        .ok_or_else(|| "the export command should write JSON to stdout")?;
    fixture.dir.write("committed.json", json)?;
    Ok(fixture.target.with_file_name("committed.json"))
}

/// Contract for a committed export that differs semantically from the target.
fn drift_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(MINIMAL_ROADMAP)?;
    let stale = concat!(
        "## 1. Phase two\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n",
    );
    let export = committed_export(&fixture, stale)?;
    let error = run_from_args([
        "mapsplice",
        "export",
        "--check",
        export.as_str(),
        fixture.target.as_str(),
    ])
    .expect_err("a stale committed export must report drift");
    let display = format!(
        concat!(
            "export `{export}` differs from roadmap `{target}`:\n",
            "~ phase 1 title: \"Phase two\" -> \"Phase one\"\n",
            "regenerate with `mapsplice export {target} > {export}`"
        ),
        export = export,
        target = fixture.target,
    );
    Ok(Contract::new(
        "export_drift",
        error,
        display,
        "export_drift",
        false,
    ))
}

/// Contract for a serialization failure constructed directly.
fn serialization_contract() -> Contract {
    let error = ExportError::Serialization {
        message: "serialization fixture".to_owned(),
    };
    Contract::new(
        "export_serialization",
        error,
        "failed to serialize roadmap export: serialization fixture".to_owned(),
        "json_serialization",
        false,
    )
}

/// Build the full contract table.
fn contracts() -> TestResult<Vec<Contract>> {
    Ok(vec![
        invalid_anchor_contract(),
        unlocated_invalid_roadmap_contract(),
        located_invalid_roadmap_contract(),
        markdown_contract(),
        missing_fragment_contract()?,
        unexpected_fragment_contract(),
        append_level_mismatch_contract()?,
        level_mismatch_contract()?,
        anchor_not_found_contract()?,
        dangling_dependency_contract()?,
        renderer_failure_contract()?,
        missing_roadmap_contract()?,
        missing_committed_export_contract()?,
        drift_contract()?,
        serialization_contract(),
    ])
}

/// Every public failure keeps its exact display, class, and source contract.
#[test]
fn public_error_contract_is_stable() -> TestResult {
    let contracts = contracts()?;
    assert!(
        contracts.len() >= 15,
        "the contract table must cover every scenario, got {} cases",
        contracts.len()
    );

    for contract in contracts {
        assert_eq!(
            contract.error.to_string(),
            contract.display,
            "{}: the displayed diagnostic changed",
            contract.name
        );
        assert_eq!(
            contract.error.class(),
            contract.class,
            "{}: the stable error class changed",
            contract.name
        );
        assert_eq!(
            contract.error.source().is_some(),
            contract.has_source,
            "{}: the typed source presence changed",
            contract.name
        );
    }
    Ok(())
}
