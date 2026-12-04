//! Configuration-file inheritance tests.
//!
//! `mapsplice` reads its subcommand configuration through `OrthoConfig`, so a
//! TOML file may name a parent with `extends`. `OrthoConfig` v0.12.0 bounds one
//! chain to 64 files. These tests exercise a supported chain and the new
//! failure boundary through the compiled binary.

use rstest::rstest;

use super::{
    CliOutcome,
    TestResult,
    Workspace,
    assert_contains,
    assert_equal,
    run_insert,
    workspace,
    workspace_root,
};

/// Files admitted in one `extends` chain, including the loaded file.
const MAX_EXTENDS_FILES: usize = 64;

/// Write a chain of `files` configuration files under the XDG directory.
///
/// The first file is `mapsplice/config.toml` and each later file is named
/// `chain-NN.toml`. Only the final file supplies the insert default.
fn write_extends_chain(workspace: &Workspace, files: usize) -> TestResult {
    workspace.dir.create_dir_all("mapsplice")?;
    for index in 0..files {
        let name = if index == 0 {
            "config.toml".to_owned()
        } else {
            format!("chain-{index:02}.toml")
        };
        let next = index + 1;
        let contents = if next < files {
            format!("extends = \"chain-{next:02}.toml\"\n")
        } else {
            "[cmds.insert]\nafter = true\n".to_owned()
        };
        workspace.dir.write(format!("mapsplice/{name}"), contents)?;
    }
    Ok(())
}

/// Run `insert` with the XDG directory as the only configuration source.
fn run_chain(workspace: &Workspace, files: usize) -> TestResult<CliOutcome> {
    write_extends_chain(workspace, files)?;
    let xdg_home = workspace_root(workspace)?;
    let mut invocation = workspace.invocation()?;
    invocation.set_env("XDG_CONFIG_HOME", xdg_home.as_str());
    run_insert(workspace, &invocation, &[])
}

#[rstest]
fn short_extends_chain_supplies_insert_default(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;

    let stdout = run_chain(&test_workspace, 2)?.into_stdout()?;

    assert_contains(&stdout, "- [ ] 1.1.2. Inserted task. Requires 1.1.2.");
    Ok(())
}

#[rstest]
fn chain_at_limit_loads(workspace: TestResult<Workspace>) -> TestResult {
    let test_workspace = workspace?;

    let stdout = run_chain(&test_workspace, MAX_EXTENDS_FILES)?.into_stdout()?;

    assert_contains(&stdout, "- [ ] 1.1.2. Inserted task. Requires 1.1.2.");
    Ok(())
}

#[rstest]
fn chain_beyond_limit_fails_with_configuration_error(
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;

    let outcome = run_chain(&test_workspace, MAX_EXTENDS_FILES + 1)?;

    assert_equal(&outcome.success, &false);
    assert_contains(&outcome.stderr, "maximum depth of 64 files");
    assert_equal(&outcome.stdout, &String::new());
    Ok(())
}
