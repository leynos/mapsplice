//! Definition-rescue precedence when sections are deleted or replaced.
//!
//! GFM binds a citation to the *first* definition carrying its label, so a
//! rescued definition must keep its original position relative to the surviving
//! section's own definitions. These tests pin that ordering for step deletion,
//! phase deletion, and for a definition moved between two merged task lists.

use super::*;

/// Rescuing a definition must keep its precedence over a duplicate label.
///
/// GFM resolves a citation to the *first* definition with its label. The doomed
/// step's definition came first, so after deletion it must still precede the
/// survivor's same-label definition; otherwise the surviving citation would
/// silently point at different content. Both survivor positions are checked,
/// because a step renders its body before its trailing blocks: a survivor
/// definition in the body would otherwise win.
#[rstest]
#[case::survivor_definition_trailing(concat!(
    "### 1.2. Survivor step\n\n",
    "- [ ] 1.2.1. Task two.[^1]\n\n",
    "[^1]: The later definition.\n",
))]
#[case::survivor_definition_body(concat!(
    "### 1.2. Survivor step\n\n",
    "[^1]: The later definition.\n\n",
    "- [ ] 1.2.1. Task two.[^1]\n",
))]
fn rescued_definition_keeps_its_precedence(
    workspace: TestResult<Workspace>,
    #[case] survivor: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&format!(
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Doomed step\n\n",
            "- [ ] 1.1.1. Task one.\n\n",
            "[^1]: The earlier definition.\n\n",
            "{}"
        ),
        survivor
    ))?;

    let output = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1.1"])?
        .stdout
        .unwrap_or_default();

    let earlier = output
        .find("[^1]: The earlier definition.")
        .ok_or("the rescued definition must survive")?;
    let later = output
        .find("[^1]: The later definition.")
        .ok_or("the survivor's own definition must survive")?;
    if earlier >= later {
        return Err(format!("the earlier definition must keep precedence, got:\n{output}").into());
    }
    Ok(())
}

/// A definition nested in a list survives a rewrite that changes that list.
///
/// The containing task-body list is re-rendered when a dependency anchor in it
/// is renumbered, so the nested definition passes through the canonical
/// renderer. It must survive with its content intact and only the anchor moved.
///
/// This case deliberately does **not** assert byte preservation. Preservation
/// is tracked per top-level block, so a definition nested inside a block that
/// itself changes is re-rendered canonically and a non-canonical spelling would
/// lose its spacing. `a_task_body_definition_keeps_its_bytes` pins the case
/// that does preserve, and the nested case is tracked as a known limitation.
#[rstest]
fn a_nested_definition_survives_a_changed_list(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  - Body bullet. Requires 1.1.2.\n\n",
        "    [^n]: Nested citation.\n\n",
        "- [ ] 1.1.2. Task two.\n",
    ))?;
    test_workspace.write_fragment("- [ ] 9.9.9. Inserted task.\n")?;

    let output = run_from_args([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_exact(
        &output,
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Inserted task.\n",
            "- [ ] 1.1.2. Task one.\n\n",
            "  - Body bullet. Requires 1.1.3.\n\n",
            "    [^n]: Nested citation.\n",
            "- [ ] 1.1.3. Task two.\n",
        ),
        "insert",
    )
}

/// A definition that owns its own block keeps its exact bytes.
///
/// Preservation is recorded per top-level block, so a definition written as its
/// own block is untouched by a rewrite of a sibling list. The spacing here is
/// deliberately non-canonical — three spaces after the colon, which the
/// canonical renderer would collapse to one — so a regression that discarded the
/// preserved source for this block would change the output.
///
/// The nested variant above is the contrasting case: a definition *inside* a
/// block that changes is re-rendered, and its spacing is not preserved.
#[rstest]
fn a_task_body_definition_keeps_its_bytes(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  - Body bullet. Requires 1.1.2.\n\n",
        "  [^n]:   Nested citation.\n\n",
        "- [ ] 1.1.2. Task two.\n",
    ))?;
    test_workspace.write_fragment("- [ ] 9.9.9. Inserted task.\n")?;

    let output = run_from_args([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    assert_contains(&output, "[^n]:   Nested citation.");
    assert_contains(&output, "Requires 1.1.3.");
    Ok(())
}

/// A phase's rescued definition must keep precedence over a later duplicate.
///
/// A phase renders its body and steps before its trailing blocks, so a rescued
/// definition parked in `trailing` would sit *after* a same-label definition in
/// the surviving phase, and the citation would silently rebind. The rescued
/// text must come first.
#[rstest]
fn a_rescued_phase_definition_keeps_its_precedence(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Doomed phase\n\n",
        "### 1.1. Doomed step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: The earlier definition.\n\n",
        "## 2. Survivor phase\n\n",
        "[^1]: The later definition.\n\n",
        "### 2.1. Survivor step\n\n",
        "- [ ] 2.1.1. Task two.[^1]\n",
    ))?;

    let output = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1"])?
        .stdout
        .unwrap_or_default();

    let earlier = output
        .find("[^1]: The earlier definition.")
        .ok_or("the rescued definition must survive")?;
    let later = output
        .find("[^1]: The later definition.")
        .ok_or("the survivor's own definition must survive")?;
    if earlier >= later {
        return Err(format!("the earlier definition must keep precedence, got:\n{output}").into());
    }
    Ok(())
}

