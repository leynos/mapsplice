//! Property tests for the domain-purity gate's error-ownership rule.
//!
//! The `rstest` cases in the parent module name specific import shapes that the
//! gate must reject or accept. This module states the rule those examples are
//! samples of: a boundary error name is reserved only as a whole identifier,
//! the `error` and `self` members of a `crate::{…}` group are reserved in
//! every position and spelling, and that rule holds under any whitespace
//! around the path separators, which Rust accepts. A generated name that
//! merely contains the reserved text, such as `RoadmapError`, `errors`, or
//! `selfish`, must be accepted, or the gate would ban the domain's own error
//! names.
//!
//! Every case runs the real script against a scratch tree, so the verdict comes
//! from the same `rg` invocation the lint target uses. The case count is kept
//! modest because each case spawns the checker.

use proptest::prelude::*;

use super::purity_verdict;

/// The boundary type names the gate reserves in the roadmap domain.
const BOUNDARY_NAMES: [&str; 2] = ["MapspliceError", "ExportError"];

/// Members of a `crate::{…}` group that the gate reserves in every position.
///
/// `error` reaches the module that defines the boundary errors, and `self`
/// aliases the crate root, which can reach that module through the alias.
const RESERVED_MEMBERS: [&str; 4] = ["error", "error as boundary", "self", "self as boundary"];

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 24,
        .. ProptestConfig::default()
    })]

    #[test]
    fn a_boundary_error_name_is_rejected_only_as_a_whole_identifier(
        prefix in "[A-Za-z0-9_]{0,8}",
        suffix in "[A-Za-z0-9_]{0,8}",
        boundary in proptest::sample::select(BOUNDARY_NAMES.as_slice()),
    ) {
        let name = format!("{prefix}{boundary}{suffix}");
        let source = format!("pub struct {name};\n");
        let accepted = purity_verdict("error.rs", &source)
            .expect("the purity gate should run on a generated source");
        prop_assert_eq!(
            accepted,
            !(prefix.is_empty() && suffix.is_empty()),
            "source was {:?}",
            source
        );
    }

    #[test]
    fn a_reserved_member_is_rejected_in_every_group_position(
        slot in 0usize..3,
        member in proptest::sample::select(RESERVED_MEMBERS.as_slice()),
        // Rust accepts whitespace around a path separator, and a gate that
        // matched only `crate::{` was defeated by `use crate :: { … };`. Generate
        // the spacing so the property covers that spelling rather than leaving
        // it to another review round.
        separator in "[ ]{0,2}::[ ]{0,2}",
        brace_gap in "[ ]{0,2}",
    ) {
        let members: Vec<String> = (0..3)
            .map(|index| {
                if index == slot {
                    member.to_owned()
                } else {
                    format!("member{index}")
                }
            })
            .collect();
        let source = format!("use crate{separator}{{{brace_gap}{}}};\n", members.join(", "));
        let accepted = purity_verdict("error.rs", &source)
            .expect("the purity gate should run on a generated source");
        prop_assert!(!accepted, "the reserved member must be rejected: {source:?}");

        // The same group with the reserved name lengthened must be accepted, so
        // a rejection above is attributable to the reserved name rather than to
        // the generated members.
        let longer = if member.starts_with("self") {
            "selfish"
        } else {
            "errors"
        };
        let replacement = if member.contains(" as ") {
            format!("{longer} as boundary")
        } else {
            longer.to_owned()
        };
        let near_miss = source.replace(member, &replacement);
        let near_miss_accepted = purity_verdict("error.rs", &near_miss)
            .expect("the purity gate should run on a generated source");
        prop_assert!(
            near_miss_accepted,
            "a longer identifier must be accepted: {near_miss:?}"
        );
    }

    #[test]
    fn a_member_path_separator_is_rejected_with_any_spacing(
        slot in 0usize..3,
        gap in "[ ]{0,3}",
    ) {
        // A grouped `error` member followed by a path uses `error :: Result`,
        // and Rust accepts whitespace before the separator. The gate normalizes
        // that spacing, so the member must be rejected whether or not the gap
        // is present.
        let members: Vec<String> = (0..3)
            .map(|index| {
                if index == slot {
                    format!("error{gap}::Result")
                } else {
                    format!("member{index}")
                }
            })
            .collect();
        let source = format!("use crate::{{{}}};\n", members.join(", "));
        let accepted = purity_verdict("error.rs", &source)
            .expect("the purity gate should run on a generated source");
        prop_assert!(
            !accepted,
            "a spaced error path separator must be rejected: {source:?}"
        );
    }

    /// The masker's central invariant over generated input: a boundary name
    /// that sits inside a comment or a string literal is prose, not code, so
    /// the gate must accept it however the prose is filled in. The control
    /// puts the same text on a code line, where it must be rejected, so an
    /// acceptance above is attributable to masking rather than to the pattern
    /// failing to match.
    #[test]
    fn a_boundary_path_inside_masked_content_is_never_rejected(
        // The filler stays clear of the quote, backslash, and newline that
        // would end or alter the masked span, so the generated source stays
        // well formed and the boundary path really sits inside the literal.
        filler in "[A-Za-z0-9 _:{}();.,!?=+/-]{0,24}",
        use_comment in any::<bool>(),
    ) {
        let boundary = "crate::error::Result";
        let masked = if use_comment {
            format!("// {filler} {boundary}\npub fn ok() {{}}\n")
        } else {
            format!("const S: &str = \"{filler} {boundary}\";\npub fn ok() {{}}\n")
        };
        let accepted = purity_verdict("error.rs", &masked)
            .expect("the purity gate should run on a generated source");
        prop_assert!(
            accepted,
            "a boundary path inside masked content must be accepted: {masked:?}"
        );

        // The same path on a code line is a violation, which proves the
        // acceptance above is masking at work.
        let in_code = format!("fn f() -> {boundary} {{ todo!() }}\n");
        let code_accepted = purity_verdict("error.rs", &in_code)
            .expect("the purity gate should run on a generated source");
        prop_assert!(
            !code_accepted,
            "the same path in code must be rejected: {in_code:?}"
        );
    }
}
