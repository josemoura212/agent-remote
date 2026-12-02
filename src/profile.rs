use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};

pub const DEFAULT_ID: &str = "claude";
const MAX_ID_LEN: usize = 32;
const MAX_SETTINGS_BYTES: u64 = 1024 * 1024;
const TERMINAL_CLIS: [&str; 4] = ["codex", "agy", "opencode", "hermes"];
const BASE_URL: &str = "ANTHROPIC_BASE_URL";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Claude,
    Terminal,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Terminal => "terminal",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Raw {
    id: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default, rename = "type")]
    kind: Kind,
    #[serde(default)]
    command: Option<Vec<String>>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    env_files: BTreeMap<String, String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    folders: Vec<String>,
    #[serde(default = "default_unset")]
    unset: Vec<String>,
    #[serde(default)]
    usage: Vec<String>,
}

fn default_unset() -> Vec<String> {
    vec!["CLAUDE*".to_owned(), "ANTHROPIC*".to_owned()]
}

#[derive(Clone)]
pub struct Profile {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    command: Vec<String>,
    env: BTreeMap<String, String>,
    env_files: BTreeMap<String, PathBuf>,
    args: Vec<String>,
    folders: Vec<PathBuf>,
    unset: Vec<String>,
    usage: Vec<String>,
}

// `env` values may be secrets: Debug shows only the names.
impl fmt::Debug for Profile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Profile")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("command", &self.command)
            .field("env", &self.env.keys().collect::<Vec<_>>())
            .field("env_files", &self.env_files.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn glob_matches(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let Some(first) = parts.next() else {
        return pattern == name;
    };
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let middle: Vec<&str> = parts.collect();
    let Some((last, inner)) = middle.split_last() else {
        return rest.is_empty();
    };
    for part in inner {
        match rest.find(part) {
            Some(at) => {
                rest = rest
                    .get(at.saturating_add(part.len())..)
                    .unwrap_or_default();
            }
            None => return false,
        }
    }
    rest.ends_with(last)
}

fn is_pattern(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '*'))
}

fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_ID_LEN
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

fn expand(home: &Path, text: &str) -> PathBuf {
    text.strip_prefix("~/")
        .map_or_else(|| PathBuf::from(text), |rest| home.join(rest))
}

pub fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

impl Profile {
    pub fn builtin() -> Self {
        Self {
            id: DEFAULT_ID.to_owned(),
            label: "Claude".to_owned(),
            kind: Kind::Claude,
            command: vec!["claude".to_owned()],
            env: BTreeMap::new(),
            env_files: BTreeMap::new(),
            args: Vec::new(),
            folders: Vec::new(),
            unset: default_unset(),
            usage: Vec::new(),
        }
    }

    fn terminal(id: &str, command: Vec<String>, env: BTreeMap<String, String>) -> Self {
        Self {
            id: id.to_owned(),
            label: id.to_owned(),
            kind: Kind::Terminal,
            command,
            env,
            env_files: BTreeMap::new(),
            args: Vec::new(),
            folders: Vec::new(),
            unset: default_unset(),
            usage: Vec::new(),
        }
    }

    fn from_raw(raw: Raw, home: &Path) -> Result<Self> {
        if !is_id(&raw.id) {
            bail!("Invalid profile id (use a-z, 0-9, - and _, up to {MAX_ID_LEN})");
        }
        let id = raw.id;
        let command = raw.command.unwrap_or_else(|| match raw.kind {
            Kind::Claude => vec!["claude".to_owned()],
            Kind::Terminal => Vec::new(),
        });
        if raw.kind == Kind::Claude && command.is_empty() {
            bail!("Profile {id}: type claude needs a command");
        }
        let names = raw.env.keys().chain(raw.env_files.keys());
        if names.into_iter().any(|name| !is_name(name))
            || raw.unset.iter().any(|name| !is_pattern(name))
        {
            bail!("Profile {id}: invalid variable name");
        }
        Ok(Self {
            label: raw
                .label
                .filter(|label| !label.trim().is_empty())
                .unwrap_or_else(|| id.clone()),
            id,
            kind: raw.kind,
            command,
            env: raw.env,
            env_files: raw
                .env_files
                .into_iter()
                .map(|(name, path)| (name, expand(home, &path)))
                .collect(),
            args: raw.args,
            folders: raw
                .folders
                .iter()
                .map(|folder| {
                    let path = expand(home, folder);
                    path.canonicalize().unwrap_or(path)
                })
                .collect(),
            unset: raw.unset,
            usage: raw
                .usage
                .iter()
                .map(|part| expand(home, part).to_string_lossy().into_owned())
                .collect(),
        })
    }

