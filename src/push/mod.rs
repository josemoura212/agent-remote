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
    Test,
}

impl Kind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Finished => "finished",
            Self::Ended => "ended",
            Self::Stuck => "stuck",
            Self::Test => "test",
        }
    }

    const fn urgency(self) -> &'static str {
        match self {
            Self::Waiting | Self::Stuck | Self::Test => "high",
            Self::Finished | Self::Ended => "normal",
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

fn read_store(file: &Path) -> Result<HashMap<String, Subscription>> {
    match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).context("push.json is corrupted"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(HashMap::new()),
        Err(error) => Err(error.into()),
    }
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

impl Sender {
    async fn send(
        &self,
        subscription: &Subscription,
        kind: Kind,
        url: &str,
        topic: &str,
    ) -> Result<StatusCode> {
        let uri = endpoint::validated(&subscription.endpoint).context("endpoint not allowed")?;
        let audience = format!("https://{}", uri.host().context("endpoint has no host")?);
        let (public, auth) = subscription.keys()?;
        let payload =
            json!({ "kind": kind.as_str(), "lang": subscription.lang.as_str(), "url": url });
        let body = ece::encrypt(payload.to_string().as_bytes(), &public, &auth)?;
        let request = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header("ttl", TTL.as_secs())
            .header(header::CONTENT_ENCODING, "aes128gcm")
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::AUTHORIZATION, self.vapid.authorization(&audience))
            .header("urgency", kind.urgency())
            .header("topic", topic)
            .body(Full::new(Bytes::from(body)))?;
        let response = tokio::time::timeout(SEND_TIMEOUT, self.client.request(request))
            .await
            .context("the push service did not answer in time")?
            .context("could not reach the push service")?;
        Ok(response.status())
    }
}

fn topic_of(session: &str, kind: Kind) -> String {
    let digest = URL_SAFE_NO_PAD.encode(Sha256::digest(format!("{session}:{}", kind.as_str())));
    digest.chars().take(TOPIC_CHARS).collect()
}

fn route_of(session: &str) -> String {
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
        };
        subscription.keys()?;
        let mut state = self.lock();
        // The page re-sends its subscription on every visit: the kinds chosen before must survive it.
        let muted = state
            .subscriptions
            .get(device)
            .map(|current| current.muted.clone())
            .unwrap_or_default();
        state.subscriptions.insert(
            device.to_owned(),
            Subscription {
                muted,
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
        let mut state = self.lock();
        let Some(subscription) = state.subscriptions.get_mut(device) else {
            bail!("This device is not subscribed");
        };
        let mut kinds: Vec<Kind> = Vec::new();
        for kind in muted {
            if *kind != Kind::Test && !kinds.contains(kind) {
                kinds.push(*kind);
            }
        }
        subscription.muted = kinds;
        self.save(&state.subscriptions)
    }

    pub fn unsubscribe(&self, device: &str) -> Result<()> {
        let mut state = self.lock();
        state.budget.remove(device);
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
        state.sent.insert(key, now);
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
            if !Self::within_budget(&mut state, &device, now) {
                continue;
            }
            if let Some(subscription) = state.subscriptions.get(&device).cloned() {
                targets.push((device, subscription));
            }
        }
        drop(state);
        for (device, subscription) in targets {
            self.deliver(device, subscription, kind, session);
        }
    }

    fn within_budget(state: &mut State, device: &str, now: Instant) -> bool {
        let sent = state.budget.entry(device.to_owned()).or_default();
        while sent
            .front()
            .is_some_and(|first| now.duration_since(*first) >= HOUR)
        {
            sent.pop_front();
        }
        if sent.len() >= HOUR_BUDGET {
            return false;
        }
        sent.push_back(now);
        true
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
        self.deliver(device.to_owned(), subscription, Kind::Test, "");
        Ok(())
    }

    fn deliver(
        self: &Arc<Self>,
        device: String,
        subscription: Subscription,
        kind: Kind,
        session: &str,
    ) {
        let Some(sender) = self.sender.clone() else {
            return;
        };
        let push = Arc::clone(self);
        let url = route_of(session);
        let topic = topic_of(session, kind);
        tokio::spawn(async move {
            match sender.send(&subscription, kind, &url, &topic).await {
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
        fs::rename(&temporary, &self.file)?;
        Ok(())
    }
}
