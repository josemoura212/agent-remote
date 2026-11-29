use std::io::{Read as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result};

use crate::config;

const DAEMON_PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const SYSTEMD_RUNTIME: &str = "/run/systemd/system";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Manager {
    Pacman,
    Apt,
    Dnf,
}

#[derive(Debug)]
pub(crate) struct Host {
    pub(crate) is_root: bool,
    pub(crate) has_sudo: bool,
    pub(crate) has_systemd: bool,
    pub(crate) manager: Option<Manager>,
    pub(crate) home: PathBuf,
}

impl Host {
    pub(crate) fn detect(home: PathBuf) -> Self {
        Self {
            is_root: is_root(),
            has_sudo: find_executable("sudo", &[]).is_some(),
            has_systemd: Path::new(SYSTEMD_RUNTIME).is_dir(),
            manager: manager(),
            home,
        }
    }

    pub(crate) fn local_bin(&self) -> PathBuf {
        self.home.join(".local/bin")
    }
}

fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "0")
}

fn manager() -> Option<Manager> {
    [
        ("pacman", Manager::Pacman),
        ("apt-get", Manager::Apt),
        ("dnf", Manager::Dnf),
    ]
    .into_iter()
    .find(|(binary, _)| find_executable(binary, &[]).is_some())
    .map(|(_, kind)| kind)
}

fn is_executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

// A relative or empty PATH entry means the current directory: never run a binary planted there.
pub(crate) fn find_executable(name: &str, extra: &[PathBuf]) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(extra.iter().cloned())
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| is_executable(candidate))
}

pub(crate) fn quote(argument: &str) -> String {
    let is_plain = !argument.is_empty()
        && argument
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "/._-=:+@,%".contains(letter));
    if is_plain {
        argument.to_owned()
    } else {
        format!("'{}'", argument.replace('\'', r"'\''"))
    }
}

// What the person will see is exactly what runs: `shown` is built from the same words as `program` and `args`.
#[derive(Debug)]
pub(crate) struct Step {
    shown: String,
    program: String,
    args: Vec<String>,
    is_runnable: bool,
}

impl Step {
    pub(crate) fn new(program: &str, args: &[&str]) -> Self {
        let shown = std::iter::once(program)
            .chain(args.iter().copied())
            .map(quote)
            .collect::<Vec<_>>()
            .join(" ");
        Self {
            shown,
            program: program.to_owned(),
            args: args.iter().map(|argument| (*argument).to_owned()).collect(),
            is_runnable: true,
        }
    }

    pub(crate) fn script(script: &str) -> Self {
        Self {
            shown: script.to_owned(),
            program: "sh".to_owned(),
            args: vec!["-c".to_owned(), script.to_owned()],
            is_runnable: true,
        }
    }

    // As root the command runs as is; otherwise through sudo, and without sudo it is only shown.
    pub(crate) fn elevated(host: &Host, program: &str, args: &[&str]) -> Self {
        if host.is_root {
            return Self::new(program, args);
        }
        if host.has_sudo {
            let mut words = vec![program];
            words.extend_from_slice(args);
            return Self::new("sudo", &words);
        }
        let mut step = Self::new(program, args);
        step.shown = format!("(as root) {}", step.shown);
        step.is_runnable = false;
        step
    }

    pub(crate) const fn shown(&self) -> &str {
        self.shown.as_str()
    }

    pub(crate) const fn is_runnable(&self) -> bool {
        self.is_runnable
    }

    pub(crate) fn run(&self) -> Result<bool> {
        let status = Command::new(&self.program)
            .args(&self.args)
            .status()
            .with_context(|| format!("could not run {}", self.program))?;
        Ok(status.success())
    }
}

// Sends `help`, which changes nothing: any answer means a daemon owns the local socket.
pub(crate) fn daemon_running() -> bool {
    let Ok(path) = config::admin_socket() else {
        return false;
    };
    let Ok(mut stream) = UnixStream::connect(path) else {
        return false;
    };
    let mut answer = String::new();
    stream.set_read_timeout(Some(DAEMON_PROBE_TIMEOUT)).is_ok()
        && writeln!(stream, "help").is_ok()
        && stream.read_to_string(&mut answer).is_ok()
        && !answer.is_empty()
}

pub(crate) fn systemd_user_works() -> bool {
    Command::new("systemctl")
        .args(["--user", "show-environment"])
        .output()
        .is_ok_and(|output| output.status.success())
}
