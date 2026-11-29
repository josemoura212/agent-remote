use std::fmt::Write as _;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow};

use super::probe::{Host, Step, daemon_running, find_executable, quote, systemd_user_works};
use super::{Checked, Ui, checks, say};
use crate::{admin, config};

const UNIT_NAME: &str = "agent-remote.service";
const TMUX_SESSION: &str = "agent-remote-daemon";
const WAIT_TRIES: u32 = 20;
const WAIT_STEP: Duration = Duration::from_millis(500);
const FIXED_PATH: [&str; 4] = ["%h/.local/bin", "/usr/local/bin", "/usr/bin", "/bin"];

#[derive(Debug, Clone)]
pub(crate) struct Launch {
    pub(crate) exe: PathBuf,
    pub(crate) ip: Ipv4Addr,
    pub(crate) port: Option<u16>,
    pub(crate) https: Option<String>,
}

// Behind `tailscale serve` the daemon must listen on loopback only: the daemon refuses RC_PUBLIC_ORIGIN
// with any other RC_HOST, and a Tailscale-address listener would keep a plain HTTP door open.
fn environment(launch: &Launch) -> Vec<String> {
    let host = if launch.https.is_some() {
        Ipv4Addr::LOCALHOST
    } else {
        launch.ip
    };
    let mut pairs = vec![format!("RC_HOST={host}")];
    if let Some(port) = launch.port {
        pairs.push(format!("RC_PORT={port}"));
    }
    if let Some(origin) = &launch.https {
        pairs.push(format!("RC_PUBLIC_ORIGIN={origin}"));
    }
    pairs
}

// A unit file has its own quoting and `%` specifiers: only paths made of plain characters go in.
fn is_plain_path(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "/._+@-".contains(letter))
}

fn unit_path(host: &Host) -> PathBuf {
    host.home.join(".config/systemd/user").join(UNIT_NAME)
}

// The user manager starts services with a minimal PATH, and the native installer puts `claude` in ~/.local/bin.
fn path_value(host: &Host) -> String {
    let mut dirs: Vec<String> = Vec::new();
    for name in ["claude", "tmux"] {
        let found = find_executable(name, &[host.local_bin()]);
        if let Some(dir) = found
            .as_deref()
            .and_then(Path::parent)
            .and_then(Path::to_str)
            && is_plain_path(dir)
            && !dirs.iter().any(|known| known == dir)
        {
            dirs.push(dir.to_owned());
        }
    }
    for fixed in FIXED_PATH {
        if !dirs.iter().any(|known| known == fixed) {
            dirs.push(fixed.to_owned());
        }
    }
    dirs.join(":")
}

fn unit_text(host: &Host, launch: &Launch, exe: &str) -> Result<String> {
    let mut text = String::from("[Unit]\nDescription=AgentRemote daemon\n\n[Service]\n");
    writeln!(text, "ExecStart={exe}")?;
    for pair in environment(launch) {
        writeln!(text, "Environment={pair}")?;
    }
    writeln!(text, "Environment=\"PATH={}\"", path_value(host))?;
    // The daemon may be the one that starts the tmux server; the default control-group kill would take
    // every agent session down with a service restart.
    text.push_str(
        "KillMode=process\nRestart=on-failure\nRestartSec=5\n\n[Install]\nWantedBy=default.target\n",
    );
    Ok(text)
}

fn indented(text: &str) -> String {
    text.lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn write_unit(ui: &Ui, path: &Path, text: &str) -> Result<bool> {
    if let Ok(existing) = std::fs::read_to_string(path)
        && existing != text
    {
        say(&format!(
            "  {} already exists with other content.",
            path.display()
        ))?;
        if !ui.confirm("  Replace it?")? {
            return Ok(false);
        }
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("could not create {}", dir.display()))?;
    }
    std::fs::write(path, text).with_context(|| format!("could not write {}", path.display()))?;
    Ok(true)
}

fn run_all(steps: &[Step]) -> Result<bool> {
    for step in steps {
        if !step.run()? {
            say(&format!("  That command failed: {}", step.shown()))?;
            return Ok(false);
        }
    }
    Ok(true)
}

fn offer_service(ui: &Ui, host: &Host, launch: &Launch) -> Result<bool> {
    let exe = launch.exe.display().to_string();
    if !host.has_systemd || !is_plain_path(&exe) || !systemd_user_works() {
        return Ok(false);
    }
    let path = unit_path(host);
    let text = unit_text(host, launch, &exe)?;
    let steps = [
        Step::new("systemctl", &["--user", "daemon-reload"]),
        Step::new("systemctl", &["--user", "enable", "--now", UNIT_NAME]),
    ];
    say("")?;
    say("The daemon can come back by itself after a reboot, as a systemd user service.")?;
    say(&format!("  It writes {}:", path.display()))?;
    say(&indented(&text))?;
    say("  and then runs:")?;
    for step in &steps {
        say(&format!("    {}", step.shown()))?;
    }
    if !ui.confirm("  Create and start the service?")? {
        return Ok(false);
    }
    if !write_unit(ui, &path, &text)? || !run_all(&steps)? {
        return Ok(false);
    }
    offer_linger(ui)?;
    Ok(true)
}

