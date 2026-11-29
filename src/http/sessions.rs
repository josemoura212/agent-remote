use std::sync::{Arc, PoisonError};

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::profile::{Kind, Profile};
use crate::session::{NewSession, Session, Settings, empty_meta, validate_cwd};
use crate::takeover;
use crate::terminal::{self, Registry};
use crate::tmux;

use super::messages::send_to_bridge;
use super::{App, Failure, Shared};

pub(super) async fn list(State(app): Shared) -> Json<Value> {
    let terminal = terminal::list(&app.config.home, &app.sessions.pids());
    let mut folders: Vec<String> = app
        .config
        .profiles
        .iter()
        .flat_map(Profile::folders)
        .map(|folder| folder.to_string_lossy().into_owned())
        .chain(terminal.iter().map(|entry| entry.cwd().to_owned()))
        .collect();
    folders.sort();
    folders.dedup();
    let mut sessions = app.sessions.summaries();
    sessions.extend(
        terminal
            .iter()
            .map(|entry| entry.summary(&app.config.profiles, &app.config.home)),
    );
    let claude_panes: Vec<u32> = terminal.iter().filter_map(Registry::pane).collect();
    let own_pane = tmux::own_pane();
    sessions.extend(
        tmux::panes()
            .await
            .iter()
            .filter(|pane| !claude_panes.contains(&pane.number) && own_pane != Some(pane.number))
            .map(tmux::Pane::summary),
    );
    let updated = |session: &Value| session.get("updatedAt").and_then(Value::as_u64);
    let rank = |session: &Value| match session.get("status").and_then(Value::as_str) {
        Some("waiting") => 0,
        Some("closed") => 2,
        _ => 1,
    };
    sessions.sort_by_key(|session| (rank(session), std::cmp::Reverse(updated(session))));
    Json(json!({ "machine": app.config.machine, "folders": folders, "sessions": sessions }))
}

pub(super) async fn profiles(State(app): Shared) -> Json<Value> {
    Json(Value::Array(
        app.config.profiles.iter().map(Profile::summary).collect(),
    ))
}

pub(super) async fn create(
    State(app): Shared,
    Json(body): Json<NewSession>,
) -> Result<Json<Value>, Failure> {
    let profile = app
        .config
        .profile(&body.profile)
        .ok_or_else(|| Failure(StatusCode::BAD_REQUEST, "Perfil desconhecido".into()))?;
    if profile.kind == Kind::Terminal {
        // The app sends model and effort to any profile, and they have no use here. A written request,
        // however, must not vanish silently.
        if !body.first_message.trim().is_empty() {
            return Err(Failure(
                StatusCode::BAD_REQUEST,
                "Este perfil abre um terminal e não aceita primeiro pedido".into(),
            ));
        }
        let cwd = validate_cwd(&app.config, &body.cwd, profile)?;
        let number = tmux::open_profile(&cwd, &body.name, profile).await?;
        return Ok(Json(json!({ "pane": number })));
    }
    Ok(Json(
        app.sessions.create(&app.config, profile, &body)?.summary(),
    ))
}

fn owned(app: &App, id: &str) -> Result<Arc<Session>, Failure> {
    app.sessions.get(id).ok_or_else(|| {
        Failure(
            StatusCode::CONFLICT,
            "Sessão do terminal ou inexistente: só leitura".into(),
        )
    })
}

pub(super) fn terminal_entry(app: &App, id: &str) -> Option<Registry> {
    terminal::list(&app.config.home, &app.sessions.pids())
        .into_iter()
        .find(|entry| entry.session_id() == id)
}

#[derive(Debug, Deserialize)]
pub(super) struct Decision {
    allow: bool,
}

pub(super) async fn permission(
    State(app): Shared,
    Path((id, request_id)): Path<(String, String)>,
    Json(body): Json<Decision>,
) -> Result<StatusCode, Failure> {
    owned(&app, &id)?.answer(&request_id, body.allow)?;
    Ok(StatusCode::OK)
}

pub(super) async fn meta(State(app): Shared, Path(id): Path<String>) -> Json<Value> {
    Json(
        app.sessions
            .get(&id)
            .map_or_else(empty_meta, |session| session.meta()),
    )
}

pub(super) async fn current_settings(
    State(app): Shared,
    Path(id): Path<String>,
) -> Result<Json<Value>, Failure> {
    Ok(Json(owned(&app, &id)?.current_settings().await?))
}

pub(super) async fn settings(
    State(app): Shared,
    Path(id): Path<String>,
    Json(body): Json<Settings>,
) -> Result<Json<Value>, Failure> {
    Ok(Json(owned(&app, &id)?.apply_settings(&body).await?))
}

pub(super) async fn interrupt(
    State(app): Shared,
    Path(id): Path<String>,
) -> Result<StatusCode, Failure> {
    if let Some(session) = app.sessions.get(&id) {
        session.interrupt()?;
    } else {
        send_to_bridge(&app, &id, json!({ "action": "interrupt" })).await?;
    }
    Ok(StatusCode::OK)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Takeover {
    #[serde(default)]
    close_original: bool,
}

pub(super) async fn take_over(
    State(app): Shared,
    Path(id): Path<String>,
    Json(body): Json<Takeover>,
) -> Result<Json<Value>, Failure> {
    let is_first = app
        .takeovers
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id.clone());
    if !is_first {
        return Err(Failure(
            StatusCode::CONFLICT,
            "Esta sessão já está sendo retomada".into(),
        ));
    }
    // Own task: if the phone disconnects after SIGTERM, the pane must still open.
    let task = tokio::spawn(async move {
        let own_pids = app.sessions.pids();
        let outcome = takeover::run(&app.config, &own_pids, &id, body.close_original).await;
        app.takeovers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
        outcome
    });
    let number = task.await.map_err(|error| anyhow::anyhow!(error))??;
    Ok(Json(json!({ "pane": number })))
}

pub(super) async fn usage(State(app): Shared) -> Json<Value> {
    let limits = app
        .usage
        .limits(&app.config.home, &app.config.profiles)
        .await;
    Json(json!({ "limits": limits }))
}

pub(super) async fn end(State(app): Shared, Path(id): Path<String>) -> Result<StatusCode, Failure> {
    owned(&app, &id)?.end();
    Ok(StatusCode::OK)
}
