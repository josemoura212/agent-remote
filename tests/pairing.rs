use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use agent_remote::auth::{Auth, random_token};

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("agent-remote-pairing-{}-{id}", std::process::id()));
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn paired(auth: &Auth, name: &str) -> Option<String> {
    let code = auth.new_pairing_code().ok()?;
    auth.pair(&code, name).ok()?
}

#[test]
fn a_pairing_code_works_once() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    let code = auth.new_pairing_code().unwrap();
    assert!(auth.pair(&code, "phone").unwrap().is_some());
    assert!(auth.pair(&code, "phone").unwrap().is_none());
    assert_eq!(auth.devices().len(), 1);
}

#[test]
fn an_unknown_code_pairs_nothing() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    auth.new_pairing_code().unwrap();
    assert!(
        auth.pair(&random_token().unwrap(), "phone")
            .unwrap()
            .is_none()
    );
    assert!(auth.pair("", "phone").unwrap().is_none());
    assert_eq!(auth.devices().len(), 0);
}

#[test]
fn each_code_is_different_and_each_pairs_its_own_device() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    let first = auth.new_pairing_code().unwrap();
    let second = auth.new_pairing_code().unwrap();
    assert_ne!(first, second);
    let token_a = auth.pair(&first, "a").unwrap().unwrap();
    let token_b = auth.pair(&second, "b").unwrap().unwrap();
    assert_ne!(token_a, token_b);
    assert_eq!(auth.device_for(&token_a).unwrap().name, "a");
    assert_eq!(auth.device_for(&token_b).unwrap().name, "b");
}

#[test]
fn only_the_issued_token_identifies_a_device() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    let token = paired(&auth, "phone").unwrap();
    assert!(auth.device_for(&token).is_some());
    assert!(auth.device_for("").is_none());
    assert!(auth.device_for(&format!("{token}x")).is_none());
    assert!(auth.device_for(&token[..token.len() - 1]).is_none());
}

#[test]
fn the_device_file_keeps_only_a_hash_of_the_token_and_is_private() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    let token = paired(&auth, "phone").unwrap();
    let file = scratch.path().join("devices.json");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains(&token));
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let dir_mode = std::fs::metadata(scratch.path())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(dir_mode & 0o077, 0);
}

#[test]
fn a_paired_device_survives_a_restart() {
    let scratch = Scratch::new();
    let token = paired(&Auth::load(scratch.path()).unwrap(), "phone").unwrap();
    let again = Auth::load(scratch.path()).unwrap();
    assert_eq!(again.device_for(&token).unwrap().name, "phone");
}

#[test]
fn a_restart_forgets_unused_codes() {
    let scratch = Scratch::new();
    let code = Auth::load(scratch.path())
        .unwrap()
        .new_pairing_code()
        .unwrap();
    let again = Auth::load(scratch.path()).unwrap();
    assert!(again.pair(&code, "phone").unwrap().is_none());
}

#[test]
fn revoking_removes_the_device_now_and_after_a_restart() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    let kept = paired(&auth, "kept").unwrap();
    let dropped = paired(&auth, "dropped").unwrap();
    let id = auth.device_for(&dropped).unwrap().id;
    assert!(auth.revoke(&id).unwrap());
    assert!(auth.device_for(&dropped).is_none());
    assert!(!auth.is_paired(&id));
    assert!(!auth.revoke(&id).unwrap());
    let again = Auth::load(scratch.path()).unwrap();
    assert!(again.device_for(&dropped).is_none());
    assert!(again.device_for(&kept).is_some());
}

#[test]
fn revoking_tells_the_open_streams() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    let token = paired(&auth, "phone").unwrap();
    let id = auth.device_for(&token).unwrap().id;
    let mut signal = auth.revocations();
    assert!(signal.try_recv().is_err());
    assert!(auth.revoke(&id).unwrap());
    assert!(signal.try_recv().is_ok());
}

#[test]
fn the_device_name_cannot_forge_terminal_output() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    let token = paired(&auth, "ph\u{1b}[2Jo\rne\u{202e}x\u{2066}y\u{200f}z\n!").unwrap();
    assert_eq!(auth.device_for(&token).unwrap().name, "ph[2Jonexyz!");
}

#[test]
fn the_device_name_is_capped_at_sixty_characters() {
    let scratch = Scratch::new();
    let auth = Auth::load(scratch.path()).unwrap();
    let token = paired(&auth, &"é".repeat(200)).unwrap();
    assert_eq!(auth.device_for(&token).unwrap().name.chars().count(), 60);
}

#[test]
fn a_corrupted_device_file_is_an_error_not_an_empty_list() {
    let scratch = Scratch::new();
    drop(Auth::load(scratch.path()).unwrap());
    std::fs::write(scratch.path().join("devices.json"), "not json").unwrap();
    assert!(Auth::load(scratch.path()).is_err());
}
