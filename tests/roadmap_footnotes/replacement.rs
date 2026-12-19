//! Definition precedence when a replacement fragment defines the same label.
//!
//! Replacing a step or phase rescues the section's standalone definitions so
//! surviving citations keep their source. When the fragment supplies its own
//! definition for a label, the fragment's copy wins and the rescued copy is
//! dropped, while non-conflicting nested definitions survive in their original
//! order. Repeated replacements must not accumulate copies.

use super::*;

/// Assert `needle` does not appear in the command output.
fn assert_absent(output: &str, needle: &str) {
    assert!(
        !output.contains(needle),
        "unexpected {needle:?} in output:\n{output}"
    );
}

/// Assert `output` carries exactly `expected` definitions for `label`.
fn assert_definition_count_for(output: &str, label: &str, expected: usize) {
    let opener = format!("[{label}]:");
    let count = output.matches(&opener).count();
    assert_eq!(
        count, expected,
        "expected {expected} definition(s) for {label}, got {count}:\n{output}"
    );
}

/// Assert `output` carries a standalone line equal to `expected`.
fn assert_exact_line(output: &str, expected: &str) {
    assert!(
        output.lines().any(|line| line == expected),
        "expected a line {expected:?} in output:\n{output}"
    );
}

/// Assert `output` carries exactly `expected` definitions for `[^1]`.
fn assert_definition_count(output: &str, expected: usize) {
    assert_definition_count_for(output, "^1", expected);
}

/// Replacing a step lets the fragment's definition win over the rescued copy.
///
/// The fragment supplies `[^1]` again. Keeping the rescued copy would place it
/// first, so the author's edited definition would never bind a citation under
/// GFM's first-definition-wins rule and every replacement would add another
/// copy.
#[rstest]
fn replacing_a_step_with_a_definition_uses_the_fragment_copy(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: Old definition.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^1]\n",
    ))?;
    test_workspace.write_fragment(concat!(
        "### 9.9. Replacement step\n\n",
        "- [ ] 9.9.1. Replacement task.[^1]\n\n",
        "[^1]: New definition.\n",
    ))?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "[^1]: New definition.");
    assert_absent(&output, "[^1]: Old definition.");
    assert_definition_count(&output, 1);
    assert_contains(&output, "- [ ] 1.2.1. Task two.[^1]");
    Ok(())
}

/// Replacing a phase lets the fragment's definition win over the rescued copy.
#[rstest]
fn replacing_a_phase_with_a_definition_uses_the_fragment_copy(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: Old definition.\n\n",
        "## 2. Survivor phase\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^1]\n",
    ))?;
    test_workspace.write_fragment(concat!(
        "## 9. Replacement phase\n\n",
        "### 9.1. Replacement step\n\n",
        "- [ ] 9.1.1. Replacement task.[^1]\n\n",
        "[^1]: New definition.\n",
    ))?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "[^1]: New definition.");
    assert_absent(&output, "[^1]: Old definition.");
    assert_definition_count(&output, 1);
    Ok(())
}

/// Repeated replacements must not accumulate copies of the same definition.
#[rstest]
fn repeated_replacements_keep_one_definition_for_the_label(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: Original definition.\n",
    ))?;

    for replacement in ["Second definition.", "Third definition."] {
        test_workspace.write_fragment(&format!(
            concat!(
                "### 9.9. Replacement step\n\n",
                "- [ ] 9.9.1. Replacement task.[^1]\n\n",
                "[^1]: {replacement}\n",
            ),
            replacement = replacement
        ))?;
        run_from_args([
            "mapsplice",
            "--in-place",
            "replace",
            test_workspace.target.as_str(),
            "1.1",
            test_workspace.fragment.as_str(),
        ])?;
        let written = test_workspace.dir.read_to_string("target.md")?;
        assert_contains(&written, &format!("[^1]: {replacement}"));
        assert_definition_count(&written, 1);
    }
    let written = test_workspace.dir.read_to_string("target.md")?;
    assert_absent(&written, "Original definition.");
    assert_absent(&written, "Second definition.");
    Ok(())
}

/// Replacing a section keeps a non-conflicting outer definition when only a
/// nested definition collides with the fragment.
///
/// The rescued `[^outer]` definition contains `[^n]`, which the fragment
/// replaces. Dropping the whole outer subtree would orphan the surviving
/// `[^outer]` citation, so only the nested definition is removed and the outer
/// definition survives. Its preserved bytes are discarded because they still
/// contain the removed nested definition, so the outer definition re-renders
/// canonically.
#[rstest]
fn replacing_a_step_keeps_the_outer_definition_when_only_a_nested_label_collides(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^outer]\n\n",
        "[^outer]: Outer cites [^n].\n\n",
        "    [^n]: Old nested definition.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^outer]\n",
    ))?;
    test_workspace.write_fragment(concat!(
        "### 9.9. Replacement step\n\n",
        "- [ ] 9.9.1. Replacement task.[^n]\n\n",
        "[^n]: New nested definition.\n",
    ))?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "[^outer]: Outer cites [^n].");
    assert_contains(&output, "[^n]: New nested definition.");
    assert_absent(&output, "Old nested definition.");
    assert_definition_count_for(&output, "^n", 1);
    assert_definition_count_for(&output, "^outer", 1);
    Ok(())
}

