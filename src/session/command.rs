use std::path::Path;
use std::process::Stdio;

use anyhow::{Context, Result};
use tokio::process::Command;

use crate::profile::Profile;

// User settings may allow Write, Edit, npm and node; "ask" beats "allow" and keeps "deny".
// With a sandbox, autoAllowBashIfSandboxed would let Bash run without an approval card.
const ASK_SETTINGS: &str = r#"{"permissions":{"ask":["Write","Edit","NotebookEdit","Bash"]},"sandbox":{"autoAllowBashIfSandboxed":false}}"#;

// Removes the option (and its value) from profile args when the request brings its own.
fn without_option(args: &[String], name: &str) -> Vec<String> {
    let prefix = format!("{name}=");
    let mut kept = Vec::new();
    let mut skip_value = false;
    for arg in args {
        if std::mem::take(&mut skip_value) {
            continue;
        }
        if arg == name {
            skip_value = true;
        } else if !arg.starts_with(&prefix) {
            kept.push(arg.clone());
        }
    }
    kept
}

pub(super) fn command(
    profile: &Profile,
    cwd: &Path,
    plan: bool,
    model: Option<&str>,
    effort: Option<&str>,
) -> Result<Command> {
    let (program, lead) = profile
        .command()
        .split_first()
        .context("Profile has no command")?;
    let mut extra = profile.args().to_vec();
    if model.is_some() {
        extra = without_option(&extra, "--model");
    }
    if effort.is_some() {
        extra = without_option(&extra, "--effort");
    }
    let mut command = Command::new(program);
    command.args(lead).args(extra);
    if let Some(model) = model {
        command.args(["--model", model]);
    }
    if let Some(effort) = effort {
        command.args(["--effort", effort]);
    }
    // After the profile args: the last repeated option wins, and "ask" must not be overridden.
    command
        .args(["-p", "--verbose"])
        .args([
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
        ])
        .args(["--permission-prompt-tool", "stdio"])
        .args(["--permission-mode", if plan { "plan" } else { "default" }])
        .args(["--settings", ASK_SETTINGS])
        .args(["--disallowed-tools", "AskUserQuestion"])
        .current_dir(cwd);
    for (name, _) in std::env::vars_os() {
        if profile.is_unset(&name.to_string_lossy()) {
            command.env_remove(&name);
        }
    }
    for (name, value) in profile.resolved_env()? {
        command.env(name, value);
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    Ok(command)
}
