mod assets;
mod devices;
mod guard;
mod messages;
mod panes;
mod push;
mod sessions;
mod stream;

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{StatusCode, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde_json::json;

use crate::auth::Auth;
use crate::config::{self, Config};
use crate::push::Push;
use crate::session::Sessions;
use crate::terminal::{self, Registry};
use crate::transcribe::Transcriber;
use crate::uploads;
use crate::usage::Usage;

use assets::{ICON_LARGE, ICON_SMALL, MANIFEST, PAGE, SCRIPT, STYLE, WORKER, icon};
use devices::{devices, disconnect, pair, revoke};
use guard::{
    MAX_BODY_BYTES, TRANSCRIPTION_PATH, UPLOAD_PATH, require_device, same_origin, timed_body,
};
use messages::{message, transcribe, upload};
use panes::{open_pane, pane_answers, pane_close, pane_input, pane_key, pane_screen};
use push::{push_kinds, push_status, push_subscribe, push_test, push_text, push_unsubscribe};
use sessions::{
    create, current_settings, end, interrupt, list, meta, permission, profiles, settings,
    take_over, usage,
};
use stream::events;

const USAGE_SAMPLE: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct App {
    pub config: Config,
    pub auth: Auth,
    pub push: Arc<Push>,
    pub sessions: Sessions,
    transcriber: Transcriber,
    usage: Usage,
    takeovers: Mutex<HashSet<String>>,
}

impl App {
    pub fn new(config: Config) -> anyhow::Result<Self> {
        let dir = config::config_dir(&config.home);
        let auth = Auth::load(&dir)?;
        let push = Push::load(&dir, config.public.is_some())?;
        let transcriber = Transcriber::new(config.transcribe.clone());
        Ok(Self {
            config,
            auth,
            push,
            sessions: Sessions::default(),
            transcriber,
            usage: Usage::default(),
            takeovers: Mutex::default(),
        })
    }

    // The app's own claude sessions are excluded: they are not terminal sessions.
    pub(crate) fn terminals(&self) -> Vec<Registry> {
        terminal::list(&self.config.home, &self.sessions.pids())
    }
}

type Shared = State<Arc<App>>;

#[derive(Debug)]
struct Failure(StatusCode, String);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for Failure {
    fn from(error: anyhow::Error) -> Self {
        Self(StatusCode::BAD_REQUEST, format!("{error:#}"))
    }
}

// The app translates this text: every route that refuses a read-only session must send exactly it.
fn read_only() -> Failure {
    Failure(
        StatusCode::CONFLICT,
        "Terminal or unknown session: read-only".into(),
    )
}

// Another session may rewrite the statusline without limits at any time: sample constantly to catch good values.
pub async fn sample_usage(app: Arc<App>) {
    loop {
        app.usage.sample(&app.config.home);
        tokio::time::sleep(USAGE_SAMPLE).await;
    }
}

pub fn router(app: Arc<App>) -> Router {
    let private = Router::new()
        .route("/api/profiles", get(profiles))
        .route("/api/sessions", get(list).post(create))
        .route("/api/sessions/{id}/events", get(events))
        .route("/api/sessions/{id}/messages", post(message))
        .route(
            "/api/sessions/{id}/permissions/{request_id}",
            post(permission),
        )
        .route("/api/sessions/{id}/meta", get(meta))
        .route(
            "/api/sessions/{id}/settings",
            get(current_settings).post(settings),
        )
        .route("/api/sessions/{id}/interrupt", post(interrupt))
        .route("/api/sessions/{id}/end", post(end))
        .route("/api/sessions/{id}/takeover", post(take_over))
        .route("/api/usage", get(usage))
        .route(
            UPLOAD_PATH,
            post(upload).layer(DefaultBodyLimit::max(uploads::MAX_BYTES)),
        )
        .route(
            TRANSCRIPTION_PATH,
            post(transcribe).layer(DefaultBodyLimit::max(uploads::MAX_BYTES)),
        )
        .route("/api/panes", post(open_pane))
        .route("/api/panes/{number}/screen", get(pane_screen))
        .route("/api/panes/{number}/input", post(pane_input))
        .route("/api/panes/{number}/key", post(pane_key))
        .route("/api/panes/{number}/answers", post(pane_answers))
        .route("/api/panes/{number}/close", post(pane_close))
        .route("/api/push", get(push_status))
        .route(
            "/api/push/subscription",
            put(push_subscribe).delete(push_unsubscribe),
        )
        .route("/api/push/kinds", put(push_kinds))
        .route("/api/push/text", put(push_text))
        .route("/api/push/test", post(push_test))
        .route("/api/devices", get(devices))
        .route("/api/devices/{id}", delete(revoke))
        .route("/api/disconnect", post(disconnect))
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&app),
            require_device,
        ));
    Router::new()
        .route(
            "/",
            get(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], PAGE) }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    SCRIPT,
                )
            }),
        )
        .route(
            "/sw.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    WORKER,
                )
            }),
        )
        .route(
            "/app.css",
            get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], STYLE) }),
        )
        .route(
            "/manifest.webmanifest",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "application/manifest+json")],
                    MANIFEST,
                )
            }),
        )
        .route("/favicon.ico", icon(ICON_SMALL))
        .route("/apple-touch-icon.png", icon(ICON_SMALL))
        .route("/icon-180.png", icon(ICON_SMALL))
        .route("/icon-512.png", icon(ICON_LARGE))
        .route(
            "/api/pair",
            post(pair).layer(middleware::from_fn(timed_body)),
        )
        .merge(private)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&app),
            same_origin,
        ))
        .with_state(app)
}
