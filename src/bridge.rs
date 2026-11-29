use std::io::Write as _;
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use tokio::time::{Instant, sleep};

use crate::auth::random_token;
use crate::config::config_dir;
use crate::events::now_ms;

const ALIVE_FOR: Duration = Duration::from_secs(5);
const CONSUME_TIMEOUT: Duration = Duration::from_secs(5);
const CONSUME_POLL: Duration = Duration::from_millis(100);

// The id becomes a folder name: no separators and no "..".
fn inbox(home: &Path, session_id: &str) -> Option<PathBuf> {
    let is_safe = !session_id.is_empty()
        && session_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    is_safe.then(|| config_dir(home).join("inbox").join(session_id))
}

pub fn is_live(home: &Path, session_id: &str) -> bool {
    inbox(home, session_id)
        .and_then(|dir| std::fs::metadata(dir.join("alive")).ok())
        .and_then(|meta| meta.modified().ok())
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age < ALIVE_FOR)
}

pub async fn deliver(home: &Path, session_id: &str, command: &Value) -> Result<()> {
    let dir = inbox(home, session_id).context("Invalid session")?;
    if !is_live(home, session_id) {
        bail!("The bridge for this session is not active");
    }
    // The mod creates folders with the default umask; the content becomes a prompt, so only the owner may enter.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    let token = random_token()?;
    // The mod consumes every *.json: the temporary file must not use that extension.
    let temporary = dir.join(format!("{token}.tmp"));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?
        .write_all(command.to_string().as_bytes())?;
    let request = dir.join(format!("{}-{token}.json", now_ms()));
    std::fs::rename(&temporary, &request)?;
    await_consumption(&request).await
}

// A request left in the folder would run when the conversation came back, maybe days later.
async fn await_consumption(request: &Path) -> Result<()> {
    let started = Instant::now();
    while request.try_exists()? {
        if started.elapsed() >= CONSUME_TIMEOUT {
            match std::fs::remove_file(request) {
                Ok(()) => bail!("The session did not receive the request: nothing was sent"),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                Err(error) => return Err(error.into()),
            }
        }
        sleep(CONSUME_POLL).await;
    }
    Ok(())
}
