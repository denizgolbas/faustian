//! The items a pane holds: a `ChatPage` from `chat.subscribe`, kept in step by `chat.delta`.
//!
//! Items are keyed by `n` (their place in the chat, never reused within an epoch); v2's page
//! keys them by `id`. Text at an offset other than the field's length (or for an item the pane
//! should hold and does not) makes the pane fetch that item again (`chat.page {around: n}`);
//! another epoch or a `reset` makes it subscribe again.

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Applied {
    /// `ids`: these items changed or are new; `meta` may have changed too. `refetch`: these
    /// items (by `n`) are out of step; fetch them again and [`ChatModel::refresh`] them.
    Changed { ids: Vec<String>, refetch: Vec<u64> },
    /// What the pane holds no longer matches the chat: subscribe again.
    Resubscribe(String),
}

#[derive(Debug, Clone)]
pub struct ChatModel {
    pub chat: String,
    pub epoch: u64,
    pub total: u64,
    pub meta: Value,
    /// `chat.page {before}` for the items above, while there are any.
    pub next_before: Option<u64>,
    items: BTreeMap<u64, Value>,
}

fn u(v: &Value, k: &str) -> Option<u64> {
    v.get(k).and_then(Value::as_u64)
}

/// The id `order` gives an item not held: never a hub id (those are UUIDs).
pub fn placeholder(n: u64) -> String {
    format!("n:{n}")
}

fn utf16_len(s: &str) -> u64 {
    s.encode_utf16().count() as u64
}

impl ChatModel {
    /// From `chat.subscribe`'s (or `chat.page`'s) `ChatPage`.
    pub fn from_page(page: &Value) -> Result<Self, String> {
        let chat = page["chat"]
            .as_str()
            .ok_or("ChatPage without chat")?
            .to_string();
        let mut m = Self {
            chat,
            epoch: u(page, "epoch").ok_or("ChatPage without epoch")?,
            total: u(page, "total").unwrap_or(0),
            meta: page
                .get("meta")
                .cloned()
                .unwrap_or(Value::Object(Default::default())),
            next_before: u(page, "nextBefore"),
            items: BTreeMap::new(),
        };
        m.take_items(page)?;
        Ok(m)
    }

    fn take_items(&mut self, page: &Value) -> Result<Vec<String>, String> {
        let mut ids = Vec::new();
        for item in page["items"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            let n = u(item, "n").ok_or("an item without n")?;
            if let Some(id) = item["id"].as_str() {
                ids.push(id.to_string());
            }
            self.items.insert(n, item.clone());
        }
        Ok(ids)
    }

    /// Items above the ones held (`chat.page {before}`'s answer). Returns their ids.
    pub fn prepend(&mut self, page: &Value) -> Result<Vec<String>, String> {
        if u(page, "epoch") != Some(self.epoch) {
            return Err("chat.page from another epoch".into());
        }
        self.next_before = u(page, "nextBefore");
        self.take_items(page)
    }

    /// Items fetched again (`chat.page {around}`'s answer). Returns their ids.
    pub fn refresh(&mut self, page: &Value) -> Result<Vec<String>, String> {
        if u(page, "epoch") != Some(self.epoch) {
            return Err("chat.page from another epoch".into());
        }
        self.take_items(page)
    }

    /// Whether item `n` is where the pane holds items (not above the lowest one held).
    fn in_window(&self, n: u64) -> bool {
        self.items
            .first_key_value()
            .is_none_or(|(&low, _)| n >= low)
    }

