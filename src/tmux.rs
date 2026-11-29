use std::fmt::Write as _;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::auth::random_token;
use crate::profile::Profile;

// Does not follow the product name: sessions on another socket become read-only.
const DEFAULT_SOCKET: &str = "rc";
const SHELLS: [&str; 7] = ["bash", "zsh", "sh", "fish", "dash", "ksh", "nu"];
// With Enter right after a paste, Claude Code leaves the text in the box unsent.
const SUBMIT_SETTLE: Duration = Duration::from_secs(1);
const SCROLLBACK: &str = "-300";
const DIALOG_LINES: usize = 15;
// The env file is removed as soon as it is read; the rest of the timeout covers a `sh` that never ran.
const LAUNCHER_GRACE: Duration = Duration::from_secs(30);
const LAUNCH: &str =
    r#". "$1"; rm -f -- "$1"; shift; if [ "$#" -eq 0 ]; then exec "${SHELL:-sh}"; fi; exec "$@""#;
const KEYS: [&str; 25] = [
    "Enter", "Escape", "Up", "Down", "Left", "Right", "Tab", "BTab", "BSpace", "C-c", "C-d", "C-j",
    "1", "2", "3", "Space", "C-r", "C-l", "C-u", "PPage", "NPage", "Home", "End", "y", "n",
];

// RC_TMUX_SOCKET keeps a test daemon from typing or opening panes in the real daemon's tmux.
pub fn socket() -> &'static str {
    static SOCKET: OnceLock<String> = OnceLock::new();
    SOCKET.get_or_init(|| {
        std::env::var("RC_TMUX_SOCKET")
            .ok()
            .filter(|name| {
                !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            })
            .unwrap_or_else(|| DEFAULT_SOCKET.to_owned())
    })
}

#[derive(Debug)]
pub struct Pane {
    pub number: u32,
    pub session: String,
    pub command: String,
    pub cwd: String,
    pub accepts_paste: bool,
}

impl Pane {
    pub fn is_shell(&self) -> bool {
        SHELLS.contains(&self.command.as_str())
    }

    // The native Claude Code install may show the version number as the process name.
    pub fn may_be_claude(&self) -> bool {
        let is_version = self.command.contains('.')
            && self.command.chars().all(|c| c.is_ascii_digit() || c == '.');
        is_version || matches!(self.command.as_str(), "claude" | "node")
    }

    pub fn summary(&self) -> Value {
        json!({
            "id": format!("pane-{}", self.number),
            "source": "shell",
            "kind": "shell",
            "name": self.session,
            "cwd": self.cwd,
            "status": self.command,
            "pane": self.number,
        })
    }
}

fn tmux() -> Command {
    let mut command = Command::new("tmux");
    command.args(["-L", socket()]);
    // The first command creates the server, and every pane would inherit this environment.
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if text.starts_with("CLAUDE") || text.starts_with("ANTHROPIC") || text.starts_with("TMUX") {
            command.env_remove(&name);
        }
    }
    command
}

// tmux reads a trailing ";" as a command separator and swallows it; "\;" arrives as ";".
fn literal(argument: &str) -> String {
    argument
        .strip_suffix(';')
        .map_or_else(|| argument.to_owned(), |head| format!("{head}\\;"))
}

// new-session's "-c" is a format: without doubling "#" the pane opens outside the checked folder.
// Before "[" tmux already keeps the sequence as is, and doubling would change the name.
fn format_literal(text: &str) -> String {
    let mut escaped = String::new();
    let mut hashes = String::new();
    for letter in text.chars() {
        if letter == '#' {
            hashes.push(letter);
            continue;
        }
        if letter != '[' {
            escaped.push_str(&hashes);
        }
        escaped.push_str(&hashes);
        hashes.clear();
        escaped.push(letter);
    }
    escaped.push_str(&hashes);
    escaped.push_str(&hashes);
    escaped
}

