use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

use crate::config::config_dir;
use crate::names::is_plain_name;

pub const MAX_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_PER_MESSAGE: usize = 4;
const KEEP: Duration = Duration::from_hours(24);
const NAME_BYTES: usize = 18;

#[derive(Debug)]
pub struct Image {
    pub path: PathBuf,
    pub media_type: &'static str,
}

impl Image {
    pub fn base64(&self) -> Result<String> {
        let bytes = std::fs::read(&self.path).context("image unavailable")?;
        Ok(STANDARD.encode(bytes))
    }
}

// The type comes from the content: name and headers sent by the phone decide nothing.
fn kind_of(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("png", "image/png"))
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some(("jpg", "image/jpeg"))
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(("gif", "image/gif"))
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(("webp", "image/webp"))
    } else {
        None
    }
}

fn dir(home: &Path) -> PathBuf {
    config_dir(home).join("uploads")
}

fn prune(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let age = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok());
        if age.is_some_and(|age| age > KEEP) {
            // A failure here only postpones cleanup to the next upload.
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub fn save(home: &Path, bytes: &[u8]) -> Result<String> {
    let Some((extension, _)) = kind_of(bytes) else {
        bail!("Only PNG, JPEG, GIF or WebP images are accepted");
    };
    let path = store(home, bytes, extension)?;
    let name = path.file_name().context("Invalid image")?;
    Ok(name.to_string_lossy().into_owned())
}

pub(crate) fn store(home: &Path, bytes: &[u8], extension: &str) -> Result<PathBuf> {
    let folder = dir(home);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)?;
    prune(&folder);
    let mut random = [0; NAME_BYTES];
    getrandom::fill(&mut random).map_err(|error| anyhow::anyhow!("no randomness: {error}"))?;
    let path = folder.join(format!("{}.{extension}", URL_SAFE_NO_PAD.encode(random)));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?
        .write_all(bytes)?;
    Ok(path)
}

pub fn find(home: &Path, name: &str) -> Result<Image> {
    // The name comes from the phone and becomes a path: no slash and a single dot.
    let Some((stem, extension)) = name.split_once('.') else {
        bail!("Invalid image");
    };
    let media_type = match extension {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => bail!("Invalid image"),
    };
    if !is_plain_name(stem) {
        bail!("Invalid image");
    }
    prune(&dir(home));
    let path = dir(home).join(name);
    if !path.is_file() {
        bail!("The image expired: send it again");
    }
    Ok(Image { path, media_type })
}
