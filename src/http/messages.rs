use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::bridge;
use crate::uploads::{self, Image};

use super::sessions::terminal_entry;
use super::{App, Failure, Shared, read_only};

#[derive(Debug, Deserialize)]
pub(super) struct Message {
    pub(super) text: String,
    #[serde(default)]
    images: Vec<String>,
}

pub(super) fn images_of(app: &App, message: &Message) -> Result<Vec<Image>, Failure> {
    let refused = |reason: String| Failure(StatusCode::BAD_REQUEST, reason);
    if message.images.len() > uploads::MAX_PER_MESSAGE {
        return Err(refused("Too many images in one message".into()));
    }
    let images: Vec<Image> = message
        .images
        .iter()
        .map(|name| uploads::find(&app.config.home, name))
        .collect::<anyhow::Result<_>>()
        .map_err(|error| refused(error.to_string()))?;
    if message.text.trim().is_empty() && images.is_empty() {
        return Err(refused("Empty message".into()));
    }
    Ok(images)
}

pub(super) async fn upload(State(app): Shared, body: Bytes) -> Result<Json<Value>, Failure> {
    let name = uploads::save(&app.config.home, &body)
        .map_err(|error| Failure(StatusCode::BAD_REQUEST, error.to_string()))?;
    Ok(Json(json!({ "image": name })))
}

pub(super) async fn transcribe(State(app): Shared, body: Bytes) -> Result<Json<Value>, Failure> {
    let text = app.transcriber.run(&app.config.home, &body).await?;
    Ok(Json(json!({ "text": text })))
}

pub(super) async fn message(
    State(app): Shared,
    Path(id): Path<String>,
    Json(body): Json<Message>,
) -> Result<StatusCode, Failure> {
    let images = images_of(&app, &body)?;
    let text = body.text.trim();
    if let Some(session) = app.sessions.get(&id) {
        session.send(text, &images)?;
    } else {
        refuse_control_characters(text)?;
        // The bridge delivers text only: Claude opens the image by its path.
        let mut parts: Vec<String> = images
            .iter()
            .map(|image| format!("[Attached image: {}]", image.path.display()))
            .collect();
        parts.push(text.to_owned());
        let text = parts.join("\n").trim().to_owned();
        send_to_bridge(&app, &id, json!({ "action": "send", "text": text })).await?;
    }
    Ok(StatusCode::ACCEPTED)
}

pub(super) fn refuse_control_characters(text: &str) -> Result<(), Failure> {
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return Err(Failure(
            StatusCode::BAD_REQUEST,
            "Text contains a control character".into(),
        ));
    }
    Ok(())
}

// Only pane-less terminal sessions, id taken from the registry: URL input never becomes a path.
pub(super) async fn send_to_bridge(app: &App, id: &str, command: Value) -> Result<(), Failure> {
    let entry = terminal_entry(app, id)
        .filter(|entry| entry.pane().is_none())
        .filter(|entry| bridge::is_live(&app.config.home, entry.session_id()))
        .ok_or_else(read_only)?;
    if entry.is_waiting() {
        return Err(Failure(
            StatusCode::CONFLICT,
            "A request is open: answer it on the computer".into(),
        ));
    }
    let home = app.config.home.clone();
    let session_id = entry.session_id().to_owned();
    // Own task: if the phone disconnects while waiting, the unread request must still be removed.
    tokio::spawn(async move { bridge::deliver(&home, &session_id, &command).await })
        .await
        .map_err(|error| anyhow::anyhow!(error))??;
    Ok(())
}
