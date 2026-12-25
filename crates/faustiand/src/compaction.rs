//! A compaction of the agent's context as a chat item (`kind: "compaction"`, the schema's
//! `CompactionItem`), as v2 keeps it (session.js): one item per `compactionId`, changed in place
//! by each `compaction_update` (its `status`: in progress, then done, failed or cancelled; the
//! `summary` the agent made; an `error`).

use serde_json::{Map, Value, json};

/// A new compaction item's fields.
pub fn fresh(id: &str) -> Map<String, Value> {
    let item = json!({
        "kind": "compaction", "compactionId": id, "status": "in_progress", "summary": "",
        "error": "",
    });
    item.as_object().cloned().unwrap_or_default()
}

/// Merges a `compaction_update` into `item`: only the fields it carries change. The summary
/// comes as content blocks; their text, one per line.
pub fn merge(item: &mut Map<String, Value>, u: &Value) {
    if let Some(s) = u["status"].as_str() {
        item.insert("status".into(), json!(s));
    }
    if let Some(parts) = u["summary"].as_array() {
        let text: Vec<&str> = parts.iter().filter_map(|p| p["text"].as_str()).collect();
        item.insert("summary".into(), json!(text.join("\n").trim()));
    }
    if let Some(e) = u["error"].as_str() {
        item.insert("error".into(), json!(e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_changes_only_what_it_carries() {
        let mut c = fresh("c1");
        merge(&mut c, &json!({"status": "in_progress"}));
        assert_eq!(c["summary"], "");
        merge(
            &mut c,
            &json!({"status": "completed", "summary": [{"type": "text", "text": "One"},
                {"type": "image"}, {"type": "text", "text": "two\n"}]}),
        );
        assert_eq!(c["status"], "completed");
        assert_eq!(c["summary"], "One\ntwo");
        assert_eq!(c["error"], "");
        merge(&mut c, &json!({"status": "failed", "error": "too long"}));
        assert_eq!(c["summary"], "One\ntwo", "kept");
        assert_eq!(c["error"], "too long");
    }
}
