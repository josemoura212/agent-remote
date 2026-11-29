use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Mutex as SyncMutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::{Instant, timeout};

use crate::clock::now_ms;
use crate::profile::Profile;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(20);
const CACHE_FOR: Duration = Duration::from_mins(1);
// The file only changes when a session redraws the statusline: too old is not current usage.
const STATUSLINE_FRESH: Duration = Duration::from_mins(15);
const REMAINING_MARKERS: [&str; 2] = [": remaining ", ": restam "];
const SPENDING_PREFIXES: [&str; 2] = ["personal enabled=true ", "pessoal enabled=true "];
const WINDOWS: [(&str, &str); 2] = [
    ("five_hour", "Claude, 5 hours"),
    ("seven_day", "Claude, week"),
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

// "<window>: remaining 40% reset=<ISO>"; "restam" is the Portuguese spelling of "remaining".
fn remaining_line(label: &str, line: &str) -> Option<Value> {
    let (name, rest) = REMAINING_MARKERS
        .iter()
        .find_map(|marker| line.split_once(marker))?;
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

// "personal enabled=true day=<spent>/<cap> reset=<ISO> week=<spent>/<cap> reset=<ISO>"; "pessoal", "dia"
// and "semana" are the Portuguese spellings of "personal", "day" and "week".
fn spending_line(label: &str, line: &str) -> Vec<Value> {
    let mut found: Vec<Value> = Vec::new();
    let Some(fields) = SPENDING_PREFIXES
        .iter()
        .find_map(|prefix| line.strip_prefix(prefix))
    else {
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
            "day" | "dia" => "personal, day",
            "week" | "semana" => "personal, week",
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
            tracing::warn!(profile = %profile.id, "usage command failed");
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

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{parse, reset_of};

    const ENGLISH: &str = "Acme, 5h: remaining 40% reset=2026-11-30T10:00:00Z\n\
        personal enabled=true day=2.5/10 reset=2026-11-30T00:00:00Z week=5/20 reset=2026-12-06T00:00:00Z\n";
    const PORTUGUESE: &str = "Acme, 5h: restam 40% reset=2026-11-30T10:00:00Z\n\
        pessoal enabled=true dia=2.5/10 reset=2026-11-30T00:00:00Z semana=5/20 reset=2026-12-06T00:00:00Z\n";

    fn left(limit: &Value) -> f64 {
        limit["leftPercent"].as_f64().unwrap_or(f64::NAN)
    }

    #[test]
    fn english_and_portuguese_give_the_same_limits() {
        let english = parse("Work", ENGLISH);
        let portuguese = parse("Work", PORTUGUESE);
        assert_eq!(english.len(), 3);
        assert_eq!(english, portuguese);
    }

    #[test]
    fn reads_remaining_and_spending_values() {
        let found = parse("Work", ENGLISH);
        let names: Vec<&str> = found
            .iter()
            .filter_map(|limit| limit["name"].as_str())
            .collect();
        assert_eq!(
            names,
            [
                "Work, Acme, 5h",
                "Work, personal, day",
                "Work, personal, week"
            ]
        );
        assert!((left(&found[0]) - 40.0).abs() < 1e-9);
        assert!((left(&found[1]) - 75.0).abs() < 1e-9);
        assert!((left(&found[2]) - 75.0).abs() < 1e-9);
        assert_eq!(found[1]["resetsAt"], json!("2026-11-30T00:00:00Z"));
        assert_eq!(found[2]["resetsAt"], json!("2026-12-06T00:00:00Z"));
    }

    #[test]
    fn disabled_spending_is_ignored() {
        let text = "personal enabled=false day=1/10 reset=2026-11-30T00:00:00Z\n";
        assert_eq!(parse("Work", text).len(), 0);
    }

    #[test]
    fn rejects_non_finite_and_zero_cap_values() {
        assert_eq!(
            parse("Work", "Acme: remaining NaN% reset=2026-11-30T00:00:00Z\n").len(),
            0
        );
        let zero_cap = parse(
            "Work",
            "personal enabled=true day=1/0 reset=2026-11-30T00:00:00Z\n",
        );
        assert_eq!(zero_cap.len(), 0);
    }

    #[test]
    fn clamps_overspent_to_zero_left() {
        let found = parse(
            "Work",
            "personal enabled=true week=30/20 reset=2026-12-06T00:00:00Z\n",
        );
        assert_eq!(found.len(), 1);
        assert!(left(&found[0]).abs() < 1e-9);
    }

    #[test]
    fn absent_reset_becomes_null() {
        let found = parse("Work", "Acme: remaining 10% reset=undefined\n");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["resetsAt"], Value::Null);
        assert_eq!(reset_of("null"), Value::Null);
    }

    #[test]
    fn unrelated_lines_yield_nothing() {
        assert_eq!(parse("Work", "hello\nremaining 40%\n").len(), 0);
    }
}
