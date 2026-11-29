use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::http::App;
use crate::status;

use super::Kind;

const TICK: Duration = Duration::from_secs(3);
const STUCK_AFTER: Duration = Duration::from_mins(10);
// A terminal session can vanish for one read while its file is rewritten.
const MISSING_TICKS: u8 = 2;

#[derive(Debug)]
struct Observed {
    id: String,
    status: String,
    activity: u64,
}

#[derive(Debug)]
struct Tracked {
    status: String,
    activity: u64,
    changed: Instant,
    stuck_sent: bool,
    missing: u8,
}

fn observe(app: &App) -> Vec<Observed> {
    let mut seen: Vec<Observed> = app
        .sessions
        .observe()
        .into_iter()
        .map(|(id, status, activity)| Observed {
            id,
            status: status.to_owned(),
            activity,
        })
        .collect();
    seen.extend(app.terminals().iter().map(|entry| Observed {
        id: entry.session_id().to_owned(),
        status: entry.status().to_owned(),
        activity:
            std::fs::metadata(entry.transcript(&app.config.home)).map_or(0, |meta| meta.len()),
    }));
    seen
}

fn transition(before: &str, after: &str) -> Option<Kind> {
    if before == after {
        return None;
    }
    match (before, after) {
        (_, status::WAITING) => Some(Kind::Waiting),
        (status::BUSY, status::IDLE) => Some(Kind::Finished),
        (_, status::CLOSED) => Some(Kind::Ended),
        _ => None,
    }
}

// A session seen for the first time only starts being tracked: restarting the daemon must not notify about the past.
fn advance(
    known: &mut HashMap<String, Tracked>,
    observed: &[Observed],
    now: Instant,
) -> Vec<(Kind, String)> {
    let mut events = Vec::new();
    for item in observed {
        let Some(tracked) = known.get_mut(&item.id) else {
            known.insert(
                item.id.clone(),
                Tracked {
                    status: item.status.clone(),
                    activity: item.activity,
                    changed: now,
                    stuck_sent: false,
                    missing: 0,
                },
            );
            continue;
        };
        tracked.missing = 0;
        if let Some(kind) = transition(&tracked.status, &item.status) {
            events.push((kind, item.id.clone()));
        }
        if tracked.status != item.status || tracked.activity != item.activity {
            tracked.changed = now;
            tracked.stuck_sent = false;
        }
        tracked.status.clone_from(&item.status);
        tracked.activity = item.activity;
        if tracked.status == status::BUSY
            && !tracked.stuck_sent
            && now.duration_since(tracked.changed) >= STUCK_AFTER
        {
            tracked.stuck_sent = true;
            events.push((Kind::Stuck, item.id.clone()));
        }
    }
    let present: HashSet<&str> = observed.iter().map(|item| item.id.as_str()).collect();
    known.retain(|id, tracked| {
        if present.contains(id.as_str()) {
            return true;
        }
        tracked.missing = tracked.missing.saturating_add(1);
        if tracked.missing < MISSING_TICKS {
            return true;
        }
        if tracked.status != status::CLOSED {
            events.push((Kind::Ended, id.clone()));
        }
        false
    });
    events
}

pub async fn watch(app: Arc<App>) {
    let mut known = HashMap::new();
    loop {
        tokio::time::sleep(TICK).await;
        let events = advance(&mut known, &observe(&app), Instant::now());
        let paired: HashSet<String> = app
            .auth
            .devices()
            .into_iter()
            .map(|device| device.id)
            .collect();
        app.push.prune(&paired);
        for (kind, id) in events {
            app.push.notify(kind, &id, &paired);
        }
    }
}
