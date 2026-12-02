mod ece;
mod endpoint;
mod vapid;
mod watch;

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use axum::http::{Method, Request, StatusCode, header};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http_body_util::Full;
use hyper::body::Bytes;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use p256::PublicKey;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::names::is_plain_name;

use vapid::Vapid;
pub use watch::watch;

const STORE_FILE: &str = "push.json";
const SEEN_WINDOW: Duration = Duration::from_secs(20);
const COOLDOWN: Duration = Duration::from_secs(30);
const TEST_COOLDOWN: Duration = Duration::from_secs(10);
const HOUR: Duration = Duration::from_hours(1);
const HOUR_BUDGET: usize = 30;
// Separate and smaller: a chatty or injected agent must never use up the budget of "waiting for you".
const MESSAGE_BUDGET: usize = 10;
const TTL: Duration = Duration::from_mins(10);
const SEND_TIMEOUT: Duration = Duration::from_secs(10);
const TOPIC_CHARS: usize = 22;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Waiting,
    Finished,
    Ended,
    Stuck,
    Message,
    Test,
}

impl Kind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Finished => "finished",
            Self::Ended => "ended",
            Self::Stuck => "stuck",
            Self::Message => "message",
            Self::Test => "test",
        }
    }

    const fn urgency(self) -> &'static str {
        match self {
            Self::Waiting | Self::Stuck | Self::Test => "high",
            Self::Finished | Self::Ended | Self::Message => "normal",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Lang {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "pt-BR")]
    Portuguese,
    #[serde(rename = "es")]
    Spanish,
}

impl Lang {
    const fn as_str(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Portuguese => "pt-BR",
            Self::Spanish => "es",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Subscription {
    endpoint: String,
    p256dh: String,
    auth: String,
    lang: Lang,
    #[serde(default)]
    muted: Vec<Kind>,
    #[serde(default)]
    show_text: bool,
}

// The endpoint is a capability URL and the keys decrypt nothing but still identify the device: never printed.
impl std::fmt::Debug for Subscription {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Subscription")
            .finish_non_exhaustive()
    }
}

impl Subscription {
    fn keys(&self) -> Result<(PublicKey, Vec<u8>)> {
        let public = URL_SAFE_NO_PAD
            .decode(&self.p256dh)
            .ok()
            .and_then(|bytes| PublicKey::from_sec1_bytes(&bytes).ok())
            .context("invalid p256dh key")?;
        let auth = URL_SAFE_NO_PAD
            .decode(&self.auth)
            .ok()
            .filter(|bytes| bytes.len() == ece::AUTH_BYTES)
            .context("invalid auth secret")?;
        Ok((public, auth))
    }
}

#[derive(Debug, Default)]
struct State {
    subscriptions: HashMap<String, Subscription>,
    seen: HashMap<String, Instant>,
    sent: HashMap<(String, Kind), Instant>,
    budget: HashMap<String, VecDeque<Instant>>,
    message_budget: HashMap<String, VecDeque<Instant>>,
}

/// What became of an agent message: devices it was queued for, and devices skipped for the hourly limit.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessageOutcome {
    pub queued: usize,
    pub over_budget: usize,
}

#[derive(Debug)]
struct Sender {
    vapid: Vapid,
    client: Client<HttpsConnector<HttpConnector>, Full<Bytes>>,
}

#[derive(Debug)]
pub struct Push {
    file: PathBuf,
    sender: Option<Arc<Sender>>,
    state: Mutex<State>,
}

#[derive(Debug, Clone, Copy)]
pub enum TestRefusal {
    Unavailable,
    NotSubscribed,
    TooSoon,
}

