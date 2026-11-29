use axum::http::Uri;

const MAX_ENDPOINT: usize = 2048;
const HOSTS: [&str; 2] = ["fcm.googleapis.com", "updates.push.services.mozilla.com"];
const SUFFIXES: [&str; 1] = [".push.apple.com"];

// The endpoint comes from the browser: without this list the daemon would POST to any address a paired device names.
pub(super) fn validated(text: &str) -> Option<Uri> {
    if text.len() > MAX_ENDPOINT {
        return None;
    }
    let uri: Uri = text.parse().ok()?;
    if uri.scheme_str() != Some("https") {
        return None;
    }
    let authority = uri.authority()?;
    if authority.as_str().contains('@') || authority.port().is_some() {
        return None;
    }
    let host = authority.host();
    let known = HOSTS.contains(&host) || SUFFIXES.iter().any(|suffix| host.ends_with(suffix));
    known.then_some(uri)
}
