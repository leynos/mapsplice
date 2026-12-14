//! Completion suffix configuration defaults and precedence tests.
//!
//! Each case runs the compiled binary as a child process, so environment
//! variables and the working directory belong to the child alone.

use rstest::rstest;

use super::{
    CliInvocation,
    CliOutcome,
    TARGET_TWO_TASKS,
    TestResult,
    Workspace,
    assert_contains,
    assert_equal,
    empty_xdg_home,
    workspace,
};

/// Configuration files one case writes before running `complete`.
#[derive(Default)]
struct ConfigFiles {
    /// XDG configuration file contents.
    xdg: Option<&'static str>,
    /// Local `.mapsplice.toml` contents.
    local: Option<&'static str>,
    /// Home dotfile contents, with an empty XDG config directory.
    home: Option<&'static str>,
}

/// One completion configuration scenario.
struct SuffixCase {
    /// Environment variables set on the child.
    env: &'static [(&'static str, &'static str)],
    /// Configuration files written before the run.
    files: ConfigFiles,
    /// Extra command-line flags.
    flags: &'static [&'static str],
    /// Expected stdout line.
    expected: &'static str,
}

impl SuffixCase {
    /// Build one scenario from its literal parts.
    const fn new(
        env: &'static [(&'static str, &'static str)],
        files: ConfigFiles,
        flags: &'static [&'static str],
        expected: &'static str,
    ) -> Self {
        Self {
            env,
            files,
            flags,
            expected,
        }
    }

    /// Write the case's configuration files and apply its environment.
    fn prepare(&self, workspace: &Workspace, invocation: &mut CliInvocation) -> TestResult<()> {
        for (key, value) in self.env {
            invocation.set_env(key, *value);
        }
        if let Some(contents) = self.files.xdg {
            let xdg_home = workspace.write_xdg_config(contents)?;
            invocation.set_env("XDG_CONFIG_HOME", xdg_home.as_str());
        }
        if let Some(contents) = self.files.local {
            workspace.write_local_config(contents)?;
        }
        if let Some(contents) = self.files.home {
            let home_dir = workspace.write_home_config(contents)?;
            let xdg_home = empty_xdg_home(workspace)?;
            invocation.set_env("HOME", home_dir.as_str());
            invocation.set_env("XDG_CONFIG_HOME", xdg_home.as_str());
        }
        Ok(())
    }
}

/// Write the standard target and run `complete` for anchor `1.1.1`.
fn run_complete(
    workspace: &Workspace,
    invocation: &CliInvocation,
    flags: &[&str],
) -> TestResult<CliOutcome> {
    workspace.write_target(TARGET_TWO_TASKS)?;
    let mut arguments = vec!["complete"];
    arguments.extend_from_slice(flags);
    arguments.extend([workspace.target.as_str(), "1.1.1"]);
    invocation.run(&arguments)
}

/// Run `complete` for anchor `1.1.1` and return its preview output.
fn complete_preview(
    workspace: &Workspace,
    invocation: &CliInvocation,
    flags: &[&str],
) -> TestResult<String> {
    run_complete(workspace, invocation, flags)?.into_stdout()
}

#[rstest]
#[case::environment_default(SuffixCase::new(
    &[("MAPSPLICE_CMDS_COMPLETE_SUFFIX", "— env")],
    ConfigFiles::default(),
    &[],
    "- [x] 1.1.1. First task — env."
))]
#[case::config_file_default(SuffixCase::new(
    &[],
    ConfigFiles {
        xdg: Some("[cmds.complete]\nsuffix = \"— file\"\n"),
        ..ConfigFiles::default()
    },
    &[],
    "- [x] 1.1.1. First task — file."
))]
#[case::home_dotfile_default(SuffixCase::new(
    &[],
    ConfigFiles {
        home: Some("[cmds.complete]\nsuffix = \"— home\"\n"),
        ..ConfigFiles::default()
    },
    &[],
    "- [x] 1.1.1. First task — home."
))]
#[case::local_config_overrides_xdg(SuffixCase::new(
    &[],
    ConfigFiles {
        xdg: Some("[cmds.complete]\nsuffix = \"— xdg\"\n"),
        local: Some("[cmds.complete]\nsuffix = \"— local\"\n"),
        home: None,
    },
    &[],
    "- [x] 1.1.1. First task — local."
))]
#[case::environment_overrides_local(SuffixCase::new(
    &[("MAPSPLICE_CMDS_COMPLETE_SUFFIX", "— env")],
    ConfigFiles {
        local: Some("[cmds.complete]\nsuffix = \"— local\"\n"),
        ..ConfigFiles::default()
    },
    &[],
    "- [x] 1.1.1. First task — env."
))]
#[case::cli_flag_overrides_environment(SuffixCase::new(
    &[("MAPSPLICE_CMDS_COMPLETE_SUFFIX", "— env")],
    ConfigFiles::default(),
    &["--suffix", "— cli"],
    "- [x] 1.1.1. First task — cli."
))]
fn complete_suffix_precedence(
    #[case] case: SuffixCase,
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    let mut invocation = test_workspace.invocation()?;
    case.prepare(&test_workspace, &mut invocation)?;

    let stdout = complete_preview(&test_workspace, &invocation, case.flags)?;

    assert_contains(&stdout, case.expected);
    Ok(())
}

