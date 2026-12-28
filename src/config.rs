use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::profile::{self, Profile};

const DEFAULT_PORT: u16 = 3790;

#[derive(Debug, Clone)]
pub struct PublicOrigin {
    pub origin: String,
    pub host: String,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub home: PathBuf,
    pub address: SocketAddr,
    pub public: Option<PublicOrigin>,
    pub machine: String,
    pub profiles: Vec<Profile>,
    pub transcribe: Option<PathBuf>,
}

impl PublicOrigin {
    pub fn parse(text: &str) -> Result<Self> {
        let host = text
            .strip_prefix("https://")
            .context("RC_PUBLIC_ORIGIN must start with https://")?
            .to_ascii_lowercase();
        let (name, port) = match host.split_once(':') {
            Some((name, port)) => (name, Some(port)),
            None => (host.as_str(), None),
        };
        if let Some(port) = port {
            let number: u16 = port
                .parse()
                .context("RC_PUBLIC_ORIGIN has an invalid port")?;
            if number == 0 || number == 443 {
                bail!("RC_PUBLIC_ORIGIN must omit the port when it is 443, and cannot use 0");
            }
        }
        let is_name = name.contains('.')
            && name.parse::<IpAddr>().is_err()
            && name.split('.').all(|label| {
                !label.is_empty()
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label.chars().all(|letter| {
                        letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-'
                    })
            });
        if !is_name {
            bail!(
                "RC_PUBLIC_ORIGIN must be https://<machine>.<tailnet>.ts.net: a host name only, no path, wildcard or IP"
            );
        }
        Ok(Self {
            origin: format!("https://{host}"),
            host,
        })
    }
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let host = std::env::var("RC_HOST")
            .context("RC_HOST is required: your Tailscale IP (tailscale ip -4)")?;
        let ip: IpAddr = host.parse().context("RC_HOST must be an IP address")?;
        if !is_allowed_bind(ip) {
            bail!("RC_HOST must be a Tailscale IP (100.64.0.0/10) or loopback");
        }
        let public = std::env::var("RC_PUBLIC_ORIGIN")
            .ok()
            .filter(|text| !text.is_empty())
            .map(|text| PublicOrigin::parse(&text))
            .transpose()?;
        // Only local processes may reach the daemon behind the proxy; on the Tailscale IP anyone in the tailnet would bypass it.
        if public.is_some() && !ip.is_loopback() {
            bail!("RC_PUBLIC_ORIGIN requires RC_HOST to be loopback (127.0.0.1)");
        }
        let port = match std::env::var("RC_PORT") {
            Ok(text) => text.parse().context("Invalid RC_PORT")?,
            Err(_) => DEFAULT_PORT,
        };
        let machine = std::env::var("RC_NAME")
            .or_else(|_| std::fs::read_to_string("/etc/hostname"))
            .map_or_else(|_| "pc".to_owned(), |name| name.trim().to_owned());
        let transcribe = std::env::var_os("RC_TRANSCRIBE")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from);
        if transcribe.as_ref().is_some_and(|path| !path.is_absolute()) {
            bail!("RC_TRANSCRIBE must be an absolute path");
        }
        let home = home_dir()?;
        create_config_dir(&home)?;
        let profiles = profile::load(&config_dir(&home), &home)?;
        Ok(Self {
            home,
            address: SocketAddr::new(ip, port),
            public,
            machine,
            profiles,
            transcribe,
        })
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }
}

fn is_allowed_bind(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [first, second, ..] = v4.octets();
            v4 == Ipv4Addr::LOCALHOST || (first == 100 && (64..128).contains(&second))
        }
        IpAddr::V6(v6) => v6.is_loopback(),
    }
}

pub fn home_dir() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME is not set")?;
    Ok(PathBuf::from(home))
}

pub fn config_dir(home: &Path) -> PathBuf {
    home.join(".config/agent-remote")
}

// Created private from the start: devices, profiles and images live here.
fn create_config_dir(home: &Path) -> Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(config_dir(home))?;
    // The folder may already exist, created by the mod with the default umask.
    std::fs::set_permissions(config_dir(home), std::fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn runtime_dir() -> Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    Ok(PathBuf::from(runtime))
}

// macOS has no per-user runtime dir, and $TMPDIR differs between ssh, tmux and launchd: the daemon and
// the CLI would look for the socket in different places.
#[cfg(not(target_os = "linux"))]
pub fn runtime_dir() -> Result<PathBuf> {
    let home = home_dir()?;
    create_config_dir(&home)?;
    Ok(config_dir(&home))
}

pub fn admin_socket() -> Result<PathBuf> {
    Ok(runtime_dir()?.join("agent-remote.sock"))
}
