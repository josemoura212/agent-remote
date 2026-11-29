mod command;
mod trust;
mod validate;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::timeout;

use crate::auth::random_token;
use crate::config::Config;
use crate::events::{EventLog, normalize, now_ms};
use crate::profile::{DEFAULT_ID, Profile};
use crate::uploads::Image;

use command::command;
use trust::ensure_trusted;
use validate::{clean, validate_effort, validate_mode, validate_model};
pub use validate::{validate_cwd, validate_home};

const MAX_SESSIONS: usize = 8;
const INIT_ID: &str = "init";
const CONTROL_TIMEOUT: Duration = Duration::from_secs(10);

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

#[derive(Debug, Deserialize)]
pub struct Settings {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    effort: Option<String>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    ultracode: Option<bool>,
}

type Reply = oneshot::Sender<Result<Value, String>>;

#[derive(Debug)]
struct State {
    status: &'static str,
    updated_at: u64,
    pending: HashMap<String, Value>,
    claude_id: String,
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
        if self.lock().status == "closed" {
            bail!("Sessão encerrada");
        }
        self.input.send(message).context("Sessão encerrada")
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
            shown = format!("[imagens: {}]\n{text}", images.len());
            json!(blocks)
        };
        self.write(json!({ "type": "user", "message": { "role": "user", "content": content } }))?;
        self.log.push(json!({ "type": "user", "text": shown }));
        self.set_status("busy");
        Ok(())
    }

    pub fn answer(&self, request_id: &str, allow: bool) -> Result<()> {
        let input = self
            .lock()
            .pending
            .remove(request_id)
            .context("Pedido já respondido ou inexistente")?;
        let decision = if allow {
            json!({ "behavior": "allow", "updatedInput": input })
        } else {
            json!({ "behavior": "deny", "message": "Negado pelo celular" })
        };
        self.write(json!({
            "type": "control_response",
            "response": { "subtype": "success", "request_id": request_id, "response": decision },
        }))?;
        self.log.push(
            json!({ "type": "permission_resolved", "requestId": request_id, "allow": allow }),
        );
        if self.lock().pending.is_empty() {
            self.set_status("busy");
        }
        Ok(())
    }

    pub fn meta(&self) -> Value {
        self.lock().meta.clone()
    }

    async fn control(&self, request: Value) -> Result<Value> {
        let id = random_token()?;
        let (reply, answer) = oneshot::channel();
        self.lock().waiters.insert(id.clone(), reply);
        let sent =
            self.write(json!({ "type": "control_request", "request_id": id, "request": request }));
        if let Err(error) = sent {
            self.lock().waiters.remove(&id);
            return Err(error);
        }
        let outcome = timeout(CONTROL_TIMEOUT, answer).await;
        self.lock().waiters.remove(&id);
        match outcome {
            Ok(Ok(Ok(body))) => Ok(body),
            Ok(Ok(Err(message))) => bail!(message),
            Ok(Err(_)) => bail!("Sessão encerrada"),
            Err(_) => bail!("O claude não respondeu a tempo"),
        }
    }

    // Only this field leaves: the rest of get_settings carries the user's environment, with secrets.
    pub async fn current_settings(&self) -> Result<Value> {
        let current = self.control(json!({ "subtype": "get_settings" })).await?;
        Ok(json!({ "ultracode": current.pointer("/applied/ultracode").and_then(Value::as_bool) }))
    }

    pub async fn apply_settings(&self, settings: &Settings) -> Result<Value> {
        let model = clean(settings.model.as_deref())
            .map(validate_model)
            .transpose()?;
        let effort = clean(settings.effort.as_deref())
            .map(validate_effort)
            .transpose()?;
        let mode = clean(settings.mode.as_deref())
            .map(validate_mode)
            .transpose()?;
        if model.is_none() && effort.is_none() && mode.is_none() && settings.ultracode.is_none() {
            bail!("Nada para alterar");
        }
        let mut applied = serde_json::Map::new();
        if let Some(model) = model {
            let body = self
                .control(json!({ "subtype": "set_model", "model": model }))
                .await?;
            applied.insert(
                "model".to_owned(),
                body.get("model").cloned().unwrap_or_else(|| json!(model)),
            );
        }
        if let Some(effort) = effort {
            self.control(
                json!({ "subtype": "apply_flag_settings", "settings": { "effortLevel": effort } }),
            )
            .await?;
            // claude reports success even when it ignores the value: only reading it back proves it applied.
            let current = self.control(json!({ "subtype": "get_settings" })).await?;
            if current.pointer("/applied/effort").and_then(Value::as_str) != Some(effort) {
                bail!("O claude não aplicou o esforço {effort} nesta sessão");
            }
            applied.insert("effort".to_owned(), json!(effort));
        }
        // After effort, which is the order claude itself uses.
        if let Some(ultracode) = settings.ultracode {
            self.control(
                json!({ "subtype": "apply_flag_settings", "settings": { "ultracode": ultracode } }),
            )
            .await?;
            let current = self.control(json!({ "subtype": "get_settings" })).await?;
            if current
                .pointer("/applied/ultracode")
                .and_then(Value::as_bool)
                != Some(ultracode)
            {
                bail!("O claude não aplicou o ultracode nesta sessão");
            }
            applied.insert("ultracode".to_owned(), json!(ultracode));
        }
        if let Some(mode) = mode {
            let body = self
                .control(json!({ "subtype": "set_permission_mode", "mode": mode }))
                .await?;
            applied.insert(
                "mode".to_owned(),
                body.get("mode").cloned().unwrap_or_else(|| json!(mode)),
            );
        }
        Ok(Value::Object(applied))
    }

    pub fn interrupt(&self) -> Result<()> {
        self.write(json!({
            "type": "control_request",
            "request_id": random_token()?,
            "request": { "subtype": "interrupt" },
        }))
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
            "system" => {
                if let Some(id) = message.get("session_id").and_then(Value::as_str) {
                    id.clone_into(&mut self.lock().claude_id);
                }
            }
            "result" => {
                self.lock().pending.clear();
                if message.get("is_error").and_then(Value::as_bool) == Some(true) {
                    let text = message
                        .get("result")
                        .and_then(Value::as_str)
                        .unwrap_or("Turno interrompido ou com erro");
                    self.log.push(json!({ "type": "error", "text": text }));
                }
                self.set_status("idle");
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
                .unwrap_or("O claude recusou o pedido")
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
        self.set_status("waiting");
    }
}