    /// One `chat.delta` event's body.
    pub fn apply(&mut self, delta: &Value) -> Applied {
        if delta["chat"].as_str() != Some(self.chat.as_str()) {
            return Applied::Changed {
                ids: vec![],
                refetch: vec![],
            };
        }
        if u(delta, "epoch") != Some(self.epoch) {
            return Applied::Resubscribe("another epoch".into());
        }
        if let Some(total) = u(delta, "total") {
            self.total = total;
        }
        if let Some(meta) = delta.get("meta") {
            self.meta = meta.clone();
        }
        let mut changed = Vec::new();
        let mut refetch = Vec::new();
        for op in delta["ops"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            match op["op"].as_str() {
                Some("upsert") => {
                    let item = &op["item"];
                    let Some(n) = u(item, "n") else {
                        return Applied::Resubscribe("upsert without n".into());
                    };
                    // An older revision than the one held is late: keep ours.
                    let older = self
                        .items
                        .get(&n)
                        .is_some_and(|had| u(had, "rev") > u(item, "rev"));
                    if !older {
                        self.items.insert(n, item.clone());
                        if let Some(id) = item["id"].as_str() {
                            changed.push(id.to_string());
                        }
                    }
                }
                Some("text") => {
                    let (Some(n), Some(field), Some(at), Some(add)) = (
                        u(op, "n"),
                        op["field"].as_str(),
                        u(op, "at"),
                        op["add"].as_str(),
                    ) else {
                        return Applied::Resubscribe("bad text op".into());
                    };
                    let in_window = self.in_window(n);
                    let Some(item) = self.items.get_mut(&n) else {
                        if in_window {
                            refetch.push(n);
                        }
                        continue;
                    };
                    let had = item[field].as_str().unwrap_or("");
                    if utf16_len(had) != at {
                        refetch.push(n);
                        continue;
                    }
                    item[field] = Value::String(format!("{had}{add}"));
                    if let Some(id) = item["id"].as_str() {
                        changed.push(id.to_string());
                    }
                }
                Some("nested") => {
                    let Some(n) = u(op, "n") else {
                        return Applied::Resubscribe("nested without n".into());
                    };
                    let in_window = self.in_window(n);
                    let Some(item) = self.items.get_mut(&n) else {
                        if in_window {
                            refetch.push(n);
                        }
                        continue;
                    };
                    let tool = op["tool"].clone();
                    let list = item
                        .as_object_mut()
                        .map(|o| o.entry("nested").or_insert_with(|| Value::Array(vec![])));
                    if let Some(Value::Array(list)) = list {
                        let id = tool.get("toolId").cloned();
                        match list
                            .iter_mut()
                            .find(|t| id.is_some() && t.get("toolId") == id.as_ref())
                        {
                            Some(t) => *t = tool,
                            None => list.push(tool),
                        }
                    }
                    if let Some(id) = item["id"].as_str() {
                        changed.push(id.to_string());
                    }
                }
                Some("reset") => {
                    return Applied::Resubscribe(op["reason"].as_str().unwrap_or("reset").into());
                }
                _ => {}
            }
        }
        changed.dedup();
        refetch.dedup();
        Applied::Changed {
            ids: changed,
            refetch,
        }
    }

    /// v2's `order`: one id per item in the chat, oldest first. Items not held yet are
    /// [`placeholder`]s, so v2's page sees there is more above and asks for it
    /// (`chat.fetchEarlier`) when scrolled up. Without `nextBefore` nothing is above the
    /// lowest item held.
    pub fn order(&self) -> Vec<String> {
        let Some((&low, _)) = self.items.first_key_value() else {
            return vec![];
        };
        let high = self.items.last_key_value().map_or(0, |(n, _)| *n);
        let start = if self.next_before.is_some() { 0 } else { low };
        let end = self.total.max(high + 1);
        (start..end)
            .map(
                |n| match self.items.get(&n).and_then(|i| i["id"].as_str()) {
                    Some(id) => id.to_string(),
                    None => placeholder(n),
                },
            )
            .collect()
    }

    /// How many items above the lowest one held the page has placeholders for.
    pub fn above(&self) -> u64 {
        match (self.next_before, self.items.first_key_value()) {
            (Some(_), Some((&low, _))) => low,
            _ => 0,
        }
    }

    pub fn items(&self) -> impl Iterator<Item = &Value> {
        self.items.values()
    }

    pub fn by_id(&self, id: &str) -> Option<&Value> {
        self.items.values().find(|i| i["id"] == id)
    }

    pub fn n_of(&self, id: &str) -> Option<u64> {
        self.items
            .iter()
            .find(|(_, i)| i["id"] == id)
            .map(|(n, _)| *n)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}
