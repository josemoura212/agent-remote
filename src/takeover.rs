use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::process::Command;
use tokio::time::{Instant, sleep};

use crate::config::Config;
use crate::profile::{DEFAULT_ID, Kind, Profile};
use crate::terminal::{self, Registry};
use crate::tmux::Launch;

const EXIT_TIMEOUT: Duration = Duration::from_secs(15);
const EXIT_POLL: Duration = Duration::from_millis(200);

const PROVIDER_VARS: [&str; 6] = [
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
];

// Options carried over on resume, grouped by how many values they take.
const SWITCHES: [&str; 8] = [
    "--allow-dangerously-skip-permissions",
    "--chrome",
    "--dangerously-skip-permissions",
    "--ide",
    "--no-chrome",
    "--strict-mcp-config",
    "--verbose",
    "--brief",
];
const SINGLE: [&str; 12] = [
    "--agent",
    "--agents",
    "--append-system-prompt",
    "--effort",
    "--fallback-model",
    "--model",
    "--name",
    "--permission-mode",
    "--setting-sources",
    "--settings",
    "--system-prompt",
    "-n",
];
const VARIADIC: [&str; 9] = [
    "--add-dir",
    "--allowed-tools",
    "--allowedTools",
    "--disallowed-tools",
    "--disallowedTools",
    "--mcp-config",
    "--plugin-dir",
    "--tools",
    "--betas",
];
// They pick which conversation to open: dropped, since the new --resume decides.
const DROPPED: [&str; 3] = ["--continue", "--fork-session", "-c"];
const DROPPED_WITH_VALUE: [&str; 3] = ["--resume", "--session-id", "-r"];

// Loose text is the original first prompt: carrying it over would send the request again.
fn kept_arguments(arguments: &[String]) -> Result<Vec<String>> {
    let mut kept = Vec::new();
    let mut rest = arguments.iter().peekable();
    while let Some(argument) = rest.next() {
        let (flag, inline) = argument
            .split_once('=')
            .map_or((argument.as_str(), false), |(flag, _)| (flag, true));
        if !flag.starts_with('-') || DROPPED.contains(&flag) {
            continue;
        }
        if DROPPED_WITH_VALUE.contains(&flag) {
            if !inline {
                rest.next_if(|next| !next.starts_with('-'));
            }
        } else if SWITCHES.contains(&flag) {
            kept.push(argument.clone());
        } else if SINGLE.contains(&flag) {
            kept.push(argument.clone());
            if !inline {
                kept.extend(rest.next().cloned());
            }
        } else if VARIADIC.contains(&flag) {
            kept.push(argument.clone());
            while let Some(value) = rest.next_if(|next| !inline && !next.starts_with('-')) {
                kept.push(value.clone());
            }
        } else {
            // An unknown option may be a restriction: resuming without it would allow more than the original.
            bail!("A sessão usa a opção {flag}, que o app não sabe repassar: retome pelo terminal");
        }
    }
    Ok(kept)
}

fn original_arguments(pid: u32) -> Result<Vec<String>> {
    let raw = std::fs::read(format!("/proc/{pid}/cmdline"))
        .context("não consegui ler os argumentos da sessão")?;
    let mut parts = raw
        .split(|byte| *byte == 0)
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect::<Vec<_>>();
    if parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    let mut parts = parts.into_iter();
    let program = parts.next().context("sessão sem linha de comando")?;
    // npm install: node's first argument is claude itself.
    if Path::new(&program)
        .file_name()
        .is_some_and(|name| name == "node")
    {
        parts.next();
    }
    Ok(parts.collect())
}

