use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::broadcast;

use crate::clock::now_ms;

const PAIRING_TTL: Duration = Duration::from_mins(5);
const MAX_DEVICE_NAME: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    token_hash: String,
    pub created_at: u64,
}

#[derive(Debug, Default)]
struct State {
    devices: Vec<Device>,
    codes: HashMap<String, Instant>,
}

#[derive(Debug)]
pub struct Auth {
    file: PathBuf,
    state: Mutex<State>,
    revoked: broadcast::Sender<()>,
}

pub fn random_token() -> Result<String> {
    let mut bytes = [0_u8; 24];
    getrandom::fill(&mut bytes).context("could not generate a random number")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

// The name is printed raw by "agent-remote devices": ESC, CR or bidi would erase or forge lines.
pub(crate) fn is_terminal_control(letter: char) -> bool {
    letter.is_control()
        || matches!(
            letter,
            '\u{061c}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
        )
}

fn hash(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

impl Auth {
    pub fn load(dir: &Path) -> Result<Self> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let file = dir.join("devices.json");
        let devices = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).context("devices.json is corrupted")?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        let state = State {
            devices,
            codes: HashMap::new(),
        };
        Ok(Self {
            file,
            state: Mutex::new(state),
            revoked: broadcast::Sender::new(16),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn new_pairing_code(&self) -> Result<String> {
        let code = random_token()?;
        let mut state = self.lock();
        state
            .codes
            .retain(|_, issued| issued.elapsed() < PAIRING_TTL);
        state.codes.insert(hash(&code), Instant::now());
        drop(state);
        Ok(code)
    }

    pub fn pair(&self, code: &str, name: &str) -> Result<Option<String>> {
        let mut state = self.lock();
        let Some(issued) = state.codes.remove(&hash(code)) else {
            return Ok(None);
        };
        if issued.elapsed() >= PAIRING_TTL {
            return Ok(None);
        }
        let token = random_token()?;
        let mut id = random_token()?;
        id.truncate(8);
        state.devices.push(Device {
            id,
            name: name
                .chars()
                .filter(|&letter| !is_terminal_control(letter))
                .take(MAX_DEVICE_NAME)
                .collect(),
            token_hash: hash(&token),
            created_at: now_ms(),
        });
        self.save(&state.devices)?;
        drop(state);
        Ok(Some(token))
    }

    pub fn device_for(&self, token: &str) -> Option<Device> {
        let token_hash = hash(token);
        self.lock()
            .devices
            .iter()
            .find(|device| device.token_hash == token_hash)
            .cloned()
    }

    pub fn is_paired(&self, id: &str) -> bool {
        self.lock().devices.iter().any(|device| device.id == id)
    }

    pub fn revocations(&self) -> broadcast::Receiver<()> {
        self.revoked.subscribe()
    }

    pub fn devices(&self) -> Vec<Device> {
        self.lock().devices.clone()
    }

    pub fn revoke(&self, id: &str) -> Result<bool> {
        let mut state = self.lock();
        let before = state.devices.len();
        state.devices.retain(|device| device.id != id);
        let removed = state.devices.len() != before;
        // Before saving: even if the disk fails, the device already left memory and its streams drop.
        if removed {
            // With no open stream there is nobody to tell.
            let _ = self.revoked.send(());
        }
        // Save even when nothing was removed: if the last save failed, repeating the command fixes it.
        self.save(&state.devices)?;
        drop(state);
        Ok(removed)
    }

    fn save(&self, devices: &[Device]) -> Result<()> {
        let temporary = self.file.with_extension("tmp");
        let mut handle = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)?;
        handle.write_all(&serde_json::to_vec_pretty(devices)?)?;
        // Without it a crash right after the rename can leave an empty devices file and a daemon that will not start.
        handle.sync_all()?;
        fs::rename(&temporary, &self.file)?;
        Ok(())
    }
}
