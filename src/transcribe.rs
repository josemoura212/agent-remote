use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::process::Command;
use tokio::sync::Mutex;

use crate::uploads;

const TIMEOUT: Duration = Duration::from_mins(3);

#[derive(Debug, Default)]
pub struct Transcriber {
    command: Option<PathBuf>,
    // One at a time: each run loads a speech model of more than a gigabyte.
    running: Mutex<()>,
}

struct Recording(PathBuf);

impl Drop for Recording {
    fn drop(&mut self) {
        // The next upload prunes whatever is left behind.
        let _ = std::fs::remove_file(&self.0);
    }
}

// The type comes from the content, as with images. iOS records MP4, Android and desktop WebM or Ogg.
fn extension_of(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x1a\x45\xdf\xa3") {
        Some("webm")
    } else if bytes.get(4..8) == Some(b"ftyp") {
        Some("mp4")
    } else if bytes.starts_with(b"OggS") {
        Some("ogg")
    } else {
        None
    }
}

impl Transcriber {
    pub fn new(command: Option<PathBuf>) -> Self {
        Self {
            command,
            running: Mutex::default(),
        }
    }

    pub async fn run(&self, home: &Path, bytes: &[u8]) -> Result<String> {
        let Some(command) = &self.command else {
            bail!("Voice is not set up on this computer");
        };
        let Some(extension) = extension_of(bytes) else {
            bail!("Unsupported audio format");
        };
        let Ok(_turn) = self.running.try_lock() else {
            bail!("Another recording is being transcribed: try again");
        };
        let recording = Recording(uploads::store(home, bytes, extension)?);
        let output = Command::new(command)
            .arg(&recording.0)
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(TIMEOUT, output)
            .await
            .context("The transcription took too long")?
            .context("could not run the transcriber")?;
        if !output.status.success() {
            tracing::warn!(
                status = %output.status,
                error = %String::from_utf8_lossy(&output.stderr).trim(),
                "transcriber failed"
            );
            bail!("The transcription failed: see the daemon log");
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if text.is_empty() {
            bail!("No speech was recognized");
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{Transcriber, extension_of};

    #[test]
    fn recognizes_what_phones_record() {
        assert_eq!(extension_of(b"\x1a\x45\xdf\xa3rest"), Some("webm"));
        assert_eq!(extension_of(b"\0\0\0\x1cftypiso5"), Some("mp4"));
        assert_eq!(extension_of(b"OggS\0"), Some("ogg"));
        assert_eq!(extension_of(b"#!/bin/sh"), None);
        assert_eq!(extension_of(b""), None);
    }

    #[tokio::test]
    async fn refuses_when_voice_is_not_set_up() {
        let error = Transcriber::new(None)
            .run(std::path::Path::new("/nonexistent"), b"OggS")
            .await
            .unwrap_err();
        assert_eq!(error.to_string(), "Voice is not set up on this computer");
    }
}