// Resuming on the wrong provider would send the conversation elsewhere: refuse without a matching profile.
fn profile_of(config: &Config, pid: u32) -> Result<&Profile> {
    let host = terminal::base_host_of(pid);
    let profile = host
        .as_deref()
        .map_or_else(
            || config.profile(DEFAULT_ID),
            |host| {
                config
                    .profiles
                    .iter()
                    .find(|profile| profile.kind == Kind::Claude && profile.matches_host(host))
            },
        )
        .context(
            "Nenhum perfil do tipo claude corresponde a esta sessão: configure o profiles.json",
        )?;
    if host.is_none() {
        // Without its own address the session falls to the default profile, which unsets these and switches accounts.
        let missing: Vec<&str> = PROVIDER_VARS
            .into_iter()
            .filter(|name| !profile.defines(name))
            .collect();
        if let Some(name) = terminal::first_set_of(pid, &missing)? {
            bail!("A sessão usa {name}, que o perfil não define: retome pelo terminal");
        }
    }
    Ok(profile)
}

async fn terminate(entry: &Registry) -> Result<()> {
    // Checked at the last moment: the pid may have been reused.
    if !entry.is_running() {
        return Ok(());
    }
    let status = Command::new("kill")
        .args(["-TERM", &entry.pid().to_string()])
        .status()
        .await
        .context("não consegui rodar o kill")?;
    if !status.success() && entry.is_running() {
        bail!("Não consegui encerrar a sessão original");
    }
    let started = Instant::now();
    while entry.is_running() {
        if started.elapsed() >= EXIT_TIMEOUT {
            bail!("A sessão original não saiu a tempo: nada foi aberto");
        }
        sleep(EXIT_POLL).await;
    }
    Ok(())
}

fn find(config: &Config, own_pids: &[u32], session_id: &str) -> Result<Registry> {
    let mut matches = terminal::list(&config.home, own_pids)
        .into_iter()
        .filter(|entry| entry.session_id() == session_id);
    let entry = matches
        .next()
        .context("Sessão do terminal não encontrada")?;
    if matches.next().is_some() {
        bail!("Esta conversa está aberta em mais de um processo: feche os extras antes");
    }
    Ok(entry)
}

fn ensure_movable(entry: &Registry) -> Result<()> {
    if entry.pane().is_some() {
        bail!("Esta sessão já está no tmux do app");
    }
    // "shell" means a background command: ending claude would kill it too.
    match entry.status() {
        "idle" => Ok(()),
        "waiting" => bail!("A sessão está esperando uma resposta no computador"),
        _ => bail!("A sessão está trabalhando: espere ela parar"),
    }
}

pub async fn run(
    config: &Config,
    own_pids: &[u32],
    session_id: &str,
    close_original: bool,
) -> Result<u32> {
    let entry = find(config, own_pids, session_id)?;
    ensure_movable(&entry)?;
    if !close_original {
        bail!("A sessão original está aberta: confirme o fechamento dela");
    }
    // With no saved message there is nothing to resume, and ending the original would lose the session.
    if !entry.transcript(&config.home).is_file() {
        bail!("Esta sessão ainda não tem conversa gravada");
    }
    let profile = profile_of(config, entry.pid())?;
    let cwd = Path::new(entry.cwd())
        .canonicalize()
        .context("A pasta da sessão não existe mais")?;
    if !profile.allows(&cwd) {
        bail!("Este perfil não abre sessão nessa pasta");
    }
    let mut command = profile.command().to_vec();
    command.extend(["--resume".to_owned(), session_id.to_owned()]);
    command.extend(kept_arguments(&original_arguments(entry.pid())?)?);
    let name = entry
        .name()
        .map(str::to_owned)
        .or_else(|| {
            cwd.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_default();
    let launch = Launch::prepare(profile, &command)?;
    // Status is read again here: a turn may have started while the profile was being prepared.
    let closed = match find(config, own_pids, session_id)
        .and_then(|current| ensure_movable(&current).map(|()| current))
    {
        Ok(current) => terminate(&current).await,
        Err(error) => Err(error),
    };
    if let Err(error) = closed {
        launch.discard();
        return Err(error);
    }
    launch.open(&cwd, &name).await.with_context(|| {
        format!("A original foi encerrada, mas o tmux falhou: retome com --resume {session_id}")
    })
}
