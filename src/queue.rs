use std::collections::VecDeque;

use serde_json::{Value, json};

use crate::blocks;
use crate::events::{text_of, truncate};

const TASK_PREFIX: &str = "<task-notification";

// The transcript records the queue only as operations: state is rebuilt here, in file order.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    items: VecDeque<String>,
}

impl Queue {
    pub(crate) fn apply(&mut self, message: &Value) {
        // The queue dies with the process, and the file does not record that.
        let hook = message
            .pointer("/attachment/hookName")
            .and_then(Value::as_str);
        if matches!(hook, Some("SessionStart:startup" | "SessionStart:resume")) {
            self.items.clear();
            return;
        }
        if text_of(message, "type") != "queue-operation" {
            return;
        }
        let content = message.get("content").and_then(Value::as_str);
        match text_of(message, "operation") {
            "enqueue" => self.items.push_back(content.unwrap_or_default().to_owned()),
            // Human prompts leave before task notices, and dequeue does not say which one left.
            "dequeue" => {
                let at = self
                    .items
                    .iter()
                    .position(|item| !item.starts_with(TASK_PREFIX))
                    .unwrap_or_default();
                self.items.remove(at);
            }
            "remove" => {
                let at = content.map_or(Some(0), |content| {
                    self.items.iter().position(|item| item == content)
                });
                if let Some(at) = at {
                    self.items.remove(at);
                }
            }
            "popAll" => self.items.clear(),
            _ => {}
        }
    }

    pub(crate) fn visible(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|item| blocks::split(item).0)
            .filter(|shown| !shown.trim().is_empty() && !shown.starts_with('<'))
            .map(|shown| truncate(&shown))
            .collect()
    }
}

pub(crate) fn event(items: &[String]) -> Value {
    json!({ "type": "queue", "items": items })
}
