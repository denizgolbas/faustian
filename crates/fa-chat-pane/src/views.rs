//! Where each chat's page was when it went (v2's `view`): the item at the top of the log and
//! how far it is scrolled past, whether it was at the end, the boxes opened (thoughts, steps,
//! a subagent's). The app makes a chat's page again each time the chat is shown, so the page
//! sends it as it scrolls (`chat.view`) and the pane keeps it here; the next page of the chat
//! gets it in its first full update and is put back where the user left it.
//!
//! Kept in memory only (never on disk), for the app's life: one handle shared by every pane
//! ([`Views::default`] once, then clones). A chat closed or deleted loses its view
//! ([`Views::only`], from the hub's list); at most [`MAX_CHATS`] are kept even so, the one seen
//! longest ago going first.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

/// At most this many chats' views are kept.
pub const MAX_CHATS: usize = 200;

/// At most this many opened boxes are kept for a chat.
pub const MAX_OPENED: usize = 500;

/// The longest id (an item's, or a step's `step:<id>`) taken.
const MAX_ID: usize = 160;

/// The views of the app's chats, newest last.
#[derive(Debug, Clone, Default)]
pub struct Views(Arc<Mutex<VecDeque<(String, Value)>>>);

impl Views {
    /// Keeps `view` (the page's `chat.view` body) as `chat`'s, only what the page reads back:
    /// `anchor`, `offset`, `atBottom`, `scrollTop`, `opened`, `sub`. One with no anchor and not
    /// at the end is still kept (a page scrolled by its pixels).
    pub fn keep(&self, chat: &str, view: &Value) {
        let mut v = Map::new();
        let id = |x: &Value| {
            x.as_str()
                .filter(|s| !s.is_empty() && s.len() <= MAX_ID)
                .map(|s| Value::String(s.to_string()))
        };
        if let Some(a) = id(&view["anchor"]) {
            v.insert("anchor".into(), a);
        }
        let num = |x: &Value| x.as_f64().filter(|n| n.is_finite()).map(|n| json!(n));
        if let Some(o) = num(&view["offset"]) {
            v.insert("offset".into(), o);
        }
        if let Some(t) = num(&view["scrollTop"]) {
            v.insert("scrollTop".into(), t);
        }
        v.insert("atBottom".into(), json!(view["atBottom"] == true));
        let opened: Vec<Value> = view["opened"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(id)
            .take(MAX_OPENED)
            .collect();
        v.insert("opened".into(), Value::Array(opened));
        if let Some(s) = id(&view["sub"]) {
            v.insert("sub".into(), s);
        }
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|(c, _)| c != chat);
        all.push_back((chat.to_string(), Value::Object(v)));
        while all.len() > MAX_CHATS {
            all.pop_front();
        }
    }

    /// Keeps only the views of the chats in `open` (the hub's list of open chats): a chat
    /// closed or deleted loses its view, so they are as many as the open chats at most.
    pub fn only(&self, open: &[&str]) {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|(c, _)| open.contains(&c.as_str()));
    }

    /// How many chats' views are kept.
    pub fn len(&self) -> usize {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Whether none is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `chat`'s kept view, if its page sent one.
    pub fn get(&self, chat: &str) -> Option<Value> {
        let all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.iter().find(|(c, _)| c == chat).map(|(_, v)| v.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_keeps_what_the_page_reads_back_and_the_oldest_chat_goes_first() {
        let views = Views::default();
        let other = views.clone();
        views.keep(
            "hub:1",
            &json!({"anchor": "id-3", "offset": -12.5, "atBottom": false, "scrollTop": 400,
                "opened": ["id-1", "step:id-2", 7, ""], "draft": "not this", "first": 0}),
        );
        assert_eq!(
            other.get("hub:1"),
            Some(
                json!({"anchor": "id-3", "offset": -12.5, "scrollTop": 400.0,
                "atBottom": false, "opened": ["id-1", "step:id-2"]})
            )
        );
        views.keep("hub:1", &json!({"atBottom": true}));
        assert_eq!(
            views.get("hub:1"),
            Some(json!({"atBottom": true, "opened": []}))
        );
        assert_eq!(views.get("hub:2"), None);
        for n in 0..MAX_CHATS {
            views.keep(&format!("hub:{}", n + 2), &json!({}));
        }
        assert_eq!(views.get("hub:1"), None, "the oldest went");
        assert!(views.get("hub:2").is_some());
        // Only the open chats': N closed, none of theirs is left.
        views.only(&["hub:7", "hub:9", "hub:nope"]);
        assert_eq!(views.len(), 2);
        assert!(views.get("hub:7").is_some() && views.get("hub:9").is_some());
        views.only(&[]);
        assert!(views.is_empty());
    }
}
