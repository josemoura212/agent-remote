use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use super::guard::DeviceId;
use super::{Failure, Shared};

#[derive(Debug, Deserialize)]
pub(super) struct PairRequest {
    code: String,
    name: String,
}

pub(super) async fn pair(
    State(app): Shared,
    Json(body): Json<PairRequest>,
) -> Result<Json<Value>, Failure> {
    let token = app
        .auth
        .pair(&body.code, &body.name)?
        .ok_or_else(|| Failure(StatusCode::UNAUTHORIZED, "Link usado ou vencido".into()))?;
    Ok(Json(json!({ "token": token })))
}

pub(super) async fn devices(State(app): Shared) -> Json<Value> {
    Json(json!(app
        .auth
        .devices()
        .iter()
        .map(|device| json!({ "id": device.id, "name": device.name, "createdAt": device.created_at }))
        .collect::<Vec<_>>()))
}

pub(super) async fn revoke(
    State(app): Shared,
    Path(id): Path<String>,
) -> Result<StatusCode, Failure> {
    if app.auth.revoke(&id)? {
        Ok(StatusCode::OK)
    } else {
        Err(Failure(
            StatusCode::NOT_FOUND,
            "Aparelho não encontrado".into(),
        ))
    }
}

// The id comes from the verified token: here a device can only disconnect itself.
pub(super) async fn disconnect(
    State(app): Shared,
    Extension(DeviceId(device)): Extension<DeviceId>,
) -> Result<StatusCode, Failure> {
    app.auth.revoke(&device)?;
    Ok(StatusCode::OK)
}
