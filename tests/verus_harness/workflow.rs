//! Contract tests for `.github/workflows/verus.yml`.
//!
//! A workflow that silently runs the wrong verifier, that runs the proofs
//! without the non-vacuity check, or that runs the mutation controls before
//! the tools they need, is the failure mode this guards. The assertions are on
//! parsed structure rather than on substrings of the whole document, so
//! reformatting the workflow does not break the test and moving a value into
//! the wrong job does.
//!
//! Parsing and checking are both fallible, so these tests report failures as
//! `Err` rather than panicking: `clippy::panic_in_result_fn` is denied across
//! the workspace, and the same rule makes the failure messages travel with the
//! error rather than as a backtrace.

use crate::{
    prover_harness::{TestResult, read_repo_file},
    workflow_scan::{Line, has_value, parse, sequence, step_inputs, values},
};

const WORKFLOW: &str = include_str!("../../.github/workflows/verus.yml");

/// The shared action that installs the provers, which the workflow must use.
const INSTALL_ACTION: &str = "leynos/shared-actions/.github/actions/install-prover-tools@";
/// The upload action, pinned by SHA, that retains the JSON evidence.
const UPLOAD_ACTION: &str = "actions/upload-artifact@";

/// Parse the workflow, mapping a reader failure into the test result type.
fn workflow() -> TestResult<Vec<Line>> {
    parse(WORKFLOW).map_err(|error| format!("parse verus.yml: {error}").into())
}

/// Return an error when `condition` does not hold.
fn require(condition: bool, reason: String) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(reason.into())
    }
}

