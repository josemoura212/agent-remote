use std::sync::Arc;

use axum::http::header;
use axum::routing::{MethodRouter, get};

use super::App;

pub(super) const PAGE: &str = include_str!("../../web/dist/index.html");
pub(super) const SCRIPT: &str = include_str!("../../web/dist/app.js");
pub(super) const STYLE: &str = include_str!("../../web/dist/app.css");
pub(super) const WORKER: &str = include_str!("../../web/dist/sw.js");
pub(super) const MANIFEST: &str = include_str!("../../web/dist/manifest.webmanifest");
pub(super) const ICON_SMALL: &[u8] = include_bytes!("../../web/dist/icon-180.png");
pub(super) const ICON_LARGE: &[u8] = include_bytes!("../../web/dist/icon-512.png");

// Outside require_device: iOS fetches the icon without the Authorization header.
pub(super) fn icon(bytes: &'static [u8]) -> MethodRouter<Arc<App>> {
    get(move || async move { ([(header::CONTENT_TYPE, "image/png")], bytes) })
}
