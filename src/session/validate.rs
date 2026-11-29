use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::config::Config;
use crate::profile::Profile;

const MAX_MODEL_LEN: usize = 64;
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
// Never bypassPermissions: the app must not loosen what the session asks for.
const MODES: [&str; 2] = ["default", "plan"];

pub(super) fn clean(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

// Becomes a command line argument: no leading '-', nothing a model id would not use.
pub(super) fn validate_model(model: &str) -> Result<&str> {
    let is_allowed =
        |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/' | '[' | ']');
    if model.len() > MAX_MODEL_LEN || model.starts_with('-') || !model.chars().all(is_allowed) {
        bail!("Invalid model");
    }
    Ok(model)
}

pub(super) fn validate_effort(effort: &str) -> Result<&str> {
    if !EFFORTS.contains(&effort) {
        bail!("Invalid effort: use low, medium, high, xhigh or max");
    }
    Ok(effort)
}

pub(super) fn validate_mode(mode: &str) -> Result<&str> {
    if !MODES.contains(&mode) {
        bail!("Mode not allowed: use default or plan");
    }
    Ok(mode)
}

pub fn validate_home(config: &Config, cwd: &str) -> Result<PathBuf> {
    let resolved = Path::new(cwd)
        .canonicalize()
        .context("Folder does not exist")?;
    let home = config.home.canonicalize()?;
    if !resolved.is_dir() || !resolved.starts_with(&home) {
        bail!("The folder must be inside your home directory");
    }
    Ok(resolved)
}

pub fn validate_cwd(config: &Config, cwd: &str, profile: &Profile) -> Result<PathBuf> {
    let resolved = validate_home(config, cwd)?;
    if !profile.allows(&resolved) {
        bail!("This profile cannot open a session in that folder");
    }
    Ok(resolved)
}
