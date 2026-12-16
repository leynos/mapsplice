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
#[case::crate_error_type("use crate::MapspliceError;\n", "error.rs", false)]
#[case::export_error_type("use crate::ExportError;\n", "error.rs", false)]
#[case::grouped_boundary_type("use crate::error::{MapspliceError, Result};\n", "error.rs", false)]
#[case::qualified_error_type(
    "pub fn fail() -> crate::MapspliceError { todo!() }\n",
    "error.rs",
    false
)]
#[case::grouped_error_module(
    "use crate::{error::Result, roadmap::RoadmapDocument};\n",
    "error.rs",
    false
)]
#[case::bare_error_module("use crate::{error};\n", "error.rs", false)]
#[case::renamed_error_module("use crate::{error as boundary};\n", "error.rs", false)]
#[case::later_bare_error_module(
    "use crate::{roadmap::RoadmapDocument, error};\n",
    "error.rs",
    false
)]
#[case::error_after_nested_group(
    "use crate::{roadmap::{RoadmapResult}, error as boundary};\n",
    "error.rs",
    false
)]
#[case::aliased_crate_root(
    "use crate as boundary;\nuse boundary::error::Result;\n",
    "error.rs",
    false
)]
#[case::grouped_crate_root_alias(
    "use crate::{self as boundary};\nuse boundary::error::Result;\n",
    "error.rs",
    false
)]
#[case::later_grouped_crate_root_alias(
    "use crate::{roadmap::RoadmapDocument, self as boundary};\nuse boundary::error::Result;\n",
    "error.rs",
    false
)]
#[case::spaced_crate_error_alias(
    "use crate :: error as boundary;\nuse boundary::Result;\n",
    "error.rs",
    false
)]
#[case::spaced_grouped_error("use crate :: { error };\n", "error.rs", false)]
#[case::spaced_grouped_crate_root_alias(
    "use crate :: { self as root };\nuse root::error::Result;\n",
    "error.rs",
    false
)]
#[case::spaced_grouped_error_separator(
    "use crate::{error :: Result as Boundary};\n",
    "error.rs",
    false
)]
#[case::spaced_later_grouped_error_separator(
    "use crate::{roadmap::RoadmapDocument, error :: Result as Boundary};\n",
    "error.rs",
    false
)]
#[case::broken_grouped_error_separator(
    "use crate::{error\n    :: Result as Boundary};\n",
    "error.rs",
    false
)]
#[case::broken_later_grouped_error_separator(
    "use crate::{roadmap::RoadmapDocument, error\n    :: Result as Boundary};\n",
    "error.rs",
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
    "error.rs",
    false
)]
#[case::crate_root_result("use crate::Result;\n", "error.rs", false)]
#[case::grouped_crate_root_result("use crate::{Result, RoadmapDocument};\n", "error.rs", false)]
#[case::written_crate_root_result("fn f() -> crate::Result<()> { todo!() }\n", "error.rs", false)]
#[case::crate_root_result_alias("use crate::{Result as Outcome};\n", "error.rs", false)]
#[case::crate_root_glob("use crate::*;\n", "error.rs", false)]
#[case::glob_then_error_alias(
    "use crate::*;\nuse error::Result as BoundaryResult;\n",
    "error.rs",
    false
)]
#[case::nested_roadmap_error_group(
    "use crate::{roadmap::{RoadmapDocument, error::RoadmapError}};\n",
    "error.rs",
    true
)]
#[case::relative_super_result("use super::Result;\n", "mod.rs", false)]
#[case::relative_super_domain_child("use super::error::RoadmapError;\n", "error.rs", true)]
#[case::relative_super_super_boundary(
    "use super::super::error::RoadmapError;\n",
    "error.rs",
    false
)]
#[case::grouped_unicode_whitespace("use crate::{\u{200e}error};\n", "error.rs", false)]
#[case::macro_matcher_use(
    "macro_rules! m { (use) => {} }\nuse crate::{error};\n",
    "error.rs",
    false
)]
#[case::relative_super_error("use super::error::Result;\n", "mod.rs", false)]
#[case::relative_super_domain("use super::roadmap::RoadmapDocument;\n", "mod.rs", true)]
#[case::raw_error_alias("use crate::{r#error as boundary};\n", "error.rs", false)]
#[case::raw_use_identifier("fn r#use() {}\nuse crate::{error};\n", "error.rs", false)]
#[case::non_ascii_use_identifier("fn éuse() {}\nuse crate::{error};\n", "error.rs", false)]
#[case::unicode_whitespace_before_use("\u{200e}use crate::{error};\n", "error.rs", false)]
#[case::unicode_whitespace_before_domain_use(
    "\u{200e}use crate::roadmap::Document;\n",
    "error.rs",
    true
)]
#[case::non_ascii_lookalike_member("use crate::{erroré};\n", "error.rs", true)]
#[case::longer_member_name("use crate::{errors};\n", "error.rs", true)]
#[case::grouped_super_boundary("use {super::error::RoadmapError};\n", "mod.rs", false)]
// The depth comes from the file's place under `src/roadmap`, not from the
// checkout's location. A `mod.rs` names its directory's module, so
// `ops/mod.rs` (`crate::roadmap::ops`) reaches the crate root with two
// `super` steps, and one step lands on the roadmap module.
#[case::subdirectory_mod_super_boundary("use super::error::RoadmapError;\n", "ops/mod.rs", true)]
#[case::subdirectory_mod_double_super_boundary(
    "use super::super::error::RoadmapError;\n",
    "ops/mod.rs",
    false
)]
// `ops/lookup.rs` is `crate::roadmap::ops::lookup`, so one `super` names
// `crate::roadmap::ops` and two name `crate::roadmap`. Only a three-step chain
// reaches the crate root; the shorter chains stay inside the domain.
#[case::file_one_level_below_relative_super(
    "use super::error::RoadmapError;\n",
    "ops/lookup.rs",
    true
)]
#[case::file_one_level_below_super_boundary(
    "use super::super::super::error::RoadmapError;\n",
    "ops/lookup.rs",
    false
)]
#[case::nested_mod_raw_name("mod r#inner { use super::error::RoadmapError; }\n", "mod.rs", true)]
#[case::nested_mod_unicode_name(
    "mod \u{e9}inner { use super::error::RoadmapError; }\n",
    "mod.rs",
    true
)]
// A grouped `super` inside an inline module must get the same verdict as the
// ungrouped form: the module raises the depth by one, so one `super` stays in
// the domain and two reach the crate root.
#[case::nested_mod_grouped_super_domain(
    "mod inner { use {super::error::RoadmapError}; }\n",
    "mod.rs",
    true
)]
#[case::nested_mod_grouped_super_boundary(
    "mod inner { use {super::super::error::RoadmapError}; }\n",
    "mod.rs",
    false
)]
// An initial `self` names the current module, so `self::super::` descends from
// the same place as a bare `super::` chain, and `self::error` stays the domain.
#[case::initial_self_super_boundary("use self::super::error::Result;\n", "mod.rs", false)]
#[case::initial_self_domain("use self::error::RoadmapError;\n", "mod.rs", true)]
// A nested group combines each member with the parent path, so
// `super::{super::error}` reaches the root as the flattened form does.
#[case::nested_super_group_boundary("use super::{super::error::Result};\n", "anchor.rs", false)]
#[case::nested_super_group_domain("use super::{error::RoadmapError};\n", "anchor.rs", true)]
// `$crate` names the defining crate's root inside a macro transcriber.
#[case::macro_crate_boundary(
    "macro_rules! m { () => { use $crate::{error as boundary}; } }\n",
    "error.rs",
    false
)]
#[case::macro_crate_domain(
    "macro_rules! m { () => { use $crate::roadmap::{error}; } }\n",
    "error.rs",
    true
)]
// A raw identifier does not change the name, so a qualified `crate::r#error`
// path is the crate-root module just as `crate::error` is.
#[case::raw_qualified_boundary(
    "fn f() -> crate::r#error::Result<()> { todo!() }\n",
    "error.rs",
    false
)]
#[case::macro_matcher_use_token(
    "macro_rules! m { (use token) => {} }\nuse crate::{error};\n",
    "error.rs",
    false
)]
#[case::macro_metavariable_use(
    "macro_rules! m { ($use:ident) => {} }\nuse crate::{error};\n",
    "error.rs",
    false
)]
#[case::spaced_macro_metavariable(
    "macro_rules! m { ($ use:ident) => {} }\nuse crate::{error};\n",
    "error.rs",
    false
)]
#[case::module_nested_boundary_import(
    "mod inner {use crate::{error as boundary};}\n",
    "error.rs",
    false
)]
#[case::module_nested_domain_import(
    "mod inner {use crate::roadmap::Document;}\n",
    "error.rs",
    true
)]
#[case::unicode_use_continuation("fn useé() {}\nuse crate::{error};\n", "error.rs", false)]
#[case::raw_identifier_domain("use crate::roadmap::{r#error};\n", "error.rs", true)]
#[case::prefix_free_group("use {crate::{error}};\n", "error.rs", false)]
#[case::nested_prefix_free_group("use crate::{{error}};\n", "error.rs", false)]
#[case::prefix_free_domain_group("use {crate::roadmap::{error}};\n", "error.rs", true)]
#[case::domain_error_path(
    "use crate::roadmap::error::{RoadmapError, RoadmapResult};\n",
    "error.rs",
    true
)]
#[case::nested_domain_error_path(
    "use crate::{roadmap::error::RoadmapError, roadmap::RoadmapDocument};\n",
    "error.rs",
    true
)]
#[case::nested_error_group("use crate::{roadmap::{error::RoadmapError}};\n", "error.rs", true)]
#[case::nested_renamed_error(
    "use crate::{roadmap::RoadmapDocument, roadmap::{error as nested}};\n",
    "error.rs",
    true
)]
#[case::longer_boundary_name("pub struct MapspliceErrorKind;\n", "error.rs", true)]
#[case::longer_export_name("pub struct ExportErrors;\n", "error.rs", true)]
#[case::unrelated_error_module("mod errors { pub struct Marker; }\n", "error.rs", true)]
fn a_domain_source_naming_a_boundary_error_has_the_expected_verdict(
    #[case] source: &str,
    #[case] file: &str,
    #[case] should_accept: bool,
) -> TestResult {
    if should_accept {
        assert_accepted(file, source)
    } else {
        assert_rejected(file, source)
    }
}
