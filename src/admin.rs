use std::fmt::Write as _;
use std::io::{IsTerminal, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream as BlockingStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use std::collections::HashSet;

use anyhow::{Context, Result, bail};
use qrcode::QrCode;
use qrcode::render::unicode::Dense1x2;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

use crate::auth::is_terminal_control;
use crate::http::App;
use crate::push;

const CLIENT_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_COMMAND_BYTES: u64 = 4096;
const MAX_MESSAGE_CHARS: usize = 300;
const MAX_TITLE_CHARS: usize = 60;
const ACCEPT_RETRY: Duration = Duration::from_secs(1);
const FAILED: &str = "error:";

fn reply(app: &App, command: &str) -> Result<String> {
    match command.split_once(' ').unwrap_or((command, "")) {
        ("pair", _) => {
            let code = app.auth.new_pairing_code()?;
            let origin = app.config.public.as_ref().map_or_else(
                || format!("http://{}", app.config.address),
                |public| public.origin.clone(),
            );
            Ok(format!(
                "{origin}/#pair={code}\nValid for 5 minutes, single use.\n"
            ))
        }
        ("devices", _) => {
            let mut text = String::new();
            for device in app.auth.devices() {
                writeln!(text, "{}  {}", device.id, device.name)?;
            }
            if text.is_empty() {
                text.push_str("no paired devices\n");
            }
            Ok(text)
        }
        ("revoke", id) => Ok(if app.auth.revoke(id)? {
            "revoked\n".into()
        } else {
            "not found\n".into()
        }),
        ("notify", request) => notify(app, request),
        // An error, not usage text: a caller that sends a command this daemon lacks must not read it as done.
        _ => bail!("Unknown command for this daemon: restart it after updating agent-remote"),
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct NotifyRequest {
    text: String,
    #[serde(default)]
    session: Option<String>,
    #[serde(default)]
    pid: Option<u32>,
}

// Without a known session the notification still goes out, opening the session list. Only a session name the
// owner chose becomes the title: a folder would put the repository name on the Lock Screen.
fn sender_of(app: &App, request: &NotifyRequest) -> (String, String) {
    if let Some((id, name)) = request.pid.and_then(|pid| app.sessions.by_pid(pid)) {
        return (push::route_of(&id), name);
    }
    let terminal = request.session.as_deref().and_then(|id| {
        app.terminals()
            .into_iter()
            .find(|entry| entry.session_id() == id)
    });
    terminal.map_or_else(
        || ("/".to_owned(), String::new()),
        |entry| {
            let name = entry.name().map(str::to_owned).unwrap_or_default();
            (push::route_of(entry.session_id()), name)
        },
    )
}

// The same characters the approval card escapes: invisible, reordering or blank-looking text could pass a forged
// notice off as a system one.
fn is_hidden(letter: char) -> bool {
    is_terminal_control(letter)
        || matches!(
            letter,
            '\u{00a0}'
                | '\u{00ad}'
                | '\u{034f}'
                | '\u{0600}'..='\u{0605}'
                | '\u{06dd}'
                | '\u{070f}'
                | '\u{115f}'..='\u{1160}'
                | '\u{1680}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{2000}'..='\u{200f}'
                | '\u{202f}'
                | '\u{205f}'..='\u{206f}'
                | '\u{2800}'
                | '\u{3000}'
                | '\u{3164}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff0}'..='\u{fffb}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

fn notify(app: &App, request: &str) -> Result<String> {
    let request: NotifyRequest = serde_json::from_str(request).context("invalid notify request")?;
    let body: String = request
        .text
        .chars()
        .filter(|letter| !is_hidden(*letter) || *letter == '\n')
        .take(MAX_MESSAGE_CHARS)
        .collect();
    if body.trim().is_empty() {
        bail!("The message is empty");
    }
    let (route, name) = sender_of(app, &request);
    let title = name
        .chars()
        .filter(|letter| !is_hidden(*letter))
        .take(MAX_TITLE_CHARS)
        .collect();
    let paired: HashSet<String> = app
        .auth
        .devices()
        .into_iter()
        .map(|device| device.id)
        .collect();
    let outcome = app.push.message(
        &route,
        &push::Text {
            title,
            body: body.trim().to_owned(),
        },
        &paired,
    )?;
    if outcome.queued == 0 && outcome.over_budget > 0 {
        bail!("The hourly limit of messages was reached: try again later");
    }
    if outcome.queued == 0 {
        bail!(
            "No device receives messages: turn on notifications in the app, or unmute \"Message from the agent\""
        );
    }
    // Queued, not delivered: the push service answers after this command returns.
    Ok(format!("queued for {} device(s)\n", outcome.queued))
}

async fn serve(app: Arc<App>, stream: UnixStream) -> Result<()> {
    let (read, mut write) = stream.into_split();
    let mut line = String::new();
    BufReader::new(read.take(MAX_COMMAND_BYTES))
        .read_line(&mut line)
        .await?;
    let answer = reply(&app, line.trim()).unwrap_or_else(|error| format!("{FAILED}{error:#}\n"));
    write.write_all(answer.as_bytes()).await?;
    Ok(())
}

pub fn bind(path: &Path) -> Result<UnixListener> {
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

pub async fn listen(app: Arc<App>, listener: UnixListener) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                // A client that connects and stays silent must not block pair and revoke for others.
                let app = Arc::clone(&app);
                tokio::spawn(async move {
                    match timeout(CLIENT_TIMEOUT, serve(app, stream)).await {
                        Ok(Ok(())) => {}
                        Ok(Err(error)) => tracing::warn!(%error, "local command failed"),
                        Err(_) => tracing::warn!("local command timed out"),
                    }
                });
            }
            // accept fails without a free descriptor: returning would leave the owner without pair and revoke.
            Err(error) => {
                tracing::error!(%error, "local socket rejected a connection");
                tokio::time::sleep(ACCEPT_RETRY).await;
            }
        }
    }
}

fn request(path: &Path, command: &str) -> Result<String> {
    let mut stream = BlockingStream::connect(path).context("the daemon is not running")?;
    writeln!(stream, "{command}")?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    Ok(answer)
}

// Fixed black on white: with theme colours a dark terminal would invert the code.
fn qr(link: &str) -> Result<String> {
    let image = QrCode::new(link)?.render::<Dense1x2>().build();
    let mut painted = String::new();
    for line in image.lines() {
        writeln!(painted, "\u{1b}[30;107m{line}\u{1b}[0m")?;
    }
    Ok(painted)
}

/// Builds the `notify` command; inside a Claude Code session the variables name the sending session.
pub fn notify_command(text: &str) -> Result<String> {
    let request = NotifyRequest {
        // Cut here: the daemon reads one bounded line, and a longer one would arrive as broken JSON.
        text: text.chars().take(MAX_MESSAGE_CHARS).collect(),
        session: std::env::var("CLAUDE_CODE_SESSION_ID").ok(),
        pid: std::env::var("CLAUDE_PID")
            .ok()
            .and_then(|pid| pid.parse().ok()),
    };
    Ok(format!("notify {}", serde_json::to_string(&request)?))
}

pub fn call(path: &Path, command: &str) -> Result<()> {
    let answer = request(path, command)?;
    // The daemon closes without a word when it times out or cannot read the line.
    if answer.is_empty() {
        anyhow::bail!("the daemon did not answer");
    }
    if let Some(reason) = answer.strip_prefix(FAILED) {
        anyhow::bail!("{}", reason.trim());
    }
    let mut output = std::io::stdout();
    if command == "pair"
        && output.is_terminal()
        && let Some(link) = answer.lines().next()
        && (link.starts_with("http://") || link.starts_with("https://"))
    {
        output.write_all(qr(link)?.as_bytes())?;
    }
    output.write_all(answer.as_bytes())?;
    Ok(())
}
