use aes_gcm::aead::Aead as _;
use aes_gcm::{Aes128Gcm, KeyInit as _, Nonce};
use anyhow::{Context, Result, anyhow};
use hkdf::Hkdf;
use p256::{PublicKey, SecretKey};
use sha2::Sha256;

pub(super) const AUTH_BYTES: usize = 16;
const SALT_BYTES: usize = 16;
const KEY_BYTES: usize = 16;
const NONCE_BYTES: usize = 12;
const RECORD_SIZE: u32 = 4096;
const LAST_RECORD: u8 = 0x02;
const KEY_INFO: &[u8] = b"WebPush: info\0";
const CEK_INFO: &[u8] = b"Content-Encoding: aes128gcm\0";
const NONCE_INFO: &[u8] = b"Content-Encoding: nonce\0";
const KEY_ATTEMPTS: usize = 8;

// Random bytes are a valid P-256 scalar with overwhelming probability; the retry covers the rest.
pub(super) fn fresh<T>(make: impl Fn(&[u8]) -> Option<T>) -> Result<T> {
    for _ in 0..KEY_ATTEMPTS {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes).context("could not generate a random number")?;
        if let Some(key) = make(&bytes) {
            return Ok(key);
        }
    }
    Err(anyhow!("could not generate a key"))
}

fn expand(hkdf: &Hkdf<Sha256>, info: &[u8], output: &mut [u8]) -> Result<()> {
    hkdf.expand(info, output)
        .map_err(|_| anyhow!("could not derive the notification key"))
}

// RFC 8291 with the aes128gcm content coding of RFC 8188, in a single last record.
fn seal(
    salt: &[u8; SALT_BYTES],
    as_secret: &SecretKey,
    plaintext: &[u8],
    ua_public: &PublicKey,
    auth: &[u8],
) -> Result<Vec<u8>> {
    let as_public = as_secret.public_key().to_sec1_bytes();
    let shared = as_secret.diffie_hellman(ua_public);
    let mut key_info = KEY_INFO.to_vec();
    key_info.extend_from_slice(&ua_public.to_sec1_bytes());
    key_info.extend_from_slice(&as_public);
    let mut ikm = [0_u8; 32];
    expand(
        &Hkdf::<Sha256>::new(Some(auth), shared.raw_secret_bytes().as_slice()),
        &key_info,
        &mut ikm,
    )?;
    let record_key = Hkdf::<Sha256>::new(Some(salt), &ikm);
    let mut key = [0_u8; KEY_BYTES];
    expand(&record_key, CEK_INFO, &mut key)?;
    let mut nonce = [0_u8; NONCE_BYTES];
    expand(&record_key, NONCE_INFO, &mut nonce)?;
    let mut record = plaintext.to_vec();
    record.push(LAST_RECORD);
    let cipher = Aes128Gcm::new_from_slice(&key).map_err(|_| anyhow!("invalid record key"))?;
    let nonce = Nonce::try_from(nonce.as_slice()).map_err(|_| anyhow!("invalid record nonce"))?;
    let encrypted = cipher
        .encrypt(&nonce, record.as_slice())
        .map_err(|_| anyhow!("could not encrypt the notification"))?;
    let key_id_length =
        u8::try_from(as_public.len()).context("the sender key does not fit the header")?;
    let mut body = salt.to_vec();
    body.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    body.push(key_id_length);
    body.extend_from_slice(&as_public);
    body.extend_from_slice(&encrypted);
    Ok(body)
}

pub(super) fn encrypt(plaintext: &[u8], ua_public: &PublicKey, auth: &[u8]) -> Result<Vec<u8>> {
    let mut salt = [0_u8; SALT_BYTES];
    getrandom::fill(&mut salt).context("could not generate a random number")?;
    let as_secret = fresh(|bytes| SecretKey::from_slice(bytes).ok())?;
    seal(&salt, &as_secret, plaintext, ua_public, auth)
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    use super::*;

    fn decode(text: &str) -> Vec<u8> {
        URL_SAFE_NO_PAD.decode(text).unwrap()
    }

    // The example of RFC 8291, appendix A.
    #[test]
    fn rfc_8291_appendix_a() {
        let as_secret =
            SecretKey::from_slice(&decode("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")).unwrap();
        let ua_public = PublicKey::from_sec1_bytes(&decode(
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        ))
        .unwrap();
        let salt: [u8; SALT_BYTES] = decode("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let body = seal(
            &salt,
            &as_secret,
            b"When I grow up, I want to be a watermelon",
            &ua_public,
            &decode("BTBZMqHH6r4Tts7J_aSIgg"),
        )
        .unwrap();
        let expected = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";
        assert_eq!(URL_SAFE_NO_PAD.encode(body), expected);
    }

    #[test]
    fn fresh_keys_differ_between_calls() {
        let first = encrypt(
            b"x",
            &SecretKey::from_slice(&[7_u8; 32]).unwrap().public_key(),
            &[0_u8; AUTH_BYTES],
        )
        .unwrap();
        let second = encrypt(
            b"x",
            &SecretKey::from_slice(&[7_u8; 32]).unwrap().public_key(),
            &[0_u8; AUTH_BYTES],
        )
        .unwrap();
        assert_ne!(first, second);
    }
}
