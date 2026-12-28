use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::uploads;

use super::{Failure, Shared};

// Bearer only. A cookie would leak to another port on the same IP, which browsers treat as same-site.
fn token_from(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

// A fixed Host blocks DNS rebinding; a fixed Origin blocks another port on the same IP.
pub(super) async fn same_origin(State(app): Shared, request: Request, next: Next) -> Response {
    let address = app.config.address.to_string();
    let plain_origin = format!("http://{address}");
    let public = app.config.public.as_ref();
    let headers = request.headers();
    let host_matches = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|host| host == address || public.is_some_and(|public| host == public.host));
    let origin_matches = headers.get(header::ORIGIN).is_none_or(|value| {
        value.to_str().is_ok_and(|origin| {
            origin == plain_origin || public.is_some_and(|public| origin == public.origin)
        })
    });
    if !host_matches || (request.method() != Method::GET && !origin_matches) {
        return Failure(StatusCode::FORBIDDEN, "Origin rejected".into()).into_response();
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        header::HeaderValue::from_static(
            "default-src 'self'; script-src 'self'; style-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
    );
    headers.insert(
        header::REFERRER_POLICY,
        header::HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}

const BODY_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_PAIR_BYTES: usize = 4 * 1024;
pub(super) const MAX_BODY_BYTES: usize = 256 * 1024;
pub(super) const UPLOAD_PATH: &str = "/api/uploads";
pub(super) const TRANSCRIPTION_PATH: &str = "/api/transcriptions";

#[derive(Debug, Clone)]
pub(super) struct DeviceId(pub(super) String);

async fn buffered(request: Request, limit: usize) -> Result<Request, Failure> {
    let (parts, body) = request.into_parts();
    let bytes = tokio::time::timeout(BODY_TIMEOUT, to_bytes(body, limit))
        .await
        .map_err(|_| Failure(StatusCode::REQUEST_TIMEOUT, "Upload took too long".into()))?
        .map_err(|_| {
            Failure(
                StatusCode::PAYLOAD_TOO_LARGE,
                "Request body too large".into(),
            )
        })?;
    Ok(Request::from_parts(parts, Body::from(bytes)))
}

pub(super) async fn timed_body(request: Request, next: Next) -> Response {
    // Before pairing nobody sends more than a code and a name.
    match buffered(request, MAX_PAIR_BYTES).await {
        Ok(request) => next.run(request).await,
        Err(failure) => failure.into_response(),
    }
}

pub(super) async fn require_device(State(app): Shared, request: Request, next: Next) -> Response {
    let refused = || Failure(StatusCode::UNAUTHORIZED, "Device not paired".into()).into_response();
    let paired = |request: &Request| {
        token_from(request.headers()).and_then(|token| app.auth.device_for(token))
    };
    let Some(first) = paired(&request) else {
        return refused();
    };
    app.push.touch(&first.id);
    let limit = if [UPLOAD_PATH, TRANSCRIPTION_PATH].contains(&request.uri().path()) {
        uploads::MAX_BYTES
    } else {
        MAX_BODY_BYTES
    };
    let mut request = match buffered(request, limit).await {
        Ok(request) => request,
        Err(failure) => return failure.into_response(),
    };
    // Checked again after the body: revoking during a slow upload must stop the effect.
    let Some(device) = paired(&request) else {
        return refused();
    };
    request.extensions_mut().insert(DeviceId(device.id));
    next.run(request).await
}