    pub fn command(&self) -> &[String] {
        &self.command
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }

    pub fn unset_patterns(&self) -> &[String] {
        &self.unset
    }

    pub fn usage_command(&self) -> &[String] {
        &self.usage
    }

    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    // A configured folder that does not exist matches nothing, never "any folder".
    pub fn allows(&self, cwd: &Path) -> bool {
        self.folders.is_empty() || self.folders.iter().any(|folder| cwd.starts_with(folder))
    }

    // The same glob the panes get from the shell `case`: a "*_TOKEN" pattern must strip it from app sessions too.
    pub fn is_unset(&self, name: &str) -> bool {
        self.unset.iter().any(|pattern| glob_matches(pattern, name))
    }

    pub fn matches_host(&self, host: &str) -> bool {
        self.env
            .get(BASE_URL)
            .and_then(|url| host_of(url))
            .is_some_and(|own| own == host)
    }

    pub fn plain_env(&self, name: &str) -> Option<&str> {
        self.env.get(name).map(String::as_str)
    }

    pub fn defines(&self, name: &str) -> bool {
        self.env.contains_key(name) || self.env_files.contains_key(name)
    }

    // Never returned or logged: only the caller spawning the process sees the values.
    pub fn resolved_env(&self) -> Result<Vec<(String, String)>> {
        let mut resolved: Vec<(String, String)> = self
            .env
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        for (name, path) in &self.env_files {
            let content = std::fs::read_to_string(path)
                .with_context(|| format!("Secret file for {name} is missing"))?;
            let value = content.trim();
            if value.is_empty() {
                bail!("Secret file for {name} is empty");
            }
            resolved.push((name.clone(), value.to_owned()));
        }
        Ok(resolved)
    }

    pub fn summary(&self) -> Value {
        json!({
            "id": self.id,
            "label": self.label,
            "type": self.kind.label(),
            "folders": self.folders.iter().map(|folder| folder.to_string_lossy()).collect::<Vec<_>>(),
        })
    }
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

// Only looks for the file: nothing is executed.
fn find_in_path(name: &str, path: Option<&OsStr>) -> Option<String> {
    std::env::split_paths(path?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| is_executable(candidate))
        .and_then(|candidate| candidate.to_str().map(str::to_owned))
}

fn router_profile(dir: &Path) -> Option<Profile> {
    let id = dir.file_name()?.to_str()?.to_ascii_lowercase();
    if !is_id(&id) {
        return None;
    }
    let file = dir.join("settings.json");
    if std::fs::metadata(&file).ok()?.len() > MAX_SETTINGS_BYTES {
        return None;
    }
    let settings: Value = serde_json::from_slice(&std::fs::read(&file).ok()?).ok()?;
    let url = settings.pointer("/env/ANTHROPIC_BASE_URL")?.as_str()?;
    host_of(url)?;
    // The key cannot be read safely: the profile opens a terminal and the user types the command.
    let env = BTreeMap::from([(BASE_URL.to_owned(), url.to_owned())]);
    Some(Profile::terminal(&id, Vec::new(), env))
}

fn discover(home: &Path, path: Option<&OsStr>) -> Vec<Profile> {
    let mut found: Vec<Profile> = TERMINAL_CLIS
        .iter()
        .filter_map(|name| {
            let executable = find_in_path(name, path)?;
            Some(Profile::terminal(name, vec![executable], BTreeMap::new()))
        })
        .collect();
    if let Ok(entries) = std::fs::read_dir(home.join(".config")) {
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        dirs.sort();
        found.extend(dirs.iter().filter_map(|dir| router_profile(dir)));
    }
    found
}

pub fn load(dir: &Path, home: &Path) -> Result<Vec<Profile>> {
    let mut profiles = vec![Profile::builtin()];
    // A discovered profile never replaces an existing one; only the file overrides.
    for found in discover(home, std::env::var_os("PATH").as_deref()) {
        if profiles.iter().all(|profile| profile.id != found.id) {
            profiles.push(found);
        }
    }
    let text = match std::fs::read_to_string(dir.join("profiles.json")) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(profiles),
        Err(error) => return Err(error).context("could not read profiles.json"),
    };
    let raws: Vec<Raw> = serde_json::from_str(&text).context("invalid profiles.json")?;
    for raw in raws {
        let profile = Profile::from_raw(raw, home)?;
        match profiles.iter_mut().find(|slot| slot.id == profile.id) {
            Some(slot) => *slot = profile,
            None => profiles.push(profile),
        }
    }
    Ok(profiles)
}
