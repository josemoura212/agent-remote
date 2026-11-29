use std::fs;
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::ecdsa::signature::Signer as _;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::json;

use crate::clock::now_ms;

const KEY_FILE: &str = "vapid.key";
const SUBJECT: &str = env!("CARGO_PKG_REPOSITORY");
const LIFETIME_SECONDS: u64 = 12 * 60 * 60;
const KEY_ATTEMPTS: usize = 8;

pub(super) struct Vapid {
    key: SigningKey,
    public: String,
}

impl std::fmt::Debug for Vapid {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Vapid").finish_non_exhaustive()
    }
}

fn generate() -> Result<SigningKey> {
    for _ in 0..KEY_ATTEMPTS {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes).context("could not generate a random number")?;
        if let Ok(key) = SigningKey::from_slice(&bytes) {
            return Ok(key);
        }
    }
    bail!("could not generate a VAPID key")
}

fn read(path: &Path) -> Result<Option<SigningKey>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let bytes = URL_SAFE_NO_PAD
        .decode(text.trim())
        .context("vapid.key is corrupted")?;
    let key = SigningKey::from_slice(&bytes).context("vapid.key is corrupted")?;
    Ok(Some(key))
}

fn create(path: &Path) -> Result<SigningKey> {
    let key = generate()?;
    let mut handle = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    handle.write_all(URL_SAFE_NO_PAD.encode(key.to_bytes()).as_bytes())?;
    Ok(key)
}

impl Vapid {
    pub(super) fn load_or_create(dir: &Path) -> Result<Self> {
        let path = dir.join(KEY_FILE);
        let key = match read(&path)? {
            Some(key) => key,
            None => create(&path)?,
        };
        let public = URL_SAFE_NO_PAD.encode(key.verifying_key().to_encoded_point(false));
        Ok(Self { key, public })
    }

    pub(super) fn public_key(&self) -> &str {
        &self.public
    }

    pub(super) fn authorization(&self, audience: &str) -> String {
        let header = json!({ "typ": "JWT", "alg": "ES256" });
        let expires = (now_ms() / 1000).saturating_add(LIFETIME_SECONDS);
        let claims = json!({ "aud": audience, "exp": expires, "sub": SUBJECT });
        let signing_input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let signature: Signature = self.key.sign(signing_input.as_bytes());
        format!(
            "vapid t={signing_input}.{}, k={}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes()),
            self.public
        )
    }
}
