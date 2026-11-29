use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::profile::{self, Profile};

const DEFAULT_PORT: u16 = 3790;

#[derive(Debug, Clone)]
pub struct Config {
    pub home: PathBuf,
    pub address: SocketAddr,
    pub machine: String,
    pub profiles: Vec<Profile>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let host = std::env::var("RC_HOST")
            .context("RC_HOST obrigatório: o IP do Tailscale (tailscale ip -4)")?;
        let ip: IpAddr = host.parse().context("RC_HOST precisa ser um IP")?;
        if !is_allowed_bind(ip) {
            bail!("RC_HOST precisa ser um IP do Tailscale (100.64.0.0/10) ou loopback");
        }
        let port = match std::env::var("RC_PORT") {
            Ok(text) => text.parse().context("RC_PORT inválida")?,
            Err(_) => DEFAULT_PORT,
        };
        let machine = std::env::var("RC_NAME")
            .or_else(|_| std::fs::read_to_string("/etc/hostname"))
            .map_or_else(|_| "pc".to_owned(), |name| name.trim().to_owned());
        let home = home_dir()?;
        create_config_dir(&home)?;
        let profiles = profile::load(&config_dir(&home), &home)?;
        Ok(Self {
            home,
            address: SocketAddr::new(ip, port),
            machine,
            profiles,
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
    let home = std::env::var_os("HOME").context("HOME não definido")?;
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

pub fn admin_socket() -> Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR não definido")?;
    Ok(PathBuf::from(runtime).join("agent-remote.sock"))
}
