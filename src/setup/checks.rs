use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::probe::{Host, Manager, Step, daemon_running, find_executable};
use super::{Checked, Problem};
use crate::config::PublicOrigin;

const DEFAULT_PORT: u16 = 3790;
const TAILSCALE_INSTALL_GUIDE: &str = "https://tailscale.com/kb/1031/install-linux";
const TAILSCALE_SCRIPT: &str = "curl -fsSL https://tailscale.com/install.sh | sh";
const CLAUDE_INSTALL_GUIDE: &str = "https://code.claude.com/docs/en/setup";
const CLAUDE_SCRIPT: &str = "curl -fsSL https://claude.ai/install.sh | bash";

pub(crate) fn port() -> u16 {
    std::env::var("RC_PORT")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

fn is_tailscale_ip(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    first == 100 && (64..128).contains(&second)
}

fn claude_path(host: &Host) -> Option<PathBuf> {
    find_executable("claude", &[host.local_bin()])
}

pub(crate) fn tmux(host: &Host) -> Checked {
    if let Some(path) = find_executable("tmux", &[]) {
        return Checked::Ready(path.display().to_string());
    }
    let steps = match host.manager {
        Some(Manager::Pacman) => vec![Step::elevated(host, "pacman", &["-S", "--needed", "tmux"])],
        Some(Manager::Apt) => vec![
            Step::elevated(host, "apt-get", &["update"]),
            Step::elevated(host, "apt-get", &["install", "tmux"]),
        ],
        Some(Manager::Dnf) => vec![Step::elevated(host, "dnf", &["install", "tmux"])],
        None => Vec::new(),
    };
    Checked::missing(
        "tmux is not installed",
        "AgentRemote runs the terminals it shows inside tmux.\nInstall it with your distribution's package manager.",
        steps,
    )
}

pub(crate) fn tailscale_installed(host: &Host) -> Checked {
    if let Some(path) = find_executable("tailscale", &[]) {
        return Checked::Ready(path.display().to_string());
    }
    let why = format!(
        "AgentRemote reaches your phone through Tailscale.\nOfficial guide: {TAILSCALE_INSTALL_GUIDE}"
    );
    if host.manager == Some(Manager::Pacman) {
        let step = Step::elevated(host, "pacman", &["-S", "--needed", "tailscale"]);
        return Checked::missing("Tailscale is not installed", &why, vec![step]);
    }
    if find_executable("curl", &[]).is_none() {
        return Checked::missing(
            "Tailscale is not installed",
            &format!("{why}\ncurl is missing too, so I cannot offer the official script."),
            Vec::new(),
        );
    }
    let why = format!(
        "{why}\nThe command is the official install script from that guide. It runs your package manager\nwith sudo, so it may ask for your password."
    );
    Checked::missing(
        "Tailscale is not installed",
        &why,
        vec![Step::script(TAILSCALE_SCRIPT)],
    )
}

fn backend_state(binary: &Path) -> Option<String> {
    let output = Command::new(binary)
        .args(["status", "--json"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let status: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    status.get("BackendState")?.as_str().map(str::to_owned)
}

pub(crate) fn tailscale_ip() -> Option<Ipv4Addr> {
    let binary = find_executable("tailscale", &[])?;
    let output = Command::new(binary)
        .args(["ip", "-4"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()?
        .trim()
        .parse::<Ipv4Addr>()
        .ok()
        .filter(|ip| is_tailscale_ip(*ip))
}

// `CertDomains` is empty until HTTPS certificates are enabled for the tailnet.
fn https_origin_in(status: &serde_json::Value) -> Option<String> {
    let domain = status.get("CertDomains")?.as_array()?.first()?.as_str()?;
    PublicOrigin::parse(&format!("https://{domain}"))
        .ok()
        .map(|public| public.origin)
}

pub(crate) fn https_origin() -> Option<String> {
    let binary = find_executable("tailscale", &[])?;
    let output = Command::new(binary)
        .args(["status", "--json"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    https_origin_in(&serde_json::from_slice(&output.stdout).ok()?)
}

fn running() -> Checked {
    let Some(ip) = tailscale_ip() else {
        return Checked::missing(
            "Tailscale is running but has no IPv4 address",
            "Check `tailscale status` and your tailnet settings.",
            Vec::new(),
        );
    };
    Checked::Ready(format!("connected, address {ip}"))
}

pub(crate) fn tailscale_connected(host: &Host) -> Checked {
    let Some(binary) = find_executable("tailscale", &[]) else {
        return Checked::missing(
            "Tailscale is not installed yet",
            "Install it first.",
            Vec::new(),
        );
    };
    match backend_state(&binary).as_deref() {
        None => {
            let steps = if host.has_systemd {
                vec![Step::elevated(
                    host,
                    "systemctl",
                    &["enable", "--now", "tailscaled"],
                )]
            } else {
                Vec::new()
            };
            Checked::missing(
                "The Tailscale service (tailscaled) is not answering",
                &format!("Start it, then sign in.\nOfficial guide: {TAILSCALE_INSTALL_GUIDE}"),
                steps,
            )
        }
        Some("Running") => running(),
        Some("NeedsLogin" | "Stopped" | "NoState") => Checked::missing(
            "Tailscale is installed but not signed in",
            "`tailscale up` prints a login link: open it in a browser and sign in.\nIt joins this computer to your tailnet.",
            vec![Step::elevated(host, "tailscale", &["up"])],
        ),
        Some("NeedsMachineAuth") => Checked::missing(
            "This computer waits for approval in your tailnet",
            "Approve it in the Tailscale admin console (Machines), then run setup again.",
            Vec::new(),
        ),
        Some(other) => Checked::missing(
            &format!("Tailscale is in the state \"{other}\""),
            "Wait a few seconds and run setup again, or check `tailscale status`.",
            Vec::new(),
        ),
    }
}

pub(crate) fn runtime_dir() -> Checked {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) if Path::new(&dir).is_dir() => {
            Checked::Ready(Path::new(&dir).display().to_string())
        }
        _ => Checked::missing(
            "XDG_RUNTIME_DIR is not set",
            "The daemon keeps its local socket there. Log in through a regular session (a desktop login,\nor ssh with systemd-logind) so it is set, or export it in this shell:\n  export XDG_RUNTIME_DIR=/run/user/$(id -u)",
            Vec::new(),
        ),
    }
}

pub(crate) fn claude_installed(host: &Host) -> Checked {
    if let Some(path) = claude_path(host) {
        let outside = find_executable("claude", &[]).is_none();
        let note = if outside {
            " (not on your PATH: add ~/.local/bin to it)"
        } else {
            ""
        };
        return Checked::Ready(format!("{}{note}", path.display()));
    }
    let why = format!("Official guide: {CLAUDE_INSTALL_GUIDE}");
    let has_tools =
        find_executable("curl", &[]).is_some() && find_executable("bash", &[]).is_some();
    if !has_tools {
        return Checked::missing(
            "Claude Code is not installed",
            &format!(
                "{why}\ncurl and bash are needed for the official installer, and one is missing."
            ),
            Vec::new(),
        );
    }
    let why = format!(
        "{why}\nThe command is the native installer from that guide. It installs into ~/.local/bin and needs no root."
    );
    Checked::missing(
        "Claude Code is not installed",
        &why,
        vec![Step::script(CLAUDE_SCRIPT)],
    )
}

// Only the exit code is used: `claude auth status` exits 0 when signed in and 1 when not,
// and its output (which names the account) is discarded.
pub(crate) fn claude_signed_in(host: &Host) -> Checked {
    let Some(binary) = claude_path(host) else {
        return Checked::missing(
            "Claude Code is not installed yet",
            "Install it first.",
            Vec::new(),
        );
    };
    let signed_in = Command::new(&binary)
        .args(["auth", "status"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if signed_in {
        return Checked::Ready("signed in".to_owned());
    }
    let program = binary.display().to_string();
    Checked::missing(
        "Claude Code is not signed in",
        "`claude auth login` opens or prints a login link. Nothing is read from your credentials.\nIf you are sure you are signed in, your Claude Code may be too old for this check: run `claude update`.",
        vec![Step::new(&program, &["auth", "login"])],
    )
}

pub(crate) fn port_free(ip: Ipv4Addr) -> Checked {
    let port = port();
    match TcpListener::bind((ip, port)) {
        Ok(listener) => {
            drop(listener);
            Checked::Ready(format!("{ip}:{port} is free"))
        }
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse && daemon_running() => {
            Checked::Ready(format!(
                "{ip}:{port} is used by the agent-remote daemon already running"
            ))
        }
        Err(error) => Checked::missing(
            &format!("Cannot listen on {ip}:{port} ({error})"),
            "Another program may own the port. Pick another one and run setup again:\n  RC_PORT=3791 agent-remote setup",
            Vec::new(),
        ),
    }
}

impl Checked {
    fn missing(what: &str, why: &str, steps: Vec<Step>) -> Self {
        Self::Missing(Problem {
            what: what.to_owned(),
            why: why.to_owned(),
            steps,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use serde_json::json;

    use super::{https_origin_in, is_tailscale_ip};

    #[test]
    fn takes_the_first_cert_domain_as_an_origin() {
        let status = json!({ "CertDomains": ["Box.Tail1234.ts.net", "other.ts.net"] });
        assert_eq!(
            https_origin_in(&status).as_deref(),
            Some("https://box.tail1234.ts.net")
        );
    }

    #[test]
    fn no_origin_when_https_is_not_enabled() {
        assert_eq!(https_origin_in(&json!({ "CertDomains": [] })), None);
        assert_eq!(https_origin_in(&json!({ "CertDomains": null })), None);
        assert_eq!(https_origin_in(&json!({})), None);
    }

    #[test]
    fn no_origin_for_a_domain_the_daemon_would_refuse() {
        assert_eq!(
            https_origin_in(&json!({ "CertDomains": ["localhost"] })),
            None
        );
        assert_eq!(
            https_origin_in(&json!({ "CertDomains": ["a b.ts.net"] })),
            None
        );
    }

    #[test]
    fn tailscale_range_is_cgnat_100_64_to_100_127() {
        assert!(is_tailscale_ip(Ipv4Addr::new(100, 64, 0, 1)));
        assert!(is_tailscale_ip(Ipv4Addr::new(100, 127, 255, 254)));
        assert!(!is_tailscale_ip(Ipv4Addr::new(100, 63, 255, 255)));
        assert!(!is_tailscale_ip(Ipv4Addr::new(100, 128, 0, 1)));
        assert!(!is_tailscale_ip(Ipv4Addr::new(192, 168, 1, 10)));
    }
}
