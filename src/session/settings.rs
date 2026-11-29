use std::time::Duration;

use anyhow::{Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::oneshot;
use tokio::time::timeout;

use crate::auth::random_token;

use super::Session;
use super::validate::{clean, validate_effort, validate_mode, validate_model};

const CONTROL_TIMEOUT: Duration = Duration::from_secs(10);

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

impl Session {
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
            Ok(Err(_)) => bail!("Session ended"),
            Err(_) => bail!("claude did not answer in time"),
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
            bail!("Nothing to change");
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
                bail!("claude did not apply effort {effort} to this session");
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
                bail!("claude did not apply ultracode to this session");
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
}
