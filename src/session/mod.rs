mod command;
mod meta;
mod settings;
mod trust;
mod validate;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::{Notify, mpsc, oneshot};

use crate::auth::random_token;
use crate::clock::now_ms;
use crate::config::Config;
use crate::events::{EventLog, normalize};
use crate::profile::{DEFAULT_ID, Profile};
use crate::status;
use crate::uploads::Image;

use command::command;
pub use meta::empty_meta;
use meta::meta_from;
pub use settings::Settings;
use trust::ensure_trusted;
use validate::{clean, validate_effort, validate_model};
pub use validate::{validate_cwd, validate_home};

const MAX_SESSIONS: usize = 8;
const INIT_ID: &str = "init";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSession {
    #[serde(default = "default_profile")]
    pub profile: String,
    pub cwd: String,
    #[serde(default)]
    plan: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub first_message: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
}

fn default_profile() -> String {
    DEFAULT_ID.to_owned()
}

type Reply = oneshot::Sender<Result<Value, String>>;

#[derive(Debug)]
struct State {
    status: &'static str,
    updated_at: u64,
    pending: HashMap<String, Value>,
    meta: Value,
    waiters: HashMap<String, Reply>,
}

#[derive(Debug)]
pub struct Session {
    id: String,
    profile: String,
    name: String,
    cwd: PathBuf,
    pid: Option<u32>,
    pub log: EventLog,
    state: Mutex<State>,
    input: mpsc::UnboundedSender<Value>,
    kill: Notify,
}

impl Session {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_status(&self, status: &'static str) {
        {
            let mut state = self.lock();
            state.status = status;
            state.updated_at = now_ms();
        }
        self.log.push(json!({ "type": "status", "status": status }));
    }

    fn write(&self, message: Value) -> Result<()> {
        if self.lock().status == status::CLOSED {
            bail!("Session ended");
        }
        self.input.send(message).context("Session ended")
    }

    pub fn send(&self, text: &str, images: &[Image]) -> Result<()> {
        let mut shown = text.to_owned();
        let content = if images.is_empty() {
            json!(text)
        } else {
            let mut blocks = Vec::new();
            for image in images {
                blocks.push(json!({ "type": "image", "source": { "type": "base64", "media_type": image.media_type, "data": image.base64()? } }));
            }
            if !text.is_empty() {
                blocks.push(json!({ "type": "text", "text": text }));
            }
            shown = format!("[images: {}]\n{text}", images.len());
            json!(blocks)
        };
        self.write(json!({ "type": "user", "message": { "role": "user", "content": content } }))?;
        self.log
            .push(json!({ "type": "user", "text": shown, "at": now_ms() }));
        self.set_status(status::BUSY);
        Ok(())
    }

    pub fn answer(
        &self,
        request_id: &str,
        allow: bool,
        answers: Option<serde_json::Map<String, Value>>,
    ) -> Result<()> {
        if let Some(answers) = &answers
            && !answers.values().all(Value::is_string)
        {
            bail!("Answers must be text");
        }
        let mut input = self
            .lock()
            .pending
            .remove(request_id)
            .context("Request already answered or unknown")?;
        // Only a question carries answers: on any other tool they would rewrite what was approved.
        if let (Some(answers), Some(fields)) = (answers, input.as_object_mut())
            && fields.contains_key("questions")
        {
            fields.insert("answers".to_owned(), Value::Object(answers));
        }
        let decision = if allow {
            json!({ "behavior": "allow", "updatedInput": input })
        } else {
            json!({ "behavior": "deny", "message": "Denied from the phone" })
        };
        self.write(json!({
            "type": "control_response",
            "response": { "subtype": "success", "request_id": request_id, "response": decision },
        }))?;
        self.log.push(
            json!({ "type": "permission_resolved", "requestId": request_id, "allow": allow }),
        );
        if self.lock().pending.is_empty() {
            self.set_status(status::BUSY);
        }
        Ok(())
    }