fn offer_linger(ui: &Ui) -> Result<()> {
    let step = Step::new("loginctl", &["enable-linger"]);
    say("")?;
    say("By default a user service starts when you log in. To start it at boot instead, run:")?;
    say(&format!("    {}", step.shown()))?;
    if ui.confirm("  Run it now?")? && !step.run()? {
        say("  That command failed; the service still starts at your next login.")?;
    }
    Ok(())
}

fn offer_tmux(ui: &Ui, launch: &Launch) -> Result<bool> {
    let mut inner = String::from("env");
    for pair in environment(launch) {
        write!(inner, " {pair}")?;
    }
    write!(inner, " {}", quote(&launch.exe.display().to_string()))?;
    let step = Step::new(
        "tmux",
        &["-L", "rc", "new-session", "-d", "-s", TMUX_SESSION, &inner],
    );
    say("")?;
    say("Start the daemon now inside a tmux session (it will not survive a reboot):")?;
    say(&format!("    {}", step.shown()))?;
    if !ui.confirm("  Run it now?")? {
        return Ok(false);
    }
    if !step.run()? {
        say("  tmux could not start the daemon.")?;
        return Ok(false);
    }
    Ok(true)
}

fn show_pairing() -> Result<()> {
    let socket = config::admin_socket()?;
    let mut last = None;
    for _ in 0..WAIT_TRIES {
        match admin::call(&socket, "pair") {
            Ok(()) => return Ok(()),
            Err(error) => {
                last = Some(error);
                std::thread::sleep(WAIT_STEP);
            }
        }
    }
    Err(last.unwrap_or_else(|| anyhow!("the daemon did not start"))).context(
        "the daemon did not answer: check `journalctl --user -u agent-remote` or `tmux -L rc attach`",
    )
}

fn offer_https(ui: &Ui, host: &Host, launch: &Launch) -> Result<Launch> {
    let Some(origin) = checks::https_origin() else {
        say("")?;
        say(
            "HTTPS is optional and is not enabled on your tailnet (Tailscale admin console, DNS).",
        )?;
        return Ok(launch.clone());
    };
    let port = checks::port().to_string();
    let step = Step::elevated(host, "tailscale", &["serve", "--bg", &port]);
    say("")?;
    say(&format!(
        "Optional: serve AgentRemote over HTTPS at {origin}"
    ))?;
    say(
        "  The machine name goes into the public Certificate Transparency log: anyone can see it exists.",
    )?;
    say("  Only your tailnet can reach it. Funnel (open to the internet) is never used.")?;
    say(
        "  The daemon then listens on 127.0.0.1 only, and Tailscale proxies HTTPS to it. Exact command:",
    )?;
    say(&format!("    {}", step.shown()))?;
    if !step.is_runnable() {
        say(
            "  sudo is not installed: run it as root yourself, then run setup again. Using plain HTTP for now.",
        )?;
        return Ok(launch.clone());
    }
    if !ui.confirm("  Use HTTPS?")? {
        say("  Keeping plain HTTP.")?;
        return Ok(launch.clone());
    }
    if let Checked::Missing(problem) = checks::port_free(Ipv4Addr::LOCALHOST) {
        say(&format!("  {}. Using plain HTTP.", problem.what))?;
        return Ok(launch.clone());
    }
    if !step.run()? {
        say(&format!(
            "  That command failed: {}. Using plain HTTP.",
            step.shown()
        ))?;
        return Ok(launch.clone());
    }
    Ok(Launch {
        https: Some(origin),
        ..launch.clone()
    })
}

pub(crate) fn finish(ui: &Ui, host: &Host, launch: &Launch) -> Result<()> {
    if daemon_running() {
        say("The daemon is already running.")?;
    } else {
        let launch = offer_https(ui, host, launch)?;
        let started = offer_service(ui, host, &launch)? || offer_tmux(ui, &launch)?;
        if !started {
            say("")?;
            say("Not started. Start it yourself when you want:")?;
            say(&format!(
                "    {} agent-remote",
                environment(&launch).join(" ")
            ))?;
            say("then run `agent-remote pair` for the pairing link.")?;
            return Ok(());
        }
    }
    say("")?;
    say("Open this link on your phone (it must be on the same Tailscale network):")?;
    show_pairing()
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;
    use std::path::PathBuf;

    use super::{Launch, environment};

    fn launch(port: Option<u16>, https: Option<&str>) -> Launch {
        Launch {
            exe: PathBuf::from("/home/me/.local/bin/agent-remote"),
            ip: Ipv4Addr::new(100, 64, 0, 7),
            port,
            https: https.map(str::to_owned),
        }
    }

    #[test]
    fn http_binds_the_tailscale_address() {
        assert_eq!(environment(&launch(None, None)), ["RC_HOST=100.64.0.7"]);
    }

    #[test]
    fn https_binds_loopback_and_sets_the_public_origin() {
        let pairs = environment(&launch(Some(3791), Some("https://box.tail1234.ts.net")));
        assert_eq!(
            pairs,
            [
                "RC_HOST=127.0.0.1",
                "RC_PORT=3791",
                "RC_PUBLIC_ORIGIN=https://box.tail1234.ts.net"
            ]
        );
    }

    #[test]
    fn https_never_leaves_the_tailscale_address_in_the_environment() {
        let pairs = environment(&launch(None, Some("https://box.tail1234.ts.net")));
        assert!(pairs.iter().all(|pair| !pair.contains("100.64.0.7")));
    }
}
