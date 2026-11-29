use serde_json::{Value, json};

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

pub(super) fn meta_from(initialize: &Value) -> Value {
    json!({
        "models": pick(initialize.get("models"), &["value", "displayName", "description"]),
        "commands": pick(initialize.get("commands"), &["name", "description"]),
        "agents": pick(initialize.get("agents"), &["name", "description"]),
    })
}