pub fn empty_meta() -> Value {
    json!({ "models": [], "commands": [], "agents": [] })
}

fn pick(list: Option<&Value>, fields: &[&str]) -> Vec<Value> {
    let Some(items) = list.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .map(|item| {
            let picked: serde_json::Map<String, Value> = fields
                .iter()
                .filter_map(|field| Some(((*field).to_owned(), item.get(*field)?.clone())))
                .collect();
            Value::Object(picked)
        })
        .collect()
}

fn meta_from(initialize: &Value) -> Value {
    json!({
        "models": pick(initialize.get("models"), &["value", "displayName", "description"]),
        "commands": pick(initialize.get("commands"), &["name", "description"]),
        "agents": pick(initialize.get("agents"), &["name", "description"]),
    })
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
                    tracing::warn!(%error, "falha ao ler a sessão");
                    break;
                }
            },
            () = session.kill.notified() => break,
        }
    }
    if let Err(error) = child.kill().await {
        tracing::warn!(%error, "falha ao encerrar o claude");
    }
    {
        let mut state = session.lock();
        state.pending.clear();
        state.waiters.clear();
    }
    session.set_status("closed");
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

    pub fn pids(&self) -> Vec<u32> {
        self.lock()
            .values()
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
            .filter(|session| session.lock().status != "closed")
            .count();
        if open >= MAX_SESSIONS {
            bail!("Limite de {MAX_SESSIONS} sessões abertas pelo app");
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
            .context("não consegui abrir o claude")?;
        let stdin = child.stdin.take().context("claude sem stdin")?;
        let stdout = child.stdout.take().context("claude sem stdout")?;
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
                status: "idle",
                updated_at: now_ms(),
                pending: HashMap::new(),
                claude_id: String::new(),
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
