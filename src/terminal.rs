use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::mpsc;

use crate::bridge;
use crate::events::normalize;
use crate::names::is_plain_name;
use crate::profile::{self, DEFAULT_ID, Profile};
use crate::queue::{self, Queue};
use crate::status;
use crate::tmux;

const TAIL_BYTES: u64 = 4 * 1024 * 1024;
const BACKLOG: usize = 300;
const POLL: Duration = Duration::from_secs(1);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registry {
    pid: u32,
    session_id: String,
    cwd: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    entrypoint: Option<String>,
    #[serde(default)]
    proc_start: Option<String>,
    #[serde(default)]
    updated_at: Option<u64>,
}

fn is_alive(entry: &Registry) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{}/stat", entry.pid)) else {
        return false;
    };
    // The process name may contain spaces: fields are only reliable after the last ")".
    let Some((_, rest)) = stat.rsplit_once(')') else {
        return false;
    };
    // A zombie has already exited: only the parent still has to reap it.
    if rest.split_whitespace().next() == Some("Z") {
        return false;
    }
    let process_start = rest.split_whitespace().nth(19);
    // An entry without procStart cannot prove the pid is the same process: treated as dead.
    entry
        .proc_start
        .as_deref()
        .is_some_and(|registered| process_start == Some(registered))
}

fn read_environ(pid: u32) -> std::io::Result<Vec<u8>> {
    std::fs::read(format!("/proc/{pid}/environ"))
}

fn env_value<'a>(environ: &'a [u8], name: &str) -> Option<&'a [u8]> {
    environ
        .split(|byte| *byte == 0)
        .find_map(|var| var.strip_prefix(name.as_bytes())?.strip_prefix(b"="))
}

fn env_text<'a>(environ: &'a [u8], name: &str) -> Option<&'a str> {
    std::str::from_utf8(env_value(environ, name)?).ok()
}

// Only the ANTHROPIC_BASE_URL host leaves the process environment; no other value is kept.
pub fn base_host_of(pid: u32) -> Option<String> {
    let environ = read_environ(pid).ok()?;
    profile::host_of(env_text(&environ, "ANTHROPIC_BASE_URL")?)
}

// Only presence leaves this function: the value is never kept or returned.
pub fn first_set_of<'a>(pid: u32, names: &[&'a str]) -> Result<Option<&'a str>> {
    let environ = read_environ(pid).context("could not read the session environment")?;
    Ok(names
        .iter()
        .copied()
        .find(|name| env_value(&environ, name).is_some_and(|value| !value.is_empty())))
}

pub fn list(home: &Path, own_pids: &[u32]) -> Vec<Registry> {
    let Ok(files) = std::fs::read_dir(home.join(".claude/sessions")) else {
        return Vec::new();
    };
    files
        .filter_map(Result::ok)
        .filter_map(|file| std::fs::read(file.path()).ok())
        .filter_map(|bytes| serde_json::from_slice::<Registry>(&bytes).ok())
        .filter(|entry| {
            // The id becomes a transcript file name.
            is_plain_name(&entry.session_id)
                && entry.kind.as_deref() == Some("interactive")
                && entry.entrypoint.as_deref() != Some("sdk-cli")
                && !own_pids.contains(&entry.pid)
                && is_alive(entry)
        })
        .collect()
}

fn pane_of(pid: u32) -> Option<u32> {
    let environ = read_environ(pid).ok()?;
    let path = env_text(&environ, "TMUX")?.split(',').next()?;
    // Only our socket: the daemon never types into a tmux the user opened for something else.
    let is_ours = Path::new(path)
        .file_name()
        .is_some_and(|name| name == tmux::socket());
    is_ours
        .then(|| env_text(&environ, "TMUX_PANE").and_then(tmux::pane_number))
        .flatten()
}

impl Registry {
    pub fn pane(&self) -> Option<u32> {
        pane_of(self.pid)
    }

    pub const fn pid(&self) -> u32 {
        self.pid
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn status(&self) -> &str {
        self.status.as_deref().unwrap_or(status::IDLE)
    }

    pub fn is_running(&self) -> bool {
        is_alive(self)
    }

    pub fn is_waiting(&self) -> bool {
        self.status.as_deref() == Some(status::WAITING)
    }

    pub fn summary(&self, profiles: &[Profile], home: &Path) -> Value {
        let kind = base_host_of(self.pid)
            .and_then(|host| profiles.iter().find(|profile| profile.matches_host(&host)))
            .map_or(DEFAULT_ID, |profile| profile.id.as_str());
        let folder = Path::new(&self.cwd)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let pane = self.pane();
        json!({
            "id": self.session_id,
            "source": "terminal",
            "kind": kind,
            "name": self.name.clone().or(folder),
            "cwd": self.cwd,
            "status": self.status(),
            "pending": 0,
            "pane": pane,
            "bridge": pane.is_none() && bridge::is_live(home, &self.session_id),
            "updatedAt": self.updated_at.unwrap_or_default(),
        })
    }

    pub fn cwd(&self) -> &str {
        &self.cwd
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn transcript(&self, home: &Path) -> PathBuf {
        let project: String = self
            .cwd
            .chars()
            .map(|letter| {
                if letter.is_ascii_alphanumeric() {
                    letter
                } else {
                    '-'
                }
            })
            .collect();
        home.join(".claude/projects")
            .join(project)
            .join(format!("{}.jsonl", self.session_id))
    }
}

async fn read_from(path: &Path, offset: u64) -> std::io::Result<Vec<u8>> {
    let mut file = tokio::fs::File::open(path).await?;
    file.seek(SeekFrom::Start(offset)).await?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).await?;
    Ok(bytes)
}

fn take_events(carry: &mut Vec<u8>, skip_partial: &mut bool, queued: &mut Queue) -> Vec<Value> {
    let mut events = Vec::new();
    while let Some(end) = carry.iter().position(|byte| *byte == b'\n') {
        let line: Vec<u8> = carry.drain(..=end).collect();
        if std::mem::take(skip_partial) {
            continue;
        }
        if let Ok(message) = serde_json::from_slice::<Value>(&line) {
            queued.apply(&message);
            events.extend(normalize(&message));
        }
    }
    events
}

pub async fn follow(path: PathBuf, events: mpsc::Sender<Value>) {
    let size = tokio::fs::metadata(&path)
        .await
        .map_or(0, |meta| meta.len());
    let mut offset = size.saturating_sub(TAIL_BYTES);
    let mut skip_partial = offset > 0;
    let mut carry = Vec::new();
    let mut limit = BACKLOG;
    let mut queued = Queue::default();
    let mut shown = Vec::new();
    while !events.is_closed() {
        let fresh = read_from(&path, offset).await.unwrap_or_default();
        offset = offset.saturating_add(u64::try_from(fresh.len()).unwrap_or_default());
        carry.extend(fresh);
        let batch = take_events(&mut carry, &mut skip_partial, &mut queued);
        let skipped = batch.len().saturating_sub(limit);
        for event in batch.into_iter().skip(skipped) {
            if events.send(event).await.is_err() {
                return;
            }
        }
        limit = usize::MAX;
        let waiting = queued.visible();
        if waiting != shown {
            if events.send(queue::event(&waiting)).await.is_err() {
                return;
            }
            shown = waiting;
        }
        tokio::time::sleep(POLL).await;
    }
}
