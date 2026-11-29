use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use serde_json::Value;

use crate::config::Config;
use crate::profile::Profile;

// `claude -p` skips the trust dialog, and the folder may ship its own hooks and env.
pub(super) fn ensure_trusted(config: &Config, profile: &Profile, cwd: &Path) -> Result<()> {
    let file = profile
        .plain_env("CLAUDE_CONFIG_DIR")
        .map_or_else(|| config.home.clone(), PathBuf::from)
        .join(".claude.json");
    let state: Value = std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    // As in claude, trust stops at the git root: a nested clone needs its own approval.
    let git_root = cwd.ancestors().find(|folder| folder.join(".git").exists());
    let mut trusted_scope = cwd
        .ancestors()
        .take_while(|folder| git_root.is_none_or(|root| folder.starts_with(root)));
    let is_trusted = trusted_scope.any(|folder| {
        folder
            .to_str()
            .and_then(|folder| state.get("projects")?.get(folder))
            .and_then(|project| project.get("hasTrustDialogAccepted"))
            .and_then(Value::as_bool)
            == Some(true)
    });
    if !is_trusted {
        bail!(
            "Claude does not trust this folder yet: open it once in a terminal and accept the prompt"
        );
    }
    Ok(())
}
