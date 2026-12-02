use axum::Json;
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::push::{Kind, Lang, TestRefusal};

use super::guard::DeviceId;
use super::{Failure, Shared};

#[derive(Debug, Deserialize)]
pub(super) struct Keys {
    p256dh: String,
    auth: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct SubscriptionRequest {
    endpoint: String,
    keys: Keys,
    lang: Lang,
}

#[derive(Debug, Deserialize)]
pub(super) struct KindsRequest {
    muted: Vec<Kind>,
}

#[derive(Debug, Deserialize)]
pub(super) struct TextRequest {
    show: bool,
}

pub(super) async fn push_status(
    State(app): Shared,
    Extension(DeviceId(device)): Extension<DeviceId>,
) -> Json<Value> {
    let subscribed = app.push.is_subscribed(&device);
    Json(json!({
        "available": app.push.is_available(),
        "publicKey": app.push.public_key(),
        "subscribed": subscribed,
        "enabled": subscribed,
        "muted": app.push.muted(&device),
        "showText": app.push.shows_text(&device),
    }))
}

pub(super) async fn push_subscribe(
    State(app): Shared,
    Extension(DeviceId(device)): Extension<DeviceId>,
    Json(body): Json<SubscriptionRequest>,
) -> Result<StatusCode, Failure> {
    app.push.subscribe(
        &device,
        &body.endpoint,
        &body.keys.p256dh,
        &body.keys.auth,
        body.lang,
    )?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn push_kinds(
    State(app): Shared,
    Extension(DeviceId(device)): Extension<DeviceId>,
    Json(body): Json<KindsRequest>,
) -> Result<StatusCode, Failure> {
    app.push.set_muted(&device, &body.muted)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn push_text(
    State(app): Shared,
    Extension(DeviceId(device)): Extension<DeviceId>,
    Json(body): Json<TextRequest>,
) -> Result<StatusCode, Failure> {
    app.push.set_show_text(&device, body.show)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn push_unsubscribe(
    State(app): Shared,
    Extension(DeviceId(device)): Extension<DeviceId>,
) -> Result<StatusCode, Failure> {
    app.push.unsubscribe(&device)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn push_test(
    State(app): Shared,
    Extension(DeviceId(device)): Extension<DeviceId>,
) -> Result<StatusCode, Failure> {
    app.push.test(&device).map_err(|refusal| match refusal {
        TestRefusal::Unavailable => Failure(StatusCode::CONFLICT, "Push is not available".into()),
        TestRefusal::NotSubscribed => {
            Failure(StatusCode::CONFLICT, "This device is not subscribed".into())
        }
        TestRefusal::TooSoon => Failure(
            StatusCode::TOO_MANY_REQUESTS,
            "Wait a few seconds between tests".into(),
        ),
    })?;
    Ok(StatusCode::ACCEPTED)
}
