//! A subagent as a chat item (`kind: "subagent"`, the schema's `SubagentItem`), as v2 keeps it
//! (session.js): one item per subagent session (`subId`), made on first sight and changed in
//! place by the agent's `subagent_update`s (`title`, `agentType`, `state`, `stopReason`), the
//! `session_message`s between the agent and the subagent (`prompt`, the task handed to it;
//! `report`, what it sent back) and its own tool calls, kept in its `tools` (each a tool item
//! with its own `id` and `time`).

use crate::chats::{new_id, now_ms};
use crate::tools;
use serde_json::{Map, Value, json};

/// A new subagent item's fields.
pub fn fresh(sub_id: &str) -> Map<String, Value> {
    let item = json!({
        "kind": "subagent", "subId": sub_id, "title": "", "agentType": "", "state": "running",
        "prompt": "", "report": "", "tools": [],
    });
    item.as_object().cloned().unwrap_or_default()
}

/// Merges a `subagent_update` into `item`: only the fields it carries change.
pub fn merge(item: &mut Map<String, Value>, u: &Value) {
    if let Some(t) = u["title"].as_str() {
        item.insert("title".into(), json!(t));
    }
    if let Some(d) = u["description"].as_str() {
        item.insert("agentType".into(), json!(d));
    }
    if let Some(s) = u["state"]["state"].as_str() {
        item.insert("state".into(), json!(s));
        match u["state"]["stopReason"].as_str() {
            Some(r) => item.insert("stopReason".into(), json!(r)),
            None => item.remove("stopReason"),
        };
    }
}

/// A `session_message`'s text: its text parts, one per line.
pub fn message_text(u: &Value) -> String {
    let parts: Vec<&str> = u["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["text"].as_str())
        .collect();
    parts.join("\n").trim().to_string()
}

/// Merges one of the subagent's tool calls (`tool_call` or `tool_call_update`) into its `tools`:
/// the one with this `toolCallId`, or a new one.
pub fn merge_tool(item: &mut Map<String, Value>, tool_id: &str, u: &Value) {
    let list = item
        .entry("tools")
        .or_insert_with(|| json!([]))
        .as_array_mut();
    let Some(list) = list else {
        return;
    };
    let at = list.iter().position(|t| t["toolId"] == tool_id);
    let at = at.unwrap_or_else(|| {
        let mut tool = tools::fresh(tool_id);
        tool.insert("id".into(), json!(new_id()));
        tool.insert("time".into(), json!(now_ms()));
        list.push(Value::Object(tool));
        list.len() - 1
    });
    if let Some(Value::Object(tool)) = list.get_mut(at) {
        tools::merge(tool, u);
    }
}

/// Whether the subagent still runs.
pub fn running(item: &Value) -> bool {
    item["kind"] == "subagent" && item["state"] == "running"
}

/// A subagent whose agent's process ended: failed, stopped by "exited".
pub fn end(item: &mut Map<String, Value>) {
    item.insert("state".into(), json!("failed"));
    item.insert("stopReason".into(), json!("exited"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_changes_only_what_it_carries() {
        let mut s = fresh("sub-1");
        merge(
            &mut s,
            &json!({"title": "Look around", "description": "Explore", "state": {"state": "running"}}),
        );
        assert_eq!(s["title"], "Look around");
        assert_eq!(s["agentType"], "Explore");
        merge(
            &mut s,
            &json!({"state": {"state": "completed", "stopReason": "end_turn"}}),
        );
        assert_eq!(s["title"], "Look around", "kept");
        assert_eq!(s["state"], "completed");
        assert_eq!(s["stopReason"], "end_turn");
        merge(&mut s, &json!({"state": {"state": "running"}}));
        assert!(
            s.get("stopReason").is_none(),
            "a running one has no stop reason"
        );
    }

    #[test]
    fn a_message_is_its_text_parts() {
        let u = json!({"content": [{"type": "text", "text": "one"}, {"type": "image"},
            {"type": "text", "text": "two\n"}]});
        assert_eq!(message_text(&u), "one\ntwo");
        assert_eq!(message_text(&json!({})), "");
    }

    #[test]
    fn its_tool_calls_are_merged_into_its_tools() {
        let mut s = fresh("sub-1");
        merge_tool(
            &mut s,
            "t1",
            &json!({"title": "Read", "status": "pending", "kind": "read"}),
        );
        merge_tool(&mut s, "t1", &json!({"status": "completed"}));
        merge_tool(&mut s, "t2", &json!({"title": "Grep"}));
        let list = s["tools"].as_array().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0]["toolId"], "t1");
        assert_eq!(list[0]["status"], "completed");
        assert_eq!(list[0]["title"], "Read");
        assert!(list[0]["id"].is_string() && list[0]["time"].is_u64());
        assert_ne!(list[0]["id"], list[1]["id"]);
    }

    #[test]
    fn an_ended_agent_fails_its_running_subagents() {
        let mut s = fresh("sub-1");
        assert!(running(&Value::Object(s.clone())));
        end(&mut s);
        assert!(!running(&Value::Object(s.clone())));
        assert_eq!(s["stopReason"], "exited");
    }
}
