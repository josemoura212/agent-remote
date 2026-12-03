use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};
use tokio::sync::broadcast;

use crate::blocks;

const MAX_TEXT: usize = 4000;
const MAX_EVENTS: usize = 1500;

pub(crate) fn truncate(text: &str) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(MAX_TEXT).collect();
    if chars.next().is_none() {
        return head;
    }
    format!("{head}\n… (truncated)")
}

pub(crate) fn text_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn content_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter(|block| text_of(block, "type") == "text")
            .map(|block| text_of(block, "text"))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn summary_of(input: Option<&Value>) -> String {
    let fields = [
        "description",
        "command",
        "file_path",
        "pattern",
        "query",
        "url",
        "prompt",
    ];
    let text = input.and_then(|input| fields.iter().find_map(|field| input.get(*field)?.as_str()));
    text.and_then(|text| text.lines().next())
        .unwrap_or_default()
        .chars()
        .take(120)
        .collect()
}

// Split before truncating: a cut could remove the closing tag of a block.
fn text_events(role: &str, text: &str) -> Vec<Value> {
    let (shown, notes) = if role == "user" {
        blocks::split(text)
    } else {
        (text.to_owned(), Vec::new())
    };
    let mut events: Vec<Value> = notes
        .into_iter()
        .map(|note| json!({ "type": "note", "text": note }))
        .collect();
    if !shown.trim().is_empty() {
        events.push(json!({ "type": role, "text": truncate(&shown) }));
    }
    events
}

fn block_event(role: &str, block: &Value) -> Option<Value> {
    match (role, text_of(block, "type")) {
        ("assistant", "tool_use") => Some(json!({
            "type": "tool_use",
            "id": text_of(block, "id"),
            "summary": summary_of(block.get("input")),
            "name": text_of(block, "name"),
            "input": truncate(&block.get("input").map(Value::to_string).unwrap_or_default()),
        })),
        ("user", "tool_result") => Some(json!({
            "type": "tool_result",
            "id": text_of(block, "tool_use_id"),
            "isError": block.get("is_error").and_then(Value::as_bool).unwrap_or_default(),
            "text": truncate(&content_text(block.get("content"))),
        })),
        _ => None,
    }
}

// A queued prompt injected mid-turn does not produce a "user" record.
fn queued_prompt(message: &Value) -> Vec<Value> {
    let Some(attachment) = message.get("attachment") else {
        return Vec::new();
    };
    let is_meta = attachment.get("isMeta").and_then(Value::as_bool) == Some(true);
    if is_meta
        || text_of(attachment, "type") != "queued_command"
        || text_of(attachment, "commandMode") != "prompt"
    {
        return Vec::new();
    }
    text_events("user", &content_text(attachment.get("prompt")))
}

pub fn normalize(message: &Value) -> Vec<Value> {
    let mut events = normalize_untimed(message);
    if let Some(at) = message.get("timestamp").filter(|at| at.is_string()) {
        for event in &mut events {
            if text_of(event, "type") == "user"
                && let Some(fields) = event.as_object_mut()
            {
                fields.insert("at".to_owned(), at.clone());
            }
        }
    }
    events
}

fn normalize_untimed(message: &Value) -> Vec<Value> {
    let flag = |key| message.get(key).and_then(Value::as_bool) == Some(true);
    let is_subagent = flag("isSidechain")
        || message
            .get("parent_tool_use_id")
            .is_some_and(|parent| !parent.is_null());
    if is_subagent || flag("isMeta") {
        return Vec::new();
    }
    let role = text_of(message, "type");
    if role == "attachment" {
        return queued_prompt(message);
    }
    if role != "assistant" && role != "user" {
        return Vec::new();
    }
    if flag("isCompactSummary") {
        return vec![
            json!({ "type": "note", "text": "Conversation summarized to free up context" }),
        ];
    }
    match message.pointer("/message/content") {
        Some(Value::String(text)) => text_events(role, text),
        Some(Value::Array(content)) => content
            .iter()
            .flat_map(|block| {
                if text_of(block, "type") == "text" {
                    text_events(role, text_of(block, "text"))
                } else {
                    block_event(role, block).into_iter().collect()
                }
            })
            .collect(),
        _ => Vec::new(),
    }
}

#[derive(Debug)]
struct Inner {
    history: VecDeque<Value>,
    live: broadcast::Sender<Value>,
    count: u64,
}

#[derive(Debug)]
pub struct EventLog {
    inner: Mutex<Inner>,
}

impl Default for EventLog {
    fn default() -> Self {
        let inner = Inner {
            history: VecDeque::new(),
            live: broadcast::Sender::new(256),
            count: 0,
        };
        Self {
            inner: Mutex::new(inner),
        }
    }
}

impl EventLog {
    // History and send share one lock: outside it a subscriber loses or repeats events.
    pub fn push(&self, event: Value) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if inner.history.len() >= MAX_EVENTS {
            inner.history.pop_front();
        }
        inner.count = inner.count.saturating_add(1);
        inner.history.push_back(event.clone());
        // With no subscriber the send fails, and the history already kept the event.
        let _ = inner.live.send(event);
    }

    // The history is capped, so its length cannot tell whether the session is still producing events.
    pub fn count(&self) -> u64 {
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .count
    }

    pub fn subscribe(&self) -> (Vec<Value>, broadcast::Receiver<Value>) {
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        (
            inner.history.iter().cloned().collect(),
            inner.live.subscribe(),
        )
    }
}
