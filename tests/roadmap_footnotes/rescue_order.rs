//! Ordering checks for rescued and moved footnote definitions.
//!
//! GFM binds a citation to the *first* definition carrying its label, so an
//! edit that moves a definition must keep every citation on the definition it
//! already had. These cases cover every combination of the two layout choices
//! in a roadmap where one label is defined more than once, then assert the
//! binding directly: whichever definition body won before the edit must still
//! win after it, and no definition may vanish.

use super::*;

/// Run a CLI argument sequence and return its rendered standard output.
///
/// Every case is a non-in-place operation, so a success writes the roadmap to
/// standard output.
fn render_command<I, T>(args: I) -> TestResult<String>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let outcome = run_from_args(args)?;
    outcome
        .stdout
        .ok_or_else(|| "non-in-place operation should render stdout".into())
}

/// Definition bodies for the duplicated label `a`, in the order the generated
/// roadmap can place them.
const FIRST_BINDING: &str = "[^a]: First binding.";
const SECOND_BINDING: &str = "[^a]: Second binding.";
const THIRD_BINDING: &str = "[^a]: Third binding.";
const SOLE_BINDING: &str = "[^b]: Sole binding.";

/// One generated roadmap: where the duplicate definitions of `a` sit.
struct RescueLayout {
    /// Whether the first task's own body already defines `a`, so a later
    /// trailing definition is a duplicate rather than the only one.
    nested_first: bool,
    /// Whether a later step defines `a` a third time.
    later_step: bool,
}

impl RescueLayout {
    /// Return the definition body that binds `a` in the *input*.
    ///
    /// A task body renders before the step's trailing blocks, so a definition
    /// there wins. Otherwise the step's own trailing block is the first.
    const fn expected_binding(&self) -> &'static str {
        if self.nested_first {
            FIRST_BINDING
        } else {
            SECOND_BINDING
        }
    }
}

/// Build a roadmap that cites `a` and defines it more than once.
fn roadmap(layout: &RescueLayout) -> String {
    let first_task = if layout.nested_first {
        concat!(
            "- [ ] 1.1.1. Task one.[^a]\n\n",
            "  [^a]: First binding.\n\n",
        )
    } else {
        "- [ ] 1.1.1. Task one.[^a]\n\n"
    };
    let later_step = if layout.later_step {
        concat!(
            "### 1.2. Later step\n\n",
            "- [ ] 1.2.1. Task two.[^a]\n\n",
            "[^a]: Third binding.\n\n",
        )
    } else {
        ""
    };
    format!(
        concat!(
            "# Roadmap\n\n",
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "{}",
            "[^a]: Second binding.\n\n",
            "[^b]: Sole binding.\n\n",
            "{}",
        ),
        first_task, later_step
    )
}

/// Write the roadmap for `layout` into `workspace` and return its text.
fn write_layout(workspace: &Workspace, layout: &RescueLayout) -> TestResult<String> {
    let target = roadmap(layout);
    workspace.write_target(&target)?;
    Ok(target)
}

/// Assert which definition body binds `a`, with `context` on failure.
fn assert_binding(output: &str, expected: Option<&str>, context: &str) {
    assert_eq!(binding_of_a(output), expected, "{context}\n{output}");
}

/// Check every definition, including duplicates that do not win the binding.
/// A later step's standalone definition survives even when the step is deleted.
fn assert_definitions(output: &str, expected: &RescueLayout) {
    for (definition, present) in [
        (FIRST_BINDING, expected.nested_first),
        (SECOND_BINDING, true),
        (THIRD_BINDING, expected.later_step),
        (SOLE_BINDING, true),
    ] {
        assert_eq!(
            output.matches(definition).count(),
            usize::from(present),
            "unexpected number of copies of {definition:?} in {output}",
        );
    }
}

/// Return the definition body that binds `a` in `output`.
///
/// Only the bodies the fixture can emit are considered, so the answer is one of
/// the three constants or `None` when the label has no definition left at all.
fn binding_of_a(output: &str) -> Option<&'static str> {
    [FIRST_BINDING, SECOND_BINDING, THIRD_BINDING]
        .into_iter()
        .filter_map(|binding| output.find(binding).map(|position| (position, binding)))
        .min_by_key(|(position, _)| *position)
        .map(|(_, binding)| binding)
}

/// Inserting a task must not change which definition binds the citation.
///
/// The insert re-renders the step's task list, so a definition inside the
/// first task can be reordered against the step's trailing one. Whichever
/// came first must still come first, or the surviving citation silently
/// points at different text.
#[rstest]
#[case::trailing_only_and_no_later_step(false, false)]
#[case::trailing_only_and_later_step(false, true)]
#[case::task_definition_and_no_later_step(true, false)]
#[case::task_definition_and_later_step(true, true)]
fn inserting_a_task_keeps_the_first_definition_binding(
    workspace: TestResult<Workspace>,
    #[case] nested_first: bool,
    #[case] later_step: bool,
) -> TestResult {
    let test_workspace = workspace?;
    let layout = RescueLayout {
        nested_first,
        later_step,
    };
    let target = write_layout(&test_workspace, &layout)?;
    test_workspace.write_fragment("- [ ] 9.9.9. Inserted task.\n")?;

    let expected = binding_of_a(&target);
    assert_binding(
        &target,
        Some(layout.expected_binding()),
        "the fixture must bind the definition body its layout claims:",
    );

    let stdout = render_command([
        "mapsplice",
        "insert",
        test_workspace.target.as_str(),
        "1.1.1",
        test_workspace.fragment.as_str(),
    ])?;

    assert_binding(
        &stdout,
        expected,
        "the first definition must keep the binding:",
    );
    assert_definitions(&stdout, &layout);
    Ok(())
}

/// Deleting a step must keep every rescued definition and its precedence.
///
/// When the deleted step is the last one, its definitions are rescued into
/// an earlier section; when it is not, they are rescued into the following
/// step. Either way the binding must not move, and no definition body may
/// be dropped.
#[rstest]
#[case::trailing_precedence_delete_first(false, true)]
#[case::trailing_precedence_delete_second(false, false)]
#[case::task_precedence_delete_first(true, true)]
#[case::task_precedence_delete_second(true, false)]
fn deleting_a_step_keeps_the_rescued_definition_binding(
    workspace: TestResult<Workspace>,
    #[case] nested_first: bool,
    #[case] delete_first_step: bool,
) -> TestResult {
    let test_workspace = workspace?;
    // Both steps must exist for this case to have a step to rescue from.
    let layout = RescueLayout {
        nested_first,
        later_step: true,
    };
    let target = write_layout(&test_workspace, &layout)?;

    assert_binding(
        &target,
        Some(layout.expected_binding()),
        "the fixture must bind the label the layout claims:",
    );

    let anchor = if delete_first_step { "1.1" } else { "1.2" };
    let stdout = render_command([
        "mapsplice",
        "delete",
        test_workspace.target.as_str(),
        anchor,
    ])?;

    let surviving = RescueLayout {
        nested_first: nested_first && !delete_first_step,
        later_step: true,
    };
    assert_definitions(&stdout, &surviving);
    // Deleting step 1.2 leaves the earlier binding untouched. Deleting step
    // 1.1 removes the task-body definition with it and rescues the trailing
    // one into the surviving step, so the rescued definition becomes the
    // first — which is still the position it held before the edit.
    let expected = if delete_first_step {
        SECOND_BINDING
    } else {
        layout.expected_binding()
    };
    assert_binding(
        &stdout,
        Some(expected),
        "the surviving binding must be the one the source ordered first:",
    );
    Ok(())
}
