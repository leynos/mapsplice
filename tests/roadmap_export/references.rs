//! CLI coverage for reference-style links in the JSON export.

use super::*;

/// A roadmap whose task body links to a design note using the given syntax.
///
/// The definition label is supplied separately because a collapsed
/// (`[text][]`) or shortcut (`[text]`) reference uses its visible text as the
/// identifier, while a full (`[text][label]`) reference uses the explicit
/// label.
fn linked_roadmap(link: &str, definition_label: &str) -> String {
    format!(
        concat!(
            "## 1. Phase\n\n",
            "### 1.1. Step\n\n",
            "- [ ] 1.1.1. Task.\n",
            "  - {link}\n\n",
            "[{label}]: docs/design.md\n",
        ),
        link = link,
        label = definition_label
    )
}

#[rstest]
#[case::full("See the [design note][design].", "design")]
#[case::collapsed("See the [design note][].", "design note")]
#[case::shortcut("See the [design note].", "design note")]
fn reference_links_export_as_inline_links(
    workspace: TestResult<Workspace>,
    #[case] link: &str,
    #[case] definition_label: &str,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&linked_roadmap(link, definition_label))?;

    let exported = export(&test_workspace)?;

    require_contains(&exported, "[design note](docs/design.md)")?;
    require(
        !exported.contains("]: docs/design.md"),
        "a definition must not leak into the export at any position",
    )
}

#[rstest]
fn a_shortcut_reference_exports_for_an_issue_link(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(concat!(
        "## 1. Phase\n\n",
        "### 1.1. Step\n\n",
        "- [ ] 1.1.1. Task tracked in [#440].\n\n",
        "[#440]: https://github.com/o/r/issues/440\n",
    ))?;

    let exported = export(&test_workspace)?;

    require_contains(
        &exported,
        "Task tracked in [#440](https://github.com/o/r/issues/440).",
    )
}

#[rstest]
fn inline_and_reference_syntax_export_the_same_bytes(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&linked_roadmap(
        "See the [design note](docs/design.md).",
        "design",
    ))?;
    let inline = export(&test_workspace)?;
    test_workspace.write_target(&linked_roadmap("See the [design note][design].", "design"))?;

    require_equal(&export(&test_workspace)?, &inline, "exported JSON")
}

#[rstest]
fn check_reports_no_drift_when_a_link_changes_syntax(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(&linked_roadmap(
        "See the [design note](docs/design.md).",
        "design",
    ))?;
    let committed = export(&test_workspace)?;
    let export_path = write_committed_export(&test_workspace, &committed)?;

    test_workspace.write_target(&linked_roadmap("See the [design note][design].", "design"))?;
    let outcome = run_from_args([
        "mapsplice",
        "export",
        "--check",
        export_path.as_str(),
        test_workspace.target.as_str(),
    ])?;

    require_equal(&outcome.stdout, &None, "a matching check prints nothing")?;
    Ok(())
}
