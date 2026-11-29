use std::fmt::Write as _;
use std::io::{IsTerminal, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream as BlockingStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use qrcode::QrCode;
use qrcode::render::unicode::Dense1x2;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

use crate::http::App;

const CLIENT_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_COMMAND_BYTES: u64 = 1024;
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
            Ok(text)
        }
        ("revoke", id) => Ok(if app.auth.revoke(id)? {
            "revoked\n".into()
        } else {
            "not found\n".into()
        }),
        _ => Ok("usage: pair | devices | revoke <id>\n".into()),
    }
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

pub fn call(path: &Path, command: &str) -> Result<()> {
    let answer = request(path, command)?;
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