/// Replacing a step whose outer definition collides keeps a non-conflicting
/// nested definition for a surviving citation.
///
/// The fragment replaces `[^outer]`, so the rescued outer copy is dropped, but
/// its non-conflicting `[^n]` definition must survive to keep binding the
/// citation in the surviving step.
#[rstest]
fn replacing_a_step_keeps_a_non_conflicting_nested_definition(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^outer]\n\n",
        "[^outer]: Old outer definition.\n\n",
        "    [^n]: Nested source.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^n]\n",
    ))?;
    test_workspace.write_fragment(concat!(
        "### 9.9. Replacement step\n\n",
        "- [ ] 9.9.1. Replacement task.[^outer]\n\n",
        "[^outer]: New outer definition.\n",
    ))?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "[^outer]: New outer definition.");
    assert_absent(&output, "Old outer definition.");
    assert_exact_line(&output, "[^n]: Nested source.");
    assert_contains(&output, "- [ ] 1.2.1. Task two.[^n]");
    assert_definition_count_for(&output, "^outer", 1);
    assert_definition_count_for(&output, "^n", 1);
    Ok(())
}

/// Replacing a phase whose outer definition collides keeps a non-conflicting
/// nested definition for a surviving citation.
#[rstest]
fn replacing_a_phase_keeps_a_non_conflicting_nested_definition(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^outer]\n\n",
        "[^outer]: Old outer definition.\n\n",
        "    [^n]: Nested source.\n\n",
        "## 2. Survivor phase\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^n]\n",
    ))?;
    test_workspace.write_fragment(concat!(
        "## 9. Replacement phase\n\n",
        "### 9.1. Replacement step\n\n",
        "- [ ] 9.1.1. Replacement task.[^outer]\n\n",
        "[^outer]: New outer definition.\n",
    ))?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "[^outer]: New outer definition.");
    assert_absent(&output, "Old outer definition.");
    assert_exact_line(&output, "[^n]: Nested source.");
    assert_contains(&output, "- [ ] 2.1.1. Task two.[^n]");
    assert_definition_count_for(&output, "^outer", 1);
    assert_definition_count_for(&output, "^n", 1);
    Ok(())
}

/// Replacing a step keeps a promoted definition ahead of a later duplicate.
///
/// The fragment replaces `[^drop]`, whose nested `[^x]` precedes the surviving
/// `[^x]` under `[^keep]`. Splitting the promoted definition out after
/// `[^keep]` would reverse the two definitions and rebind `[^x]` to the later
/// source.
#[rstest]
fn replacing_a_step_preserves_promoted_definition_precedence(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^keep]\n\n",
        "[^keep]: Keep.\n\n",
        "    [^drop]: Old.\n\n",
        "        [^x]: First source.\n\n",
        "    [^x]: Second source.\n\n",
        "### 1.2. Survivor step\n\n",
        "- [ ] 1.2.1. Task two.[^x]\n",
    ))?;
    test_workspace.write_fragment(concat!(
        "### 9.9. Replacement step\n\n",
        "- [ ] 9.9.1. Replacement task.[^drop]\n\n",
        "[^drop]: New drop.\n",
    ))?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "[^drop]: New drop.");
    assert_absent(&output, "[^drop]: Old.");
    assert_contains(&output, "- [ ] 1.2.1. Task two.[^x]");
    assert_appears_before(&output, "[^x]: First source.", "[^x]: Second source.")?;
    assert_definition_count_for(&output, "^keep", 1);
    assert_definition_count_for(&output, "^drop", 1);
    assert_definition_count_for(&output, "^x", 2);
    Ok(())
}

/// Replacing a phase keeps a promoted definition ahead of a later duplicate.
#[rstest]
fn replacing_a_phase_preserves_promoted_definition_precedence(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^keep]\n\n",
        "[^keep]: Keep.\n\n",
        "    [^drop]: Old.\n\n",
        "        [^x]: First source.\n\n",
        "    [^x]: Second source.\n\n",
        "## 2. Survivor phase\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^x]\n",
    ))?;
    test_workspace.write_fragment(concat!(
        "## 9. Replacement phase\n\n",
        "### 9.1. Replacement step\n\n",
        "- [ ] 9.1.1. Replacement task.[^drop]\n\n",
        "[^drop]: New drop.\n",
    ))?;

    let output = run_from_args([
        "mapsplice",
        "replace",
        test_workspace.target.as_str(),
        "1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "[^drop]: New drop.");
    assert_absent(&output, "[^drop]: Old.");
    assert_contains(&output, "- [ ] 2.1.1. Task two.[^x]");
    assert_appears_before(&output, "[^x]: First source.", "[^x]: Second source.")?;
    assert_definition_count_for(&output, "^keep", 1);
    assert_definition_count_for(&output, "^drop", 1);
    assert_definition_count_for(&output, "^x", 2);
    Ok(())
}