/// An empty merged suffix selects no marker, overriding a file default.
///
/// The environment case records the observed `ortho-config` merge: an empty
/// environment value is parsed as a present option. The command-line case
/// records that an explicit empty value, which equals the effective default,
/// still wins. The adapter's blank-input rule turns either into "no suffix"
/// rather than falling back to the file.
#[rstest]
#[case::environment(&[("MAPSPLICE_CMDS_COMPLETE_SUFFIX", "")], &[])]
#[case::explicit_cli(&[], &["--suffix", ""])]
fn complete_suffix_empty_value_overrides_file(
    #[case] env: &[(&'static str, &'static str)],
    #[case] flags: &[&str],
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_local_config("[cmds.complete]\nsuffix = \"— file\"\n")?;
    let mut invocation = test_workspace.invocation()?;
    for (key, value) in env {
        invocation.set_env(key, *value);
    }

    let stdout = complete_preview(&test_workspace, &invocation, flags)?;

    assert_contains(&stdout, "- [x] 1.1.1. First task.");
    if stdout.contains("— file") {
        return Err(format!("an empty suffix must suppress the file suffix: {stdout}").into());
    }
    Ok(())
}

/// A roadmap whose first task directly owns two unnumbered details.
const TARGET_WITH_DETAILS: &str = concat!(
    "# Example\n\n",
    "## 1. Phase one\n\n",
    "### 1.1. Step one\n\n",
    "- [ ] 1.1.1. First task.\n",
    "  - [ ] First obligation.\n",
    "  - [ ] Second obligation.\n",
);

#[rstest]
#[case::environment(&[("MAPSPLICE_CMDS_COMPLETE_DETAIL", "1")], None)]
#[case::config_file(&[], Some("[cmds.complete]\ndetail = 1\n"))]
fn complete_detail_default_selects_the_ordinal(
    #[case] env: &[(&'static str, &'static str)],
    #[case] file: Option<&'static str>,
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    test_workspace.write_target(TARGET_WITH_DETAILS)?;
    if let Some(contents) = file {
        test_workspace.write_local_config(contents)?;
    }
    let mut invocation = test_workspace.invocation()?;
    for (key, value) in env {
        invocation.set_env(key, *value);
    }
    let arguments = vec!["complete", test_workspace.target.as_str(), "1.1.1"];

    let stdout = invocation.run(&arguments)?.into_stdout()?;

    assert_contains(&stdout, "  - [x] First obligation.");
    assert_contains(&stdout, "  - [ ] Second obligation.");
    Ok(())
}

/// One invalid completion configuration.
struct InvalidConfigCase {
    /// XDG configuration file contents, when the case uses a file.
    file: Option<&'static str>,
    /// Environment value, when the case uses one.
    environment: Option<&'static str>,
    /// Extra stderr fragment beyond the configuration class.
    detail: Option<&'static str>,
}

#[rstest]
#[case::a_malformed_file(InvalidConfigCase {
    file: Some("[cmds.complete\nsuffix = \"— broken\"\n"),
    environment: None,
    detail: Some("config.toml"),
})]
#[case::a_multiline_environment_value(InvalidConfigCase {
    file: None,
    environment: Some("done\nagain"),
    detail: None,
})]
#[case::a_non_string_file_value(InvalidConfigCase {
    file: Some("[cmds.complete]\nsuffix = 7\n"),
    environment: None,
    detail: None,
})]
fn invalid_complete_config_surfaces_configuration_error(
    #[case] case: InvalidConfigCase,
    workspace: TestResult<Workspace>,
) -> TestResult {
    let test_workspace = workspace?;
    let mut invocation = test_workspace.invocation()?;
    if let Some(contents) = case.file {
        let xdg_home = test_workspace.write_xdg_config(contents)?;
        invocation.set_env("XDG_CONFIG_HOME", xdg_home.as_str());
    }
    if let Some(value) = case.environment {
        invocation.set_env("MAPSPLICE_CMDS_COMPLETE_SUFFIX", value);
    }
    // The child reports `MapspliceError::class()` as a tracing field, which is
    // how a process boundary exposes the typed `Configuration` variant.
    invocation.set_env("RUST_LOG", "error");

    let outcome = run_complete(&test_workspace, &invocation, &[])?;

    assert_equal(&outcome.success, &false);
    assert_contains(&outcome.stderr, "mapsplice command failed");
    assert_contains(&outcome.stderr, "\"configuration\"");
    if let Some(detail) = case.detail {
        assert_contains(&outcome.stderr, detail);
    }
    Ok(())
}