/// True when `used` ends in a 40-digit hexadecimal revision.
fn is_full_sha(used: &str) -> bool {
    used.rsplit_once('@').is_some_and(|(_, revision)| {
        revision.len() == 40 && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

/// Return the job names declared under `jobs:`.
fn job_names(lines: &[Line]) -> Vec<&str> {
    let start = lines
        .iter()
        .position(|line| line.key() == Some("jobs"))
        .map_or(lines.len(), |position| position + 1);
    lines
        .get(start..)
        .unwrap_or_default()
        .iter()
        .filter(|line| line.indent() == 2 && line.value().is_none())
        .filter_map(Line::key)
        .collect()
}

/// Return the step holding the run line whose value contains `needle`.
fn step_containing<'a>(lines: &'a [Line], needle: &str) -> Vec<&'a Line> {
    let Some(index) = lines
        .iter()
        .position(|line| line.value().is_some_and(|value| value.contains(needle)))
    else {
        return Vec::new();
    };
    let start = (0..=index)
        .rev()
        .find(|position| lines.get(*position).is_some_and(Line::opens_item))
        .unwrap_or(index);
    let end = (index + 1..lines.len())
        .find(|position| lines.get(*position).is_some_and(Line::opens_item))
        .unwrap_or(lines.len());
    lines.get(start..end).unwrap_or_default().iter().collect()
}

#[test]
fn workflow_runs_the_proofs_and_both_mutation_sets() -> TestResult {
    let lines = workflow()?;
    require(
        has_value(&lines, "run", "make verus"),
        "the workflow must run the library proofs".to_owned(),
    )?;
    require(
        has_value(&lines, "run", "make verus-selftest"),
        concat!(
            "the workflow must also run the smoke proof, so a run whose verifier never started ",
            "cannot pass as a successful verification",
        )
        .to_owned(),
    )?;
    let runs = values(&lines, "run");
    require(
        runs.iter()
            .any(|run| run.contains("make verus-mutation-controls")),
        concat!(
            "the workflow must run the mandatory mutation control, so a proof that stopped ",
            "reaching the shared kernel body cannot pass as a successful verification",
        )
        .to_owned(),
    )?;
    require(
        runs.iter()
            .any(|run| run.contains("make verus-mutation-all")),
        "a dispatch must be able to run every registered mutation".to_owned(),
    )
}

#[test]
fn workflow_runs_build_tools_before_the_mutation_controls() -> TestResult {
    let lines = workflow()?;
    let runs = values(&lines, "run");
    let position = |needle: &str| {
        runs.iter()
            .position(|run| run.contains(needle))
            .ok_or_else(|| format!("workflow is missing the run step {needle:?}"))
    };
    let proofs = position("make verus")?;
    let selftest = position("make verus-selftest")?;
    let install = position("make install-build-tools")?;
    let path = position("GITHUB_PATH")?;
    let check = position("make check-build-tools")?;
    let mutation = position("make verus-mutation-controls")?;
    require(
        proofs < selftest
            && selftest < install
            && install < path
            && path < check
            && check < mutation,
        format!(
            "the workflow must verify proofs, install build tools, register PATH, preflight, then \
             run the mutation controls; run order was {runs:?}"
        ),
    )
}

#[test]
fn workflow_keeps_every_step_in_one_job() -> TestResult {
    let lines = workflow()?;
    let jobs = job_names(&lines);
    require(
        jobs == ["verify"],
        format!("the workflow must declare exactly one `verify` job; found {jobs:?}"),
    )?;
    let problems: Vec<String> = lines.iter().filter_map(step_indent_problem).collect();
    require(
        problems.is_empty(),
        format!("every step must sit inside the verify job: {problems:?}"),
    )
}

/// Return the indentation problem for one step line, if it has one.
///
/// A `run:` entry sits two spaces under its `- name:` or `- uses:` item; an
/// `uses:` entry is either the item itself or the entry below a `- name:`.
fn step_indent_problem(line: &Line) -> Option<String> {
    match line.key() {
        Some("run") if line.indent() != 8 => Some(format!(
            "every run step must sit inside the verify job: {line:?}"
        )),
        Some("uses") if !matches!(line.indent(), 6 | 8) => Some(format!(
            "every action must sit inside the verify job: {line:?}"
        )),
        _ => None,
    }
}

#[test]
fn mutation_step_is_unconditional() -> TestResult {
    let lines = workflow()?;
    let step = step_containing(&lines, "make verus-mutation-controls");
    require(!step.is_empty(), "the mutation step is missing".to_owned())?;
    require(
        !step
            .iter()
            .any(|line| line.key() == Some("if") || line.key() == Some("continue-on-error")),
        format!(
            "the mutation step must run unconditionally and must not continue on error: {step:?}"
        ),
    )
}

#[test]
fn workflow_installs_verus_only_through_the_shared_action() -> TestResult {
    let lines = workflow()?;
    let uses = values(&lines, "uses");
    require(
        uses.iter()
            .any(|used| used.starts_with(INSTALL_ACTION) && is_full_sha(used)),
        format!("Verus must be installed by the shared action, pinned by SHA; found {uses:?}"),
    )?;
    require(
        installer_tools(&lines).contains(&"verus"),
        "the installer step itself must be asked for Verus".to_owned(),
    )?;
    require(
        !uses.iter().any(|used| used.starts_with("actions/cache@")),
        format!(
            "the installer owns the Verus archive and Cargo registry caches; the workflow must \
             keep none; found {uses:?}"
        ),
    )
}

/// The `with.tools` values of the step that uses the shared installer.
fn installer_tools(lines: &[Line]) -> Vec<&str> {
    step_inputs(lines, |used| used.starts_with(INSTALL_ACTION), "tools")
}

#[test]
fn tools_verus_on_another_step_does_not_satisfy_the_installer_check() -> TestResult {
    let yaml = format!(
        "steps:\n  - name: Install\n    uses: {INSTALL_ACTION}{sha}\n    with:\n      tools: \
         kani\n  - name: Other\n    uses: actions/x@y\n    with:\n      tools: verus\n",
        sha = "a".repeat(40),
    );
    let lines = parse(&yaml)?;
    require(
        has_value(&lines, "tools", "verus") && !installer_tools(&lines).contains(&"verus"),
        "a `tools: verus` outside the installer step must not count".to_owned(),
    )
}

#[test]
fn tools_verus_under_env_does_not_satisfy_the_installer_check() -> TestResult {
    let yaml = format!(
        "steps:\n  - name: Install\n    uses: {INSTALL_ACTION}{sha}\n    env:\n      tools: \
         verus\n    with:\n      tools: kani\n",
        sha = "a".repeat(40),
    );
    let lines = parse(&yaml)?;
    require(
        has_value(&lines, "tools", "verus") && !installer_tools(&lines).contains(&"verus"),
        "a `tools: verus` under `env` must not count as the installer's input".to_owned(),
    )
}

#[test]
fn every_action_is_pinned_by_a_full_revision() -> TestResult {
    let lines = workflow()?;
    for used in values(&lines, "uses") {
        require(
            is_full_sha(used),
            format!("every action must be pinned by a full revision; found {used:?}"),
        )?;
    }
    Ok(())
}

#[test]
fn workflow_uploads_the_evidence_with_a_pinned_action() -> TestResult {
    let lines = workflow()?;
    let uses = values(&lines, "uses");
    require(
        uses.iter()
            .any(|used| used.starts_with(UPLOAD_ACTION) && is_full_sha(used)),
        format!("the evidence must be uploaded by a SHA-pinned action; found {uses:?}"),
    )?;
    let paths = step_inputs(&lines, |used| used.starts_with(UPLOAD_ACTION), "path");
    require(
        paths.contains(&"target/verification-evidence"),
        format!("the upload step must retain target/verification-evidence; found {paths:?}"),
    )
}

#[test]
fn workflow_dispatch_selects_the_mutation_set() -> TestResult {
    let lines = workflow()?;
    require(
        lines.iter().any(|line| line.key() == Some("mutations")),
        "the dispatch must declare a mutations input".to_owned(),
    )?;
    require(
        has_value(&lines, "default", "mandatory"),
        "the dispatch input must default to the mandatory set".to_owned(),
    )?;
    let options = sequence(&lines, "options");
    for required in ["mandatory", "all"] {
        require(
            options.contains(&required),
            format!("the dispatch options must include {required}; parsed {options:?}"),
        )?;
    }
    require(
        has_value(&lines, "type", "choice"),
        "the mutations input must be a choice".to_owned(),
    )
}

#[test]
fn workflow_checkout_does_not_persist_credentials() -> TestResult {
    require(
        has_value(&workflow()?, "persist-credentials", "false"),
        "checkout must not leave credentials in the workspace".to_owned(),
    )
}

#[test]
fn workflow_triggers_on_pull_requests_and_by_hand() -> TestResult {
    let lines = workflow()?;
    let types = sequence(&lines, "types");
    for required in ["opened", "synchronize", "reopened"] {
        require(
            types.contains(&required),
            format!("the workflow must trigger on {required}; parsed {types:?}"),
        )?;
    }
    require(
        lines
            .iter()
            .any(|line| line.key() == Some("workflow_dispatch")),
        "the workflow must be dispatchable by hand".to_owned(),
    )
}

#[test]
fn workflow_permissions_are_read_only() -> TestResult {
    let lines = workflow()?;
    // `permissions:` is a block mapping in this workflow, so the scope that
    // matters is each `contents:` entry beneath it. Asserting across every
    // such entry in the document covers the workflow-level and job-level
    // scopes at once, which is the property under test: no scope may widen
    // access beyond read.
    let scopes = values(&lines, "contents");
    require(
        !scopes.is_empty(),
        "the workflow must declare a contents permission".to_owned(),
    )?;
    require(
        scopes.iter().all(|declared| *declared == "read"),
        format!("no scope may grant more than read access to contents; found {scopes:?}"),
    )
}

#[test]
fn the_embedded_workflow_is_the_committed_file() -> TestResult {
    let on_disk = read_repo_file(".github/workflows/verus.yml")?;
    require(
        on_disk == WORKFLOW,
        "the embedded workflow and the committed file must be one document".to_owned(),
    )
}
