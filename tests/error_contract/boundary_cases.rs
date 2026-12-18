//! Contract cases for the filesystem and export boundaries.
//!
//! These builders reach the failures that belong to `src/fs.rs` and
//! `src/export_command` rather than the roadmap domain, so they are grouped
//! apart from the domain cases. Each returns the same `Contract` record, and
//! the table in the parent module includes them in order.

use camino::Utf8PathBuf;
use mapsplice::{
    CliRequest,
    CommandKind,
    ExportError,
    ExportFormat,
    GlobalOptions,
    MapspliceError,
    parse_anchor,
    run_request,
};

use crate::{
    cases::Contract,
    fixtures::MINIMAL_ROADMAP,
    support::require_error,
    workspace::{TestResult, Workspace, create_workspace},
};

/// Contract for a target file that cannot be read.
pub(crate) fn missing_roadmap_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    let error = require_error(
        run_request(CliRequest {
            global: GlobalOptions::default(),
            target: fixture.target.clone(),
            command: CommandKind::Delete {
                anchor: parse_anchor("1")?,
            },
        }),
        "a missing target must fail",
    )?;
    let display = format!(
        "failed to read `{}`: {}",
        fixture.target,
        std::io::Error::from_raw_os_error(2)
    );
    Ok(Contract {
        name: "missing_roadmap",
        error,
        display,
        class: "io",
        has_source: true,
    })
}

/// Contract for a committed export that cannot be read.
pub(crate) fn missing_committed_export_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(MINIMAL_ROADMAP)?;
    let export = fixture.target.with_file_name("committed.json");
    let error = require_error(
        run_request(CliRequest {
            global: GlobalOptions::default(),
            target: fixture.target.clone(),
            command: CommandKind::Export {
                format: ExportFormat::Json,
                check: Some(export.clone()),
            },
        }),
        "a missing committed export must fail validation",
    )?;
    let display = format!(
        "invalid export `{export}`: failed to read `{export}`: {}",
        std::io::Error::from_raw_os_error(2)
    );
    Ok(Contract {
        name: "missing_committed_export",
        error,
        display,
        class: "invalid_export",
        has_source: false,
    })
}

/// Write a committed export for `source` and return its path.
fn committed_export(fixture: &Workspace, source: &str) -> TestResult<Utf8PathBuf> {
    let stale_target = fixture.target.with_file_name("stale.md");
    fixture.dir.write("stale.md", source)?;
    let outcome = run_request(CliRequest {
        global: GlobalOptions::default(),
        target: stale_target,
        command: CommandKind::Export {
            format: ExportFormat::Json,
            check: None,
        },
    })?;
    let json = outcome
        .stdout
        .ok_or("the export command should write JSON to stdout")?;
    fixture.dir.write("committed.json", json)?;
    Ok(fixture.target.with_file_name("committed.json"))
}

/// Contract for a committed export that differs semantically from the target.
pub(crate) fn drift_contract() -> TestResult<Contract> {
    let fixture = create_workspace()?;
    fixture.write_target(MINIMAL_ROADMAP)?;
    let stale = concat!(
        "## 1. Phase two\n\n",
        "### 1.1. Step one\n\n",
        "- [ ] 1.1.1. First task.\n",
    );
    let export = committed_export(&fixture, stale)?;
    let error = require_error(
        run_request(CliRequest {
            global: GlobalOptions::default(),
            target: fixture.target.clone(),
            command: CommandKind::Export {
                format: ExportFormat::Json,
                check: Some(export.clone()),
            },
        }),
        "a stale committed export must report drift",
    )?;
    let display = format!(
        concat!(
            "export `{export}` differs from roadmap `{target}`:\n",
            "~ phase 1 title: \"Phase two\" -> \"Phase one\"\n",
            "regenerate with `mapsplice export {target} > {export}`"
        ),
        export = export,
        target = fixture.target,
    );
    Ok(Contract {
        name: "export_drift",
        error,
        display,
        class: "export_drift",
        has_source: false,
    })
}

/// Contract for a serialization failure constructed directly.
pub(crate) fn serialization_contract() -> Contract {
    let error = ExportError::Serialization {
        message: "serialization fixture".to_owned(),
    };
    let boundary: MapspliceError = error.into();
    Contract {
        name: "export_serialization",
        error: boundary,
        display: "failed to serialize roadmap export: serialization fixture".to_owned(),
        class: "json_serialization",
        has_source: false,
    }
}
