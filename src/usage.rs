use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Mutex as SyncMutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::{Instant, timeout};

use crate::events::now_ms;
use crate::profile::Profile;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(20);
const CACHE_FOR: Duration = Duration::from_mins(1);
// The file only changes when a session redraws the statusline: too old is not current usage.
const STATUSLINE_FRESH: Duration = Duration::from_mins(15);
const WINDOWS: [(&str, &str); 2] = [
    ("five_hour", "Claude, 5 horas"),
    ("seven_day", "Claude, semana"),
];

fn limit(name: &str, left: f64, resets_at: &Value) -> Value {
    json!({ "name": name, "leftPercent": left.clamp(0.0, 100.0), "resetsAt": resets_at })
}

#[derive(Debug, Clone, Copy)]
struct Window {
    used: f64,
    resets_at: Option<u64>,
    seen_at: SystemTime,
}

fn is_fresh(at: SystemTime) -> bool {
    at.elapsed().is_ok_and(|age| age < STATUSLINE_FRESH)
}

// Only valid data goes in: null rate_limits brings no window and does not erase the last one.
fn read_windows(home: &Path) -> Vec<(&'static str, Window)> {
    let file = home.join(".claude/state/statusline-last.json");
    let Some(seen_at) = std::fs::metadata(&file)
        .and_then(|meta| meta.modified())
        .ok()
        .filter(|at| is_fresh(*at))
    else {
        return Vec::new();
    };
    let Some(status) = std::fs::read(&file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    else {
        return Vec::new();
    };
    WINDOWS
        .iter()
        .filter_map(|(key, _)| {
            let window = status.pointer(&format!("/rate_limits/{key}"))?;
            Some((
                *key,
                Window {
                    used: window.get("used_percentage")?.as_f64()?,
                    resets_at: window.get("resets_at").and_then(Value::as_u64),
                    seen_at,
                },
            ))
        })
        .collect()
}

fn reset_of(text: &str) -> Value {
    // Dates come as ISO; "undefined" and "null" mean absent.
    if text.starts_with(|c: char| c.is_ascii_digit()) {
        json!(text)
    } else {
        Value::Null
    }
}

// "conta empresa <janela>: restam 40% reset=<ISO>"
fn remaining_line(label: &str, line: &str) -> Option<Value> {
    let (name, rest) = line.split_once(": restam ")?;
    let (percent, tail) = rest.split_once('%')?;
    let left = percent
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|left| left.is_finite())?;
    let resets_at = tail
        .trim()
        .strip_prefix("reset=")
        .map_or(Value::Null, reset_of);
    Some(limit(&format!("{label}, {name}"), left, &resets_at))
}

// "pessoal enabled=true dia=<gasto>/<teto> reset=<ISO> semana=<gasto>/<teto> reset=<ISO>"
fn spending_line(label: &str, line: &str) -> Vec<Value> {
    let mut found: Vec<Value> = Vec::new();
    let Some(fields) = line.strip_prefix("pessoal enabled=true ") else {
        return found;
    };
    let mut takes_reset = false;
    for field in fields.split_whitespace() {
        let Some((key, value)) = field.split_once('=') else {
            continue;
        };
        if key == "reset" {
            if std::mem::take(&mut takes_reset)
                && let Some(entry) = found.last_mut().and_then(Value::as_object_mut)
            {
                entry.insert("resetsAt".to_owned(), reset_of(value));
            }
            continue;
        }
        let name = match key {
            "dia" => "pessoal, dia",
            "semana" => "pessoal, semana",
            _ => continue,
        };
        let number = |text: &str| text.parse::<f64>().ok().filter(|number| number.is_finite());
        let left = value.split_once('/').and_then(|(spent, cap)| {
            let cap = number(cap).filter(|cap| *cap > 0.0)?;
            Some((cap - number(spent)?) / cap * 100.0)
        });
        takes_reset = left.is_some();
        if let Some(left) = left {
            found.push(limit(&format!("{label}, {name}"), left, &Value::Null));
        }
    }
    found
}

fn parse(label: &str, output: &str) -> Vec<Value> {
    output
        .lines()
        .flat_map(|line| {
            let mut found = spending_line(label, line);
            found.extend(remaining_line(label, line));
            found
        })
        .collect()
}

async fn run(profile: &Profile) -> Vec<Value> {
    let Some((program, arguments)) = profile.usage_command().split_first() else {
        return Vec::new();
    };
    let output = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    match timeout(COMMAND_TIMEOUT, output).await {
        Ok(Ok(output)) if output.status.success() => {
            parse(&profile.label, &String::from_utf8_lossy(&output.stdout))
        }
        // The output is not logged: it is the user's command and may print anything.
        _ => {
            tracing::warn!(profile = %profile.id, "comando de uso falhou");
            Vec::new()
        }
    }
}

#[derive(Debug, Default)]
pub struct Usage {
    cache: Mutex<HashMap<String, (Instant, Vec<Value>)>>,
    windows: SyncMutex<HashMap<&'static str, Window>>,
}

impl Usage {
    pub fn sample(&self, home: &Path) {
        let found = read_windows(home);
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(found);
    }

    fn claude_limits(&self) -> Vec<Value> {
        let now = now_ms() / 1000;
        let windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        WINDOWS
            .iter()
            .filter_map(|(key, name)| {
                let window = windows.get(key)?;
                // The window rolled over, or nobody confirmed the number for too long: not current usage.
                if !is_fresh(window.seen_at) || window.resets_at.is_some_and(|at| at <= now) {
                    return None;
                }
                Some(limit(name, 100.0 - window.used, &json!(window.resets_at)))
            })
            .collect()
    }

    pub async fn limits(&self, home: &Path, profiles: &[Profile]) -> Vec<Value> {
        self.sample(home);
        let mut limits = self.claude_limits();
        // Locked while running: concurrent requests do not run the command in parallel.
        let mut cache = self.cache.lock().await;
        for profile in profiles {
            if profile.usage_command().is_empty() {
                continue;
            }
            let fresh = cache
                .get(&profile.id)
                .filter(|(at, _)| at.elapsed() < CACHE_FOR)
                .map(|(_, found)| found.clone());
            let found = if let Some(found) = fresh {
                found
            } else {
                let found = run(profile).await;
                cache.insert(profile.id.clone(), (Instant::now(), found.clone()));
                found
            };
            limits.extend(found);
        }
        drop(cache);
        limits
    }
}