    pub fn meta(&self) -> Value {
        self.lock().meta.clone()
    }

    pub fn interrupt(&self) -> Result<()> {
        self.write(json!({
            "type": "control_request",
            "request_id": random_token()?,
            "request": { "subtype": "interrupt" },
        }))
    }

    // A closed session keeps its pid in the map: the OS may hand that pid to a terminal claude.
    fn is_open(&self) -> bool {
        self.lock().status != status::CLOSED
    }

    pub fn end(&self) {
        self.kill.notify_one();
    }

    pub fn summary(&self) -> Value {
        let state = self.lock();
        json!({
            "id": self.id,
            "source": "app",
            "kind": self.profile,
            "name": self.name,
            "cwd": self.cwd,
            "status": state.status,
            "pending": state.pending.len(),
            "updatedAt": state.updated_at,
        })
    }

    fn handle_line(&self, line: &str) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let kind = message
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match kind {
            "control_request" => self.ask_permission(&message),
            "control_response" => self.handle_control_response(&message),
            "control_cancel_request" => {
                if let Some(id) = message.get("request_id").and_then(Value::as_str) {
                    self.lock().pending.remove(id);
                    self.log.push(
                        json!({ "type": "permission_resolved", "requestId": id, "allow": false }),
                    );
                }
            }
            "result" => {
                self.lock().pending.clear();
                if message.get("is_error").and_then(Value::as_bool) == Some(true) {
                    let text = message
                        .get("result")
                        .and_then(Value::as_str)
                        .unwrap_or("Turn interrupted or failed");
                    self.log.push(json!({ "type": "error", "text": text }));
                }
                self.set_status(status::IDLE);
            }
            // The user's text already entered the history in send.
            _ => {
                for event in normalize(&message) {
                    if event.get("type").and_then(Value::as_str) != Some("user") {
                        self.log.push(event);
                    }
                }
            }
        }
    }

    fn handle_control_response(&self, message: &Value) {
        let Some(response) = message.get("response") else {
            return;
        };
        let Some(id) = response.get("request_id").and_then(Value::as_str) else {
            return;
        };
        let outcome = if response.get("subtype").and_then(Value::as_str) == Some("success") {
            Ok(response.get("response").cloned().unwrap_or(Value::Null))
        } else {
            Err(response
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("claude rejected the request")
                .to_owned())
        };
        if id == INIT_ID {
            if let Ok(body) = &outcome {
                self.lock().meta = meta_from(body);
            }
            return;
        }
        let waiter = self.lock().waiters.remove(id);
        if let Some(waiter) = waiter {
            // The caller may have timed out; a late reply has nowhere to go.
            let _ = waiter.send(outcome);
        }
    }

    fn ask_permission(&self, message: &Value) {
        let Some(request_id) = message.get("request_id").and_then(Value::as_str) else {
            return;
        };
        if message.pointer("/request/subtype").and_then(Value::as_str) != Some("can_use_tool") {
            return;
        }
        let input = message
            .pointer("/request/input")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let tool = message
            .pointer("/request/tool_name")
            .and_then(Value::as_str)
            .unwrap_or("?");
        // Not truncated: a cut command would hide part of what is being approved.
        let shown = serde_json::to_string_pretty(&input).unwrap_or_else(|_| input.to_string());
        let event = json!({ "type": "permission_request", "requestId": request_id, "name": tool, "args": input, "input": shown });
        self.lock().pending.insert(request_id.to_owned(), input);
        self.log.push(event);
        self.set_status(status::WAITING);
    }
}

async fn write_loop(mut stdin: ChildStdin, mut queue: mpsc::UnboundedReceiver<Value>) {
    while let Some(message) = queue.recv().await {
        let line = format!("{message}\n");
        if stdin.write_all(line.as_bytes()).await.is_err() {
            break;
        }
    }
}

