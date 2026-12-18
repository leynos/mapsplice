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

#[path = "error_contract/boundary_cases.rs"]
mod boundary_cases;
#[path = "error_contract/cases.rs"]
mod cases;

#[path = "error_contract/completion_cases.rs"]
mod completion_cases;

#[path = "error_contract/fixtures.rs"]
mod fixtures;

#[path = "error_contract/support.rs"]
mod support;

use std::error::Error as _;

use cases::contracts;
use mapsplice::{MapspliceError, RoadmapError};

/// The scenarios the table must cover, by name.
///
/// A bare count would pass if a scenario were dropped and another added, so the
/// names are pinned instead. A new scenario is added here with its case.
const REQUIRED_SCENARIOS: [&str; 18] = [
    "invalid_anchor",
    "located_invalid_roadmap",
    "unlocated_invalid_roadmap",
    "markdown",
    "level_mismatch",
    "append_level_mismatch",
    "missing_fragment",
    "unexpected_fragment",
    "anchor_not_found",
    "unsupported_anchor_level",
    "detail_out_of_range",
    "unsafe_completion_edit",
    "dangling_dependency",
    "renderer_failure",
    "missing_roadmap",
    "missing_committed_export",
    "export_drift",
    "export_serialization",
];

/// Every public failure keeps its exact display, class, and source contract.
#[test]
fn public_error_contract_is_stable() {
    let contracts = contracts().expect("the contract table should build");
    for required in REQUIRED_SCENARIOS {
        assert!(
            contracts.iter().any(|contract| contract.name == required),
            "the contract table must cover `{required}`"
        );
    }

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
        if contract.name == "detail_out_of_range" {
            assert!(
                matches!(
                    contract.error,
                    MapspliceError::Roadmap(RoadmapError::DetailOutOfRange { requested: 2, .. })
                ),
                "detail_out_of_range must wrap the DetailOutOfRange variant"
            );
        }
    }
}