/// A moved definition must not steal a citation bound to an earlier one.
///
/// The standalone definition sits between two task lists. Moving it into the
/// step body would place it *before* the earlier task's nested definition of the
/// same label, and GFM's first-definition-wins rule would rebind the citation.
/// The earlier nested definition must stay the binding.
#[rstest]
fn a_moved_definition_does_not_rebind_a_later_citation(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task one.\n\n",
        "  [^n]: Earlier.\n\n",
        "[^n]: Later.\n\n",
        "- [ ] 1.1.2. Task two.[^n]\n",
    ))?;

    test_workspace.write_fragment("- [ ] 9.9.9. Inserted task.\n")?;
    let output = run_from_args([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])?
    .stdout
    .unwrap_or_default();

    let earlier = output
        .find("[^n]: Earlier.")
        .ok_or("the nested definition must survive")?;
    let later = output
        .find("[^n]: Later.")
        .ok_or("the standalone definition must survive")?;
    if earlier >= later {
        return Err(
            format!("the nested definition must stay the first binding, got:\n{output}").into(),
        );
    }
    Ok(())
}

/// Deleting the last phase moves its definitions into the preceding phase.
///
/// There is no following phase to receive them, so the rescue falls back to an
/// earlier one. The definition must survive with its exact bytes, or the
/// citation that referenced it is orphaned.
#[rstest]
fn deleting_the_last_phase_keeps_its_definition(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Survivor phase\n\n",
        "### 1.1. Survivor step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "## 2. Doomed phase\n\n",
        "### 2.1. Doomed step\n\n",
        "- [ ] 2.1.1. Task two.\n\n",
        "[^1]: The rescued definition.\n",
    ))?;

    let output = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "2"])?
        .stdout
        .unwrap_or_default();

    assert_contains(&output, "[^1]: The rescued definition.");
    assert_contains(&output, "- [ ] 1.1.1. Task one.[^1]");
    Ok(())
}

/// A definition rescued into an *earlier* phase must not take precedence.
///
/// Deleting the last phase has no following phase to receive its definitions,
/// so the rescue falls back to the phase *before* the removed one. That phase
/// was written first and its own definition of the same label came first, so it
/// owns every surviving citation. Prepending the rescued definition to that
/// phase's body would render it first and silently rebind task 1.1.1 from
/// `Original.` to `Later.`, even though every byte survives.
#[rstest]
fn a_rescued_definition_yields_to_the_earlier_phase(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Survivor phase\n\n",
        "### 1.1. Survivor step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "[^1]: Original.\n\n",
        "## 2. Doomed phase\n\n",
        "### 2.1. Doomed step\n\n",
        "- [ ] 2.1.1. Task two.[^1]\n\n",
        "[^1]: Later.\n",
    ))?;

    // Delete the last phase, which forces the fallback to phase 1.
    let output = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "2"])?
        .stdout
        .unwrap_or_default();

    let original = output
        .find("[^1]: Original.")
        .ok_or("the surviving definition must keep its bytes")?;
    let later = output
        .find("[^1]: Later.")
        .ok_or("the rescued definition must keep its bytes")?;
    if original >= later {
        return Err(
            format!("the earlier phase's definition must keep precedence, got:\n{output}").into(),
        );
    }
    Ok(())
}

/// Deleting the last step of a phase leaves its definition in phase trailing.
///
/// With no following step to receive the definition, the rescue falls back to
/// the phase's trailing blocks. It must keep its bytes there.
#[rstest]
fn deleting_the_last_step_keeps_its_definition(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "# Roadmap\n\n",
        "## 1. Phase\n\n",
        "### 1.1. Survivor step\n\n",
        "- [ ] 1.1.1. Task one.[^1]\n\n",
        "### 1.2. Doomed step\n\n",
        "- [ ] 1.2.1. Task two.\n\n",
        "[^1]: The rescued definition.\n",
    ))?;

    let output = run_from_args(["mapsplice", "delete", test_workspace.target.as_str(), "1.2"])?
        .stdout
        .unwrap_or_default();

    assert_contains(&output, "[^1]: The rescued definition.");
    assert_contains(&output, "- [ ] 1.1.1. Task one.[^1]");
    Ok(())
}
