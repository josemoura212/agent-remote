use std::fs;
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use anyhow::{Context, Result};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::ecdsa::signature::Signer as _;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::json;

use crate::clock::now_ms;

use super::ece::fresh;

const KEY_FILE: &str = "vapid.key";
const SUBJECT: &str = env!("CARGO_PKG_REPOSITORY");
const LIFETIME_SECONDS: u64 = 12 * 60 * 60;

pub(super) struct Vapid {
    key: SigningKey,
    public: String,
}

impl std::fmt::Debug for Vapid {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Vapid").finish_non_exhaustive()
    }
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
    let key = fresh(|bytes| SigningKey::from_slice(bytes).ok())?;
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
        Ok(Self::from_key(key))
    }

    fn from_key(key: SigningKey) -> Self {
        let public = URL_SAFE_NO_PAD.encode(key.verifying_key().to_sec1_point(false).as_bytes());
        Self { key, public }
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

#[cfg(test)]
mod tests {
    use p256::ecdsa::VerifyingKey;
    use p256::ecdsa::signature::Verifier as _;

    use super::*;

    #[test]
    fn signature_verifies_with_the_published_key() {
        let vapid = Vapid::from_key(SigningKey::from_slice(&[9_u8; 32]).unwrap());
        let header = vapid.authorization("https://push.example");
        let (token, key) = header
            .strip_prefix("vapid t=")
            .unwrap()
            .split_once(", k=")
            .unwrap();
        assert_eq!(key, vapid.public_key());
        let (signing_input, signature) = token.rsplit_once('.').unwrap();
        let verifying =
            VerifyingKey::from_sec1_bytes(&URL_SAFE_NO_PAD.decode(key).unwrap()).unwrap();
        let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature).unwrap()).unwrap();
        verifying
            .verify(signing_input.as_bytes(), &signature)
            .unwrap();
        let (header_part, claims_part) = signing_input.split_once('.').unwrap();
        let header: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header_part).unwrap()).unwrap();
        let claims: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims_part).unwrap()).unwrap();
        assert_eq!(header["alg"], "ES256");
        assert_eq!(claims["aud"], "https://push.example");
        assert_eq!(claims["sub"], SUBJECT);
        assert!(claims["exp"].as_u64().unwrap() > now_ms() / 1000);
    }

    #[test]
    fn key_file_format_is_unchanged() {
        let secret = [9_u8; 32];
        let text = URL_SAFE_NO_PAD.encode(secret);
        let key = SigningKey::from_slice(&URL_SAFE_NO_PAD.decode(text).unwrap()).unwrap();
        assert_eq!(key.to_bytes().as_slice(), secret.as_slice());
    }
}
