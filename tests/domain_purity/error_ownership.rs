//! Error-ownership verdicts for domain sources.
//!
//! The domain returns its own error type. Naming the crate-wide command error,
//! the export-contract error, or the module that defines them would make the
//! domain depend on the boundaries that convert it, which is the dependency
//! direction the gate exists to prevent. Each case is one source and its
//! expected verdict; the spacing and masking variants live beside the other
//! source shapes.

use rstest::rstest;

use super::{TestResult, assert_accepted, assert_rejected};

// The domain returns its own error type. Naming the crate-wide command error,
// the export-contract error, or the module that defines them would make the
// domain depend on the boundaries that convert it, which is the dependency
// direction the gate exists to prevent.
#[rstest]
#[case::crate_error_type("use crate::MapspliceError;\n", false)]
#[case::export_error_type("use crate::ExportError;\n", false)]
#[case::grouped_boundary_type("use crate::error::{MapspliceError, Result};\n", false)]
#[case::qualified_error_type("pub fn fail() -> crate::MapspliceError { todo!() }\n", false)]
#[case::grouped_error_module("use crate::{error::Result, roadmap::RoadmapDocument};\n", false)]
#[case::bare_error_module("use crate::{error};\n", false)]
#[case::renamed_error_module("use crate::{error as boundary};\n", false)]
#[case::later_bare_error_module("use crate::{roadmap::RoadmapDocument, error};\n", false)]
#[case::error_after_nested_group(
    "use crate::{roadmap::{RoadmapResult}, error as boundary};\n",
    false
)]
#[case::aliased_crate_root("use crate as boundary;\nuse boundary::error::Result;\n", false)]
#[case::grouped_crate_root_alias(
    "use crate::{self as boundary};\nuse boundary::error::Result;\n",
    false
)]
#[case::later_grouped_crate_root_alias(
    "use crate::{roadmap::RoadmapDocument, self as boundary};\nuse boundary::error::Result;\n",
    false
)]
#[case::spaced_crate_error_alias("use crate :: error as boundary;\nuse boundary::Result;\n", false)]
#[case::spaced_grouped_error("use crate :: { error };\n", false)]
#[case::spaced_grouped_crate_root_alias(
    "use crate :: { self as root };\nuse root::error::Result;\n",
    false
)]
#[case::spaced_grouped_error_separator("use crate::{error :: Result as Boundary};\n", false)]
#[case::spaced_later_grouped_error_separator(
    "use crate::{roadmap::RoadmapDocument, error :: Result as Boundary};\n",
    false
)]
#[case::broken_grouped_error_separator("use crate::{error\n    :: Result as Boundary};\n", false)]
#[case::broken_later_grouped_error_separator(
    "use crate::{roadmap::RoadmapDocument, error\n    :: Result as Boundary};\n",
    false
)]
// A `//` inside a string literal must not start a comment. If comments are
// masked before strings, the string's tail is treated as a comment and the
// following import is hidden inside the unterminated string.
#[case::url_string_before_broken_separator(
    concat!(
        "const URL: &str = \"https://example.org\";\n",
        "use crate::{error\n    ::Result as Boundary};\n",
        "const MARKER: &str = \"marker\";\n",
    ),
    false
)]
#[case::crate_root_result("use crate::Result;\n", false)]
#[case::grouped_crate_root_result("use crate::{Result, RoadmapDocument};\n", false)]
#[case::written_crate_root_result("fn f() -> crate::Result<()> { todo!() }\n", false)]
#[case::crate_root_result_alias("use crate::{Result as Outcome};\n", false)]
#[case::crate_root_glob("use crate::*;\n", false)]
#[case::glob_then_error_alias("use crate::*;\nuse error::Result as BoundaryResult;\n", false)]
#[case::nested_roadmap_error_group(
    "use crate::{roadmap::{RoadmapDocument, error::RoadmapError}};\n",
    true
)]
#[case::relative_super_result("use super::Result;\n", false)]
#[case::relative_super_error("use super::error::ExportError;\n", false)]
#[case::prefix_free_group("use {crate::{error}};\n", false)]
#[case::nested_prefix_free_group("use crate::{{error}};\n", false)]
#[case::prefix_free_domain_group("use {crate::roadmap::{error}};\n", true)]
#[case::domain_error_path("use crate::roadmap::error::{RoadmapError, RoadmapResult};\n", true)]
#[case::nested_domain_error_path(
    "use crate::{roadmap::error::RoadmapError, roadmap::RoadmapDocument};\n",
    true
)]
#[case::nested_error_group("use crate::{roadmap::{error::RoadmapError}};\n", true)]
#[case::nested_renamed_error(
    "use crate::{roadmap::RoadmapDocument, roadmap::{error as nested}};\n",
    true
)]
#[case::longer_boundary_name("pub struct MapspliceErrorKind;\n", true)]
#[case::longer_export_name("pub struct ExportErrors;\n", true)]
#[case::unrelated_error_module("mod errors { pub struct Marker; }\n", true)]
fn a_domain_source_naming_a_boundary_error_has_the_expected_verdict(
    #[case] source: &str,
    #[case] should_accept: bool,
) -> TestResult {
    if should_accept {
        assert_accepted("error.rs", source)
    } else {
        assert_rejected("error.rs", source)
    }
}
