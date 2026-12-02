use std::fmt::Write as _;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;

use crate::auth::random_token;
use crate::profile::Profile;
use crate::tmux::spawn_pane;

// The env file is removed as soon as it is read; the rest of the timeout covers a `sh` that never ran.
const LAUNCHER_GRACE: Duration = Duration::from_secs(30);
const LAUNCH: &str = r#". "$1" || exit 1; rm -f -- "$1"; shift; if [ "$#" -eq 0 ]; then exec "${SHELL:-sh}"; fi; exec "$@""#;

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

// The profile environment goes through a 0600 file in the runtime dir, read and deleted by the pane itself:
// on the tmux command line (visible in /proc) or in the tmux server environment any process could see it.
fn launch_dir() -> Result<PathBuf> {
    Ok(crate::config::runtime_dir()?.join("agent-remote-launch"))
}

/// Deletes profile files a previous daemon left behind (it died inside the grace period): on macOS the runtime dir
/// is in the home folder and survives logout.
pub fn sweep() {
    let Ok(entries) = launch_dir().and_then(|dir| Ok(std::fs::read_dir(dir)?)) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        if let Err(error) = std::fs::remove_file(entry.path()) {
            tracing::warn!(%error, "could not delete a leftover launch file");
        }
    }
}

fn write_launcher(profile: &Profile) -> Result<PathBuf> {
    let dir = launch_dir()?;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    let mut text = String::new();
    if !profile.unset_patterns().is_empty() {
        let patterns = profile.unset_patterns().join("|");
        writeln!(
            text,
            r#"for v in $(env | cut -d= -f1); do case "$v" in {patterns}) unset "$v";; esac; done"#
        )?;
    }
    for (name, value) in profile.resolved_env()? {
        writeln!(text, "export {name}={}", shell_quote(&value))?;
    }
    let path = dir.join(random_token()?);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    file.write_all(text.as_bytes())?;
    Ok(path)
}

// Separate from opening: a caller that must end another process first learns of profile errors in time.
#[derive(Debug)]
pub struct Launch {
    file: PathBuf,
    command: Vec<String>,
}

impl Launch {
    pub fn prepare(profile: &Profile, command: &[String]) -> Result<Self> {
        let file = write_launcher(profile)?;
        let mut full: Vec<String> = ["sh", "-c", LAUNCH, "sh"]
            .iter()
            .map(|part| (*part).to_owned())
            .collect();
        full.push(file.to_string_lossy().into_owned());
        full.extend(command.iter().cloned());
        Ok(Self {
            file,
            command: full,
        })
    }

    pub fn discard(self) {
        // Best effort: the dir is 0700, and the next daemon start sweeps what is left.
        std::fs::remove_file(&self.file).ok();
    }

    pub async fn open(self, cwd: &Path, name: &str) -> Result<u32> {
        let opened = spawn_pane(cwd, name, &self.command).await;
        if opened.is_err() {
            // The pane never started: nobody will read the file, and it holds the profile environment.
            self.discard();
        } else {
            tokio::spawn(async move {
                tokio::time::sleep(LAUNCHER_GRACE).await;
                // The pane normally deleted the file already; only the case where it never ran is left.
                tokio::fs::remove_file(self.file).await.ok();
            });
        }
        opened
    }
}

pub async fn open_profile(cwd: &Path, name: &str, profile: &Profile) -> Result<u32> {
    let name = if name.trim().is_empty() {
        profile.id.as_str()
    } else {
        name
    };
    Launch::prepare(profile, profile.command())?
        .open(cwd, name)
        .await
}
