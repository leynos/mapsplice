//! Generated ordering checks for rescued and moved footnote definitions.
//!
//! GFM binds a citation to the *first* definition carrying its label, so an
//! edit that moves a definition must keep every citation on the definition it
//! already had. These properties generate a roadmap where one label is defined
//! more than once, then assert the binding directly: whichever definition body
//! won before the edit must still win after it, and no definition may vanish.

use mapsplice::run_from_args;
use proptest::prelude::*;

use super::workspace_support::create_workspace;

/// Run a CLI argument sequence and return its rendered standard output.
///
/// Every case is a non-in-place operation, so a success writes the roadmap to
/// standard output. A failure becomes a test-case error so proptest shrinks it.
fn render_command<I, T>(args: I) -> Result<String, TestCaseError>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let outcome = run_from_args(args).map_err(|error| TestCaseError::fail(error.to_string()))?;
    outcome
        .stdout
        .ok_or_else(|| TestCaseError::fail("non-in-place operation should render stdout"))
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

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 12,
        .. ProptestConfig::default()
    })]

    /// Inserting a task must not change which definition binds the citation.
    ///
    /// The insert re-renders the step's task list, so a definition inside the
    /// first task can be reordered against the step's trailing one. Whichever
    /// came first must still come first, or the surviving citation silently
    /// points at different text.
    #[test]
    fn inserting_a_task_keeps_the_first_definition_binding(
        nested_first in any::<bool>(),
        later_step in any::<bool>(),
    ) {
        let workspace = create_workspace().map_err(|error| TestCaseError::fail(error.to_string()))?;
        let layout = RescueLayout { nested_first, later_step };
        let target = roadmap(&layout);
        workspace
            .write_target(&target)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        workspace
            .write_fragment("- [ ] 9.9.9. Inserted task.\n")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        let expected = binding_of_a(&target);
        prop_assert_eq!(expected, Some(layout.expected_binding()));

        let stdout = render_command([
            "mapsplice",
            "insert",
            workspace.target.as_str(),
            "1.1.1",
            workspace.fragment.as_str(),
        ])?;

        prop_assert_eq!(
            binding_of_a(&stdout),
            expected,
            "the first definition must keep the binding:\n{}",
            stdout
        );
        prop_assert!(
            stdout.contains(SOLE_BINDING),
            "a definition with no duplicate must survive:\n{stdout}"
        );
    }

    /// Deleting a step must keep every rescued definition and its precedence.
    ///
    /// When the deleted step is the last one, its definitions are rescued into
    /// an earlier section; when it is not, they are rescued into the following
    /// step. Either way the binding must not move, and no definition body may
    /// be dropped.
    #[test]
    fn deleting_a_step_keeps_the_rescued_definition_binding(
        nested_first in any::<bool>(),
        delete_first_step in any::<bool>(),
    ) {
        let workspace = create_workspace().map_err(|error| TestCaseError::fail(error.to_string()))?;
        // Both steps must exist for this case to have a step to rescue from.
        let layout = RescueLayout { nested_first, later_step: true };
        let target = roadmap(&layout);
        workspace
            .write_target(&target)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;

        prop_assert_eq!(
            binding_of_a(&target),
            Some(layout.expected_binding()),
            "the fixture must bind the label the layout claims"
        );

        let anchor = if delete_first_step { "1.1" } else { "1.2" };
        let stdout = render_command([
            "mapsplice",
            "delete",
            workspace.target.as_str(),
            anchor,
        ])?;

        prop_assert!(
            stdout.contains(SOLE_BINDING),
            "a definition with no duplicate must survive:\n{stdout}"
        );
        // Deleting step 1.2 leaves the earlier binding untouched. Deleting step
        // 1.1 removes the task-body definition with it and rescues the trailing
        // one into the surviving step, so the rescued definition becomes the
        // first — which is still the position it held before the edit.
        let expected = if delete_first_step {
            SECOND_BINDING
        } else {
            layout.expected_binding()
        };
        prop_assert_eq!(
            binding_of_a(&stdout),
            Some(expected),
            "the surviving binding must be the one the source ordered first:\n{}",
            stdout
        );
    }
}