async fn run(arguments: &[&str]) -> Result<String> {
    let output = tmux()
        .args(arguments.iter().map(|argument| literal(argument)))
        .output()
        .await
        .context("não consegui rodar o tmux")?;
    if !output.status.success() {
        bail!("tmux: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn target(number: u32) -> String {
    format!("%{number}")
}

pub fn pane_number(text: &str) -> Option<u32> {
    text.strip_prefix('%')?.parse().ok()
}

// TMUX_PANE from another socket is a different pane with the same number: only ours counts.
pub fn own_pane() -> Option<u32> {
    let value = std::env::var("TMUX").ok()?;
    let path = value.split(',').next()?;
    let is_ours = Path::new(path)
        .file_name()
        .is_some_and(|name| name == socket());
    is_ours
        .then(|| {
            std::env::var("TMUX_PANE")
                .ok()
                .and_then(|pane| pane_number(&pane))
        })
        .flatten()
}

// Claude permission dialog on screen: an Enter or text would land in it blindly.
pub fn shows_dialog(screen: &str) -> bool {
    screen.lines().rev().take(DIALOG_LINES).any(|line| {
        line.contains("Do you want to proceed") || line.trim_start().starts_with("❯ 1.")
    })
}

pub async fn panes() -> Vec<Pane> {
    let format = "#{pane_id}\t#{session_name}\t#{pane_current_command}\t#{bracket_paste_flag}\t#{pane_current_path}";
    // With no server running tmux fails, which means there are no panes.
    let Ok(text) = run(&["list-panes", "-a", "-F", format]).await else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(5, '\t');
            Some(Pane {
                number: pane_number(fields.next()?)?,
                session: fields.next()?.to_owned(),
                command: fields.next()?.to_owned(),
                accepts_paste: fields.next()? == "1",
                cwd: fields.next()?.to_owned(),
            })
        })
        .collect()
}

pub async fn screen(number: u32) -> Result<String> {
    let text = run(&[
        "capture-pane",
        "-p",
        "-J",
        "-S",
        SCROLLBACK,
        "-t",
        &target(number),
    ])
    .await?;
    Ok(text.trim_end().to_owned())
}

// Does not submit: the caller checks again for an open request before Enter.
pub async fn type_text(number: u32, text: &str, as_paste: bool) -> Result<()> {
    // Pasted text puts ble.sh in multiline mode, where Enter only breaks the line.
    if as_paste || text.contains('\n') {
        paste(number, text).await?;
    } else {
        run(&["send-keys", "-t", &target(number), "-l", "--", text]).await?;
    }
    tokio::time::sleep(SUBMIT_SETTLE).await;
    Ok(())
}

async fn paste(number: u32, text: &str) -> Result<()> {
    let buffer = format!("rc-{number}");
    let mut child = tmux()
        .args(["load-buffer", "-b", &buffer, "-"])
        .stdin(Stdio::piped())
        .spawn()
        .context("não consegui rodar o tmux")?;
    let mut stdin = child.stdin.take().context("tmux sem stdin")?;
    stdin.write_all(text.as_bytes()).await?;
    drop(stdin);
    if !child.wait().await?.success() {
        bail!("tmux recusou o texto");
    }
    run(&[
        "paste-buffer",
        "-p",
        "-d",
        "-b",
        &buffer,
        "-t",
        &target(number),
    ])
    .await?;
    Ok(())
}

pub async fn send_key(number: u32, key: &str) -> Result<()> {
    if !KEYS.contains(&key) {
        bail!("Tecla não permitida");
    }
    run(&["send-keys", "-t", &target(number), key]).await?;
    Ok(())
}

pub async fn open(cwd: &Path, name: &str) -> Result<u32> {
    spawn_pane(cwd, name, &[]).await
}

