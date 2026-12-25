//! What the chat page was sent (`fa_chat_pane`'s `chat.update` envelopes, posted by
//! `fa_chat_live::run`): the chat's state and its items as the page holds them. The checks that
//! run without a person (`--chat-check`, `--smoke-chat`, `--smoke-reopen`) read the answer and
//! the open permission questions from here, so they see exactly what the page was given.

use s1_bridge::envelope::Envelope;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Default)]
pub struct Seen {
    /// `meta.state` of the last update (`idle` once a turn is over).
    pub state: String,
    /// Full updates so far (the first one: the page has the chat).
    pub full: usize,
    order: Vec<String>,
    items: HashMap<String, Value>,
}

impl Seen {
    /// Takes one envelope posted to the chat page; anything but `chat.update` is left alone.
    pub fn on_post(&mut self, env: &Envelope) {
        if env.t != "chat.update" {
            return;
        }
        let Some(b) = env.b.as_ref() else { return };
        if let Some(state) = b["meta"]["state"].as_str() {
            self.state = state.to_string();
        }
        if let Some(order) = b["order"].as_array() {
            self.order = order
                .iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect();
        }
        for item in b["items"].as_array().into_iter().flatten() {
            if let Some(id) = item["id"].as_str() {
                self.items.insert(id.to_string(), item.clone());
            }
        }
        if b["full"] == true {
            self.full += 1;
        }
    }

    /// The last agent answer's text, if it has any.
    pub fn answer(&self) -> Option<&str> {
        self.order
            .iter()
            .rev()
            .filter_map(|id| self.items.get(id))
            .find(|i| i["kind"] == "agent")
            .and_then(|i| i["text"].as_str())
            .filter(|t| !t.is_empty())
    }

    /// Whether a permission question waits for an answer.
    pub fn permission_open(&self) -> bool {
        self.order
            .iter()
            .filter_map(|id| self.items.get(id))
            .any(|i| i["kind"] == "permission" && i["state"] == "open")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn update(b: Value) -> Envelope {
        Envelope::event("chat.update", Some(b))
    }

    #[test]
    fn it_follows_the_updates_the_page_gets() {
        let mut s = Seen::default();
        assert_eq!((s.answer(), s.permission_open(), s.full), (None, false, 0));
        s.on_post(&update(
            json!({"meta": {"state": "idle"}, "order": [], "items": [], "full": true}),
        ));
        assert_eq!((s.state.as_str(), s.full), ("idle", 1));
        s.on_post(&update(
            json!({"meta": {"state": "running"}, "order": ["u1", "a1"], "items": [
            {"id": "u1", "kind": "user", "text": "hi"},
            {"id": "a1", "kind": "agent", "text": "ec"}], "full": false}),
        ));
        assert_eq!((s.state.as_str(), s.answer()), ("running", Some("ec")));
        s.on_post(&update(
            json!({"meta": {"state": "permission"}, "order": ["u1", "a1", "p1"], "items": [
            {"id": "p1", "kind": "permission", "state": "open"}], "full": false}),
        ));
        assert!(s.permission_open());
        s.on_post(&update(
            json!({"meta": {"state": "idle"}, "order": ["u1", "a1", "p1"], "items": [
            {"id": "p1", "kind": "permission", "state": "decided"},
            {"id": "a1", "kind": "agent", "text": "echo: hi"}], "full": false}),
        ));
        assert!(!s.permission_open());
        assert_eq!((s.state.as_str(), s.answer()), ("idle", Some("echo: hi")));
        // Other envelopes are not updates.
        s.on_post(&Envelope::event(
            "chat.focus",
            Some(json!({"meta": {"state": "running"}})),
        ));
        assert_eq!(s.state, "idle");
    }
}
