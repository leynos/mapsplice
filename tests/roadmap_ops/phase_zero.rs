//! Phase-zero preservation across the public commands.

use mapsplice::{parse_roadmap_text, run_from_args};
use rstest::rstest;

use super::{PHASE_FRAGMENT, TestResult, Workspace, workspace};

const TARGET: &str = concat!(
    "## 0. Foundations\n\n### 0.1. Workspace\n\n",
    "- [ ] 0.1.1. Create it. Requires 1.1.1.\n",
    "- [ ] 0.1.2. Test it. Requires 0.1.1.\n- [ ] 0.1.3. Original.\n\n",
    "## 1. Product\n\n### 1.1. Build\n\n",
    "- [ ] 1.1.1. Build it. Requires 0.1.2.\n",
);

#[rstest]
#[case("append", "", "## 2.")]
#[case("insert", "0.1.2", "0.1.3. Extra")]
#[case("replace", "0.1.3", "0.1.3. Extra")]
#[case("delete", "0.1.2", "## 1. Product")]
#[case("complete", "0.1.1", "[x] 0.1.1.")]
fn commands_keep_zero(
    workspace: TestResult<Workspace>,
    #[case] command: &str,
    #[case] target: &str,
    #[case] expected: &str,
) {
    let ws = workspace.expect("temporary workspace");
    let source = if command == "delete" {
        TARGET.replace("Requires 0.1.2.", "Requires 0.1.1.")
    } else {
        TARGET.to_owned()
    };
    ws.write_target(&source).expect("valid fixture");
    let fragment = if command == "append" {
        PHASE_FRAGMENT
    } else {
        "- [ ] 1.1.1. Extra.\n"
    };
    ws.write_fragment(fragment).expect("valid fixture");
    let mut args = vec!["mapsplice", command];
    if command == "insert" {
        args.push("--after");
    }
    args.push(ws.target.as_str());
    if !target.is_empty() {
        args.push(target);
    }
    if matches!(command, "append" | "insert" | "replace") {
        args.push(ws.fragment.as_str());
    }
    let text = run_from_args(args)
        .expect("valid edit")
        .stdout
        .expect("rendered document");
    parse_roadmap_text(&text).expect("valid fixture");
    for needle in [
        "## 0. Foundations",
        "### 0.1. Workspace",
        "Requires 0.1.1.",
        expected,
    ] {
        assert!(text.contains(needle), "missing {needle} in {text}");
    }
}

#[rstest]
fn zero_boundary_edits(workspace: TestResult<Workspace>) {
    let ws = workspace.expect("temporary workspace");
    ws.write_target(&TARGET.replace(" Requires 0.1.2.", ""))
        .expect("valid fixture");
    ws.write_fragment(PHASE_FRAGMENT).expect("valid fixture");
    let target = ws.target.as_str();
    let err = run_from_args(["mapsplice", "insert", target, "0", ws.fragment.as_str()])
        .expect_err("no predecessor for phase zero");
    assert!(err.to_string().contains("before phase 0"), "{err}");
    let text = run_from_args(["mapsplice", "delete", target, "0"])
        .expect("delete phase zero")
        .stdout
        .expect("rendered phases");
    assert!(text.contains("## 1. Product"));
    assert!(!text.contains("## 0."));
}

#[rstest]
#[case("### 1.0. Invalid", "step number 0")]
#[case("### 1.1. Step\n\n- [ ] 1.1.0. Invalid", "task number 0")]
fn reports_zero_below_phase(#[case] suffix: &str, #[case] diagnostic: &str) {
    let source = format!("## 1. Product\n\n{suffix}\n");
    let error = parse_roadmap_text(&source).expect_err("zero below phase");
    assert!(error.to_string().contains(diagnostic), "{error}");
}