async fn spawn_pane(cwd: &Path, name: &str, command: &[String]) -> Result<u32> {
    let name: String = name
        .chars()
        .filter(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'))
        .take(40)
        .collect();
    // tmux rejects duplicate names: a second session in the same folder gets a suffix.
    let name = if !name.is_empty()
        && run(&["has-session", "-t", &format!("={name}")])
            .await
            .is_ok()
    {
        let mut suffix = random_token()?;
        suffix.retain(|letter| letter.is_ascii_alphanumeric());
        suffix.truncate(4);
        format!("{name}-{suffix}")
    } else {
        name
    };
    let cwd = format_literal(&cwd.to_string_lossy());
    let mut arguments = vec![
        "new-session",
        "-d",
        "-P",
        "-F",
        "#{pane_id}",
        "-x",
        "64",
        "-y",
        "50",
        "-c",
        &cwd,
    ];
    if !name.is_empty() {
        arguments.extend(["-s", &name]);
    }
    if !command.is_empty() {
        arguments.push("--");
        arguments.extend(command.iter().map(String::as_str));
    }
    let created = run(&arguments).await?;
    pane_number(created.trim()).context("tmux não devolveu o painel")
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
}

// The profile environment goes through a 0600 file in the runtime dir, read and deleted by the pane itself:
// on the tmux command line (visible in /proc) or in the tmux server environment any process could see it.
fn write_launcher(profile: &Profile) -> Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR não definido")?;
    let dir = Path::new(&runtime).join("agent-remote-launch");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    let mut text = String::new();
    if !profile.unset_patterns().is_empty() {
        let patterns = profile.unset_patterns().join("|");
        writeln!(
            text,
            r#"for v in $(env | cut -d= -f1); do case "$v" in {patterns}) unset "$v";; esac; done"#
        )?;
    }
    for (name, value) in profile.resolved_env()? {
        writeln!(text, "export {name}={}", shell_quote(&value))?;
    }
    let path = dir.join(random_token()?);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    file.write_all(text.as_bytes())?;
    Ok(path)
}

// Separate from opening: a caller that must end another process first learns of profile errors in time.
#[derive(Debug)]
pub struct Launch {
    file: PathBuf,
    command: Vec<String>,
}

impl Launch {
    pub fn prepare(profile: &Profile, command: &[String]) -> Result<Self> {
        let file = write_launcher(profile)?;
        let mut full: Vec<String> = ["sh", "-c", LAUNCH, "sh"]
            .iter()
            .map(|part| (*part).to_owned())
            .collect();
        full.push(file.to_string_lossy().into_owned());
        full.extend(command.iter().cloned());
        Ok(Self {
            file,
            command: full,
        })
    }

    pub fn discard(self) {
        // Best effort: the runtime dir is 0700 and disappears on logout.
        std::fs::remove_file(&self.file).ok();
    }

    pub async fn open(self, cwd: &Path, name: &str) -> Result<u32> {
        let opened = spawn_pane(cwd, name, &self.command).await;
        if opened.is_err() {
            // The pane never started: nobody will read the file, and it holds the profile environment.
            self.discard();
        } else {
            tokio::spawn(async move {
                tokio::time::sleep(LAUNCHER_GRACE).await;
                // The pane normally deleted the file already; only the case where it never ran is left.
                tokio::fs::remove_file(self.file).await.ok();
            });
        }
        opened
    }
}

pub async fn open_profile(cwd: &Path, name: &str, profile: &Profile) -> Result<u32> {
    let name = if name.trim().is_empty() {
        profile.id.as_str()
    } else {
        name
    };
    Launch::prepare(profile, profile.command())?
        .open(cwd, name)
        .await
}

// Replaces this process with tmux: the current terminal shows the same session as the app.
pub fn attach(name: Option<&str>) -> Result<()> {
    if std::env::var_os("TMUX").is_some() {
        bail!("Você já está dentro de um tmux");
    }
    let cwd = std::env::current_dir()?;
    let folder = cwd
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let name: String = name
        .map(str::to_owned)
        .or(folder)
        .unwrap_or_else(|| "sessao".to_owned())
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() || letter == '_' {
                letter
            } else {
                '-'
            }
        })
        .collect();
    writeln!(
        std::io::stdout(),
        "ok: sessão {name} visível no app. Abra o Claude aqui dentro."
    )?;
    let error = std::process::Command::new("tmux")
        .args(["-L", socket(), "new-session", "-A", "-s", &name])
        .exec();
    Err(error).context("não consegui abrir o tmux")
}

pub async fn close(number: u32) -> Result<()> {
    run(&["kill-pane", "-t", &target(number)]).await?;
    Ok(())
}