// An unreadable file (truncated, or written by a newer version) must not keep the daemon down: push is optional.
fn read_store(file: &Path) -> Result<HashMap<String, Subscription>> {
    match fs::read(file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(subscriptions) => Ok(subscriptions),
            Err(error) => {
                let aside = file.with_extension("json.bad");
                tracing::warn!(%error, aside = %aside.display(), "push.json is unreadable: starting without subscriptions");
                fs::rename(file, &aside)?;
                Ok(HashMap::new())
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(HashMap::new()),
        Err(error) => Err(error.into()),
    }
}

fn within_budget(
    windows: &mut HashMap<String, VecDeque<Instant>>,
    device: &str,
    now: Instant,
    limit: usize,
) -> bool {
    let sent = windows.entry(device.to_owned()).or_default();
    while sent
        .front()
        .is_some_and(|first| now.duration_since(*first) >= HOUR)
    {
        sent.pop_front();
    }
    if sent.len() >= limit {
        return false;
    }
    sent.push_back(now);
    true
}

fn build_sender(dir: &Path) -> Result<Sender> {
    let vapid = Vapid::load_or_create(dir)?;
    let connector = HttpsConnectorBuilder::new()
        .with_native_roots()
        .context("could not load the system certificates")?
        .https_only()
        .enable_http1()
        .build();
    let client = Client::builder(TokioExecutor::new()).build(connector);
    Ok(Sender { vapid, client })
}

/// The text of a message an agent sends; the other kinds are worded by the service worker.
#[derive(Debug, Clone)]
pub struct Text {
    pub title: String,
    pub body: String,
}

impl Sender {
    async fn send(
        &self,
        subscription: &Subscription,
        kind: Kind,
        url: &str,
        text: Option<&Text>,
    ) -> Result<StatusCode> {
        let uri = endpoint::validated(&subscription.endpoint).context("endpoint not allowed")?;
        let audience = format!("https://{}", uri.host().context("endpoint has no host")?);
        let (public, auth) = subscription.keys()?;
        let payload = text.map_or_else(
            || json!({ "kind": kind.as_str(), "lang": subscription.lang.as_str(), "url": url }),
            |text| {
                json!({
                    "kind": kind.as_str(),
                    "lang": subscription.lang.as_str(),
                    "url": url,
                    "title": text.title,
                    "body": text.body,
                })
            },
        );
        let body = ece::encrypt(payload.to_string().as_bytes(), &public, &auth)?;
        let mut request = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("ttl", TTL.as_secs())
            .header(header::CONTENT_ENCODING, "aes128gcm")
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::AUTHORIZATION, self.vapid.authorization(&audience))
            .header("urgency", kind.urgency());
        // A topic replaces an undelivered notification with the same one: two messages must both arrive.
        if kind != Kind::Message {
            request = request.header("topic", topic_of(url, kind));
        }
        let request = request.body(Full::new(Bytes::from(body)))?;
        let response = tokio::time::timeout(SEND_TIMEOUT, self.client.request(request))
            .await
            .context("the push service did not answer in time")?
            .context("could not reach the push service")?;
        Ok(response.status())
    }
}

fn topic_of(url: &str, kind: Kind) -> String {
    let digest = URL_SAFE_NO_PAD.encode(Sha256::digest(format!("{url}:{}", kind.as_str())));
    digest.chars().take(TOPIC_CHARS).collect()
}

pub fn route_of(session: &str) -> String {
    if is_plain_name(session) {
        format!("/#/s/{session}")
    } else {
        "/".to_owned()
    }
}

