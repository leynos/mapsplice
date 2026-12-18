//! Definition precedence when a replacement fragment defines the same label.
//!
//! Replacing a step or phase rescues the section's standalone definitions so
//! surviving citations keep their source. When the fragment supplies its own
//! definition for a label, the fragment's copy wins; these cases pin that the
//! rescued copy is dropped and repeated replacements do not accumulate copies.

use super::*;

/// Assert `needle` does not appear in the command output.
fn assert_absent(output: &str, needle: &str) {
    assert!(
        !output.contains(needle),
        "unexpected {needle:?} in output:\n{output}"
    );
}

/// Assert `output` carries exactly `expected` definitions for `[^1]`.
fn assert_definition_count(output: &str, expected: usize) {
    let count = output.matches("[^1]:").count();
    assert_eq!(
        count, expected,
        "expected {expected} definition(s) for [^1], got {count}:\n{output}"
    );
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