async fn read_loop(session: Arc<Session>, mut child: Child, stdout: ChildStdout) {
    let mut lines = BufReader::new(stdout).lines();
    loop {
        tokio::select! {
            line = lines.next_line() => match line {
                Ok(Some(line)) => session.handle_line(&line),
                Ok(None) => break,
                Err(error) => {
                    tracing::warn!(%error, "failed to read the session");
                    break;
                }
            },
            () = session.kill.notified() => break,
        }
    }
    if let Err(error) = child.kill().await {
        tracing::warn!(%error, "failed to stop claude");
    }
    {
        let mut state = session.lock();
        state.pending.clear();
        state.waiters.clear();
    }
    session.set_status(status::CLOSED);
}

#[derive(Debug, Default)]
pub struct Sessions {
    all: Mutex<HashMap<String, Arc<Session>>>,
}

impl Sessions {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Arc<Session>>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn get(&self, id: &str) -> Option<Arc<Session>> {
        self.lock().get(id).cloned()
    }

    pub fn summaries(&self) -> Vec<Value> {
        self.lock()
            .values()
            .map(|session| session.summary())
            .collect()
    }

    pub fn observe(&self) -> Vec<(String, &'static str, u64)> {
        self.lock()
            .values()
            .map(|session| {
                (
                    session.id.clone(),
                    session.lock().status,
                    session.log.count(),
                )
            })
            .collect()
    }

    /// The id and name of the app session whose claude process has this pid.
    pub fn by_pid(&self, pid: u32) -> Option<(String, String)> {
        self.lock()
            .values()
            .find(|session| session.pid == Some(pid) && session.is_open())
            .map(|session| (session.id.clone(), session.name.clone()))
    }

    pub fn pids(&self) -> Vec<u32> {
        self.lock()
            .values()
            .filter(|session| session.is_open())
            .filter_map(|session| session.pid)
            .collect()
    }

    pub fn create(
        &self,
        config: &Config,
        profile: &Profile,
        request: &NewSession,
    ) -> Result<Arc<Session>> {
        let open = self
            .lock()
            .values()
            .filter(|session| session.lock().status != status::CLOSED)
            .count();
        if open >= MAX_SESSIONS {
            bail!("Limit of {MAX_SESSIONS} sessions opened by the app");
        }
        let model = clean(request.model.as_deref())
            .map(validate_model)
            .transpose()?;
        let effort = clean(request.effort.as_deref())
            .map(validate_effort)
            .transpose()?;
        let cwd = validate_cwd(config, &request.cwd, profile)?;
        ensure_trusted(config, profile, &cwd)?;
        let mut child = command(profile, &cwd, request.plan, model, effort)?
            .spawn()
            .context("could not start claude")?;
        let stdin = child.stdin.take().context("claude has no stdin")?;
        let stdout = child.stdout.take().context("claude has no stdout")?;
        let (input, queue) = mpsc::unbounded_channel();
        let folder = cwd
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = if request.name.trim().is_empty() {
            folder
        } else {
            request.name.trim().to_owned()
        };
        let session = Arc::new(Session {
            id: random_token()?,
            profile: profile.id.clone(),
            name,
            cwd,
            pid: child.id(),
            log: EventLog::default(),
            state: Mutex::new(State {
                status: status::IDLE,
                updated_at: now_ms(),
                pending: HashMap::new(),
                meta: empty_meta(),
                waiters: HashMap::new(),
            }),
            input,
            kill: Notify::new(),
        });
        tokio::spawn(write_loop(stdin, queue));
        tokio::spawn(read_loop(Arc::clone(&session), child, stdout));
        session.write(json!({ "type": "control_request", "request_id": INIT_ID, "request": { "subtype": "initialize" } }))?;
        if !request.first_message.trim().is_empty() {
            session.send(request.first_message.trim(), &[])?;
        }
        self.lock().insert(session.id.clone(), Arc::clone(&session));
        Ok(session)
    }
}