impl Push {
    pub fn load(dir: &Path, wanted: bool) -> Result<Arc<Self>> {
        let sender = if wanted {
            match build_sender(dir) {
                Ok(sender) => Some(Arc::new(sender)),
                Err(error) => {
                    tracing::warn!(%error, "push is unavailable");
                    None
                }
            }
        } else {
            None
        };
        let subscriptions = read_store(&dir.join(STORE_FILE))?;
        Ok(Arc::new(Self {
            file: dir.join(STORE_FILE),
            sender,
            state: Mutex::new(State {
                subscriptions,
                ..State::default()
            }),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub const fn is_available(&self) -> bool {
        self.sender.is_some()
    }

    pub fn public_key(&self) -> Option<&str> {
        self.sender.as_ref().map(|sender| sender.vapid.public_key())
    }

    pub fn is_subscribed(&self, device: &str) -> bool {
        self.lock().subscriptions.contains_key(device)
    }

    pub fn touch(&self, device: &str) {
        self.lock().seen.insert(device.to_owned(), Instant::now());
    }

    pub fn subscribe(
        &self,
        device: &str,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
        lang: Lang,
    ) -> Result<()> {
        if !self.is_available() {
            bail!("Push is not available");
        }
        if endpoint::validated(endpoint).is_none() {
            bail!("Push endpoint not allowed");
        }
        let subscription = Subscription {
            endpoint: endpoint.to_owned(),
            p256dh: p256dh.to_owned(),
            auth: auth.to_owned(),
            lang,
            muted: Vec::new(),
            show_text: false,
        };
        subscription.keys()?;
        let mut state = self.lock();
        // The page re-sends its subscription on every visit: the choices made before must survive it.
        let (muted, show_text) = state
            .subscriptions
            .get(device)
            .map(|current| (current.muted.clone(), current.show_text))
            .unwrap_or_default();
        state.subscriptions.insert(
            device.to_owned(),
            Subscription {
                muted,
                show_text,
                ..subscription
            },
        );
        self.save(&state.subscriptions)
    }

    pub fn muted(&self, device: &str) -> Vec<Kind> {
        self.lock()
            .subscriptions
            .get(device)
            .map(|subscription| subscription.muted.clone())
            .unwrap_or_default()
    }

    pub fn set_muted(&self, device: &str, muted: &[Kind]) -> Result<()> {
        let mut kinds: Vec<Kind> = Vec::new();
        for kind in muted {
            if *kind != Kind::Test && !kinds.contains(kind) {
                kinds.push(*kind);
            }
        }
        self.change(device, |subscription| subscription.muted = kinds)
    }

    // Saved before it takes effect: if the file cannot be written, the app shows the old value and the daemon
    // must keep acting on it too.
    fn change(&self, device: &str, edit: impl FnOnce(&mut Subscription)) -> Result<()> {
        let mut state = self.lock();
        let mut next = state.subscriptions.clone();
        let Some(subscription) = next.get_mut(device) else {
            bail!("This device is not subscribed");
        };
        edit(subscription);
        self.save(&next)?;
        state.subscriptions = next;
        drop(state);
        Ok(())
    }

    pub fn shows_text(&self, device: &str) -> bool {
        self.lock()
            .subscriptions
            .get(device)
            .is_some_and(|subscription| subscription.show_text)
    }

    pub fn set_show_text(&self, device: &str, show: bool) -> Result<()> {
        self.change(device, |subscription| subscription.show_text = show)
    }

    pub fn unsubscribe(&self, device: &str) -> Result<()> {
        let mut state = self.lock();
        state.budget.remove(device);
        state.message_budget.remove(device);
        let removed = state.subscriptions.remove(device).is_some();
        let result = if removed {
            self.save(&state.subscriptions)
        } else {
            Ok(())
        };
        drop(state);
        result
    }

    pub fn prune(&self, paired: &HashSet<String>) {
        let mut state = self.lock();
        let before = state.subscriptions.len();
        state
            .subscriptions
            .retain(|device, _| paired.contains(device));
        state.seen.retain(|device, _| paired.contains(device));
        state.budget.retain(|device, _| paired.contains(device));
        state
            .message_budget
            .retain(|device, _| paired.contains(device));
        if state.subscriptions.len() != before
            && let Err(error) = self.save(&state.subscriptions)
        {
            tracing::warn!(%error, "could not save push.json");
        }
    }

    fn forget_if_unchanged(&self, device: &str, endpoint: &str) {
        let mut state = self.lock();
        if state
            .subscriptions
            .get(device)
            .is_some_and(|current| current.endpoint == endpoint)
        {
            state.subscriptions.remove(device);
            if let Err(error) = self.save(&state.subscriptions) {
                tracing::warn!(%error, "could not save push.json");
            }
        }
    }

    // A burst for the same session and kind sends once; a device stops at HOUR_BUDGET per hour.
    pub fn notify(self: &Arc<Self>, kind: Kind, session: &str, paired: &HashSet<String>) {
        let now = Instant::now();
        let mut state = self.lock();
        state
            .sent
            .retain(|_, sent| now.duration_since(*sent) < COOLDOWN);
        let key = (session.to_owned(), kind);
        if state.sent.contains_key(&key) {
            return;
        }
        let devices: Vec<String> = state
            .subscriptions
            .iter()
            .filter(|(_, subscription)| !subscription.muted.contains(&kind))
            .map(|(device, _)| device)
            .filter(|device| paired.contains(*device))
            .filter(|device| {
                state
                    .seen
                    .get(*device)
                    .is_none_or(|seen| now.duration_since(*seen) >= SEEN_WINDOW)
            })
            .cloned()
            .collect();
        let mut targets: Vec<(String, Subscription)> = Vec::new();
        for device in devices {
            if !within_budget(&mut state.budget, &device, now, HOUR_BUDGET) {
                continue;
            }
            if let Some(subscription) = state.subscriptions.get(&device).cloned() {
                targets.push((device, subscription));
            }
        }
        // Only a burst that reached someone is merged: one skipped because the app was open must not mute the next.
        if !targets.is_empty() {
            state.sent.insert(key, now);
        }
        drop(state);
        for (device, subscription) in targets {
            self.deliver(device, subscription, kind, &route_of(session), None);
        }
    }

    // Asked for explicitly by an agent: no burst merge and no "app is open" skip, only mute and the hourly budget.
    pub fn message(
        self: &Arc<Self>,
        route: &str,
        text: &Text,
        paired: &HashSet<String>,
    ) -> Result<MessageOutcome> {
        if !self.is_available() {
            bail!("Push is not available: the daemon needs HTTPS (RC_PUBLIC_ORIGIN)");
        }
        let now = Instant::now();
        let mut state = self.lock();
        let devices: Vec<String> = state
            .subscriptions
            .iter()
            .filter(|(device, subscription)| {
                paired.contains(*device) && !subscription.muted.contains(&Kind::Message)
            })
            .map(|(device, _)| device.clone())
            .collect();
        let mut targets: Vec<(String, Subscription)> = Vec::new();
        let mut outcome = MessageOutcome::default();
        for device in devices {
            if !within_budget(&mut state.message_budget, &device, now, MESSAGE_BUDGET) {
                outcome.over_budget = outcome.over_budget.saturating_add(1);
            } else if let Some(subscription) = state.subscriptions.get(&device).cloned() {
                targets.push((device, subscription));
            }
        }
        drop(state);
        outcome.queued = targets.len();
        for (device, subscription) in targets {
            // Agent text is untrusted and sits on the Lock Screen: only a device that opted in gets it.
            let shown = subscription.show_text.then(|| text.clone());
            self.deliver(device, subscription, Kind::Message, route, shown);
        }
        Ok(outcome)
    }

    pub fn test(self: &Arc<Self>, device: &str) -> Result<(), TestRefusal> {
        if !self.is_available() {
            return Err(TestRefusal::Unavailable);
        }
        let now = Instant::now();
        let mut state = self.lock();
        let Some(subscription) = state.subscriptions.get(device).cloned() else {
            return Err(TestRefusal::NotSubscribed);
        };
        let key = (device.to_owned(), Kind::Test);
        if state
            .sent
            .get(&key)
            .is_some_and(|sent| now.duration_since(*sent) < TEST_COOLDOWN)
        {
            return Err(TestRefusal::TooSoon);
        }
        state.sent.insert(key, now);
        drop(state);
        self.deliver(device.to_owned(), subscription, Kind::Test, "/", None);
        Ok(())
    }

    fn deliver(
        self: &Arc<Self>,
        device: String,
        subscription: Subscription,
        kind: Kind,
        url: &str,
        text: Option<Text>,
    ) {
        let Some(sender) = self.sender.clone() else {
            return;
        };
        let push = Arc::clone(self);
        let url = url.to_owned();
        tokio::spawn(async move {
            match sender.send(&subscription, kind, &url, text.as_ref()).await {
                Ok(status) if status.is_success() => {}
                Ok(StatusCode::NOT_FOUND | StatusCode::GONE) => {
                    push.forget_if_unchanged(&device, &subscription.endpoint);
                }
                Ok(status) => tracing::warn!(%status, "the push service refused a notification"),
                Err(error) => tracing::warn!(%error, "could not send a notification"),
            }
        });
    }

    fn save(&self, subscriptions: &HashMap<String, Subscription>) -> Result<()> {
        let temporary = self.file.with_extension("tmp");
        let mut handle = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)?;
        handle.write_all(&serde_json::to_vec_pretty(subscriptions)?)?;
        // Without it a crash right after the rename can leave an empty push.json.
        handle.sync_all()?;
        fs::rename(&temporary, &self.file)?;
        Ok(())
    }
}
