//! Integration coverage for project-qualified selectors.

use super::*;

/// Project names scope every member of a list, including both range endpoints.
#[rstest]
fn qualified_dependencies_stay_outside_local_anchors(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let fixture = workspace?;
    fixture.write_target(concat!(
        "## 1. Planning\n\n### 1.1. Export\n\n",
        "This step draws on these references:\n\n- [RFC](rfc.md)\n\n<!-- separate -->\n\n",
        "- [ ] 1.1.1. Emit JSON.\n",
        "  - Requires 1.1.2 and depends on Other 6.1, 7.1.1 through 7.2.2 and 8.1.\n",
        "  - Depends on Tools 2.1.1.\n",
        "- [ ] 1.1.2. Check JSON.\n  - Requires 1.1.1 and RFC 0002.\n",
    ))?;
    let document = parse_export(&export(&fixture)?)?;
    let task = document
        .pointer("/phases/0/steps/0/tasks/0")
        .ok_or("missing task")?;
    require_equal(
        &task.get("requires"),
        &Some(&serde_json::json!(["1.1.2"])),
        "local prerequisites",
    )?;
    require_equal(
        &task.get("external_requires"),
        &Some(&serde_json::json!([
            {"project":"Other","start":"6.1","end":null},
            {"project":"Other","start":"7.1.1","end":"7.2.2"},
            {"project":"Other","start":"8.1","end":null},
            {"project":"Tools","start":"2.1.1","end":null}
        ])),
        "qualified prerequisites",
    )
}
