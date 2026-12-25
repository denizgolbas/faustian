//! The chats the hub runs: each one's transcript (items in `schema/chat-items.json` shape), its
//! delta ring for resumes, and its subscribers. A change is one `chat.delta` (`schema/hub/
//! events.json`) sent to every subscriber in the chat lane, so a page and its deltas keep order.

use faustian_hub_wire::{Conn, Lane};
use faustian_proto::{Event, Msg};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Deltas kept per chat for `chat.subscribe {since}`.
pub const RING: usize = 2000;
/// Items in a first page when `tail` is not given.
pub const TAIL: usize = 50;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// A UUID-shaped id, unique within this process (time, process id, counter).
pub fn new_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let p = std::process::id() as u64;
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (t >> 32) as u32,
        (t >> 16) as u16,
        (t & 0xfff) as u16,
        (p & 0xfff) as u16,
        n & 0xffff_ffff_ffff
    )
}

/// UTF-16 length (what `DeltaText.at` counts).
pub fn utf16_len(s: &str) -> u64 {
    s.encode_utf16().count() as u64
}

pub struct Sub {
    pub conn: Conn,
    pub id: String,
}

pub struct Chat {
    pub key: String,
    pub nickname: String,
    pub account: String,
    pub folder: String,
    pub state: String,
    pub epoch: u64,
    pub items: Vec<Value>,
    pub seq: u64,
    pub ring: VecDeque<(u64, Map<String, Value>)>,
    pub subs: Vec<Sub>,
    /// `n` of the agent item that is being written, if any.
    pub open_agent: Option<usize>,
    pub open_thought: Option<usize>,
    pub last_activity: u64,
}

impl Chat {
    pub fn new(key: String, nickname: String, account: String, folder: String, epoch: u64) -> Self {
        Chat {
            key,
            nickname,
            account,
            folder,
            state: "starting".into(),
            epoch,
            items: Vec::new(),
            seq: 0,
            ring: VecDeque::new(),
            subs: Vec::new(),
            open_agent: None,
            open_thought: None,
            last_activity: now_ms(),
        }
    }

    pub fn meta(&self) -> Value {
        json!({
            "nickname": self.nickname,
            "state": self.state,
            "cwd": self.folder,
            "account": self.account,
        })
    }

    pub fn summary(&self) -> Value {
        json!({
            "key": self.key,
            "window": "hub",
            "nickname": self.nickname,
            "tool": "claude",
            "toolName": "Claude Code",
            "account": self.account,
            "folder": self.folder,
            "state": self.state,
            "lastActivity": self.last_activity,
        })
    }

    /// The last `tail` items as a page (`ChatPage`).
    pub fn page(&self, tail: usize, sub: Option<&str>, reset: bool) -> Value {
        let total = self.items.len();
        let first = total.saturating_sub(tail);
        let mut p = json!({
            "chat": self.key,
            "epoch": self.epoch,
            "seq": self.seq,
            "total": total,
            "first": first,
            "items": self.items[first..].to_vec(),
            "meta": self.meta(),
            "form": "light",
        });
        if first > 0 {
            p["nextBefore"] = json!(first);
        }
        if let Some(s) = sub {
            p["sub"] = json!(s);
        }
        if reset {
            p["reset"] = json!(true);
        }
        p
    }

    /// The deltas after `seq`, when the ring still has all of them.
    pub fn since(&self, epoch: u64, seq: u64) -> Option<Vec<(u64, Map<String, Value>)>> {
        if epoch != self.epoch || seq > self.seq {
            return None;
        }
        let first_kept = self.ring.front().map_or(self.seq + 1, |(n, _)| *n);
        if seq + 1 < first_kept {
            return None;
        }
        Some(
            self.ring
                .iter()
                .filter(|(n, _)| *n > seq)
                .cloned()
                .collect(),
        )
    }

    fn emit(&mut self, ops: Vec<Value>, with_meta: bool) {
        self.seq += 1;
        self.last_activity = now_ms();
        let mut d = Map::new();
        d.insert("chat".into(), json!(self.key));
        d.insert("epoch".into(), json!(self.epoch));
        d.insert("total".into(), json!(self.items.len()));
        d.insert("ops".into(), Value::Array(ops));
        if with_meta {
            d.insert("meta".into(), self.meta());
        }
        self.ring.push_back((self.seq, d.clone()));
        while self.ring.len() > RING {
            self.ring.pop_front();
        }
        let seq = self.seq;
        self.subs.retain(|s| {
            !s.conn.is_closed() && s.conn.send_in(Lane::Chat, &delta(&s.id, seq, &d)).is_ok()
        });
    }

    /// Adds an item (`kind`, `text`); its `n`.
    pub fn add(&mut self, kind: &str, text: &str) -> usize {
        let n = self.items.len();
        let item = json!({
            "kind": kind,
            "id": new_id(),
            "n": n,
            "rev": 0,
            "time": now_ms(),
            "text": text,
        });
        self.items.push(item.clone());
        self.emit(vec![json!({"op": "upsert", "item": item})], false);
        n
    }

    /// Appends text to item `n`'s `text`.
    pub fn append(&mut self, n: usize, add: &str) {
        if add.is_empty() {
            return;
        }
        let Some(item) = self.items.get_mut(n) else {
            return;
        };
        let old = item["text"].as_str().unwrap_or("").to_string();
        let at = utf16_len(&old);
        item["text"] = json!(old + add);
        item["rev"] = json!(item["rev"].as_u64().unwrap_or(0) + 1);
        self.emit(
            vec![json!({"op": "text", "n": n, "field": "text", "at": at, "add": add})],
            false,
        );
    }

    /// Agent or thought text as it streams: into the open item of that kind, or a new one.
    pub fn stream(&mut self, kind: &str, text: &str) {
        let slot = if kind == "agent" {
            self.open_agent
        } else {
            self.open_thought
        };
        match slot {
            Some(n) => self.append(n, text),
            None => {
                let n = self.add(kind, text);
                if kind == "agent" {
                    self.open_agent = Some(n);
                    self.open_thought = None;
                } else {
                    self.open_thought = Some(n);
                }
            }
        }
    }

    /// Ends the items being written (a turn or a tool call came between).
    pub fn close_open(&mut self) {
        self.open_agent = None;
        self.open_thought = None;
    }

    pub fn set_state(&mut self, state: &str) {
        if self.state != state {
            self.state = state.into();
            self.emit(Vec::new(), true);
        }
    }
}

pub fn delta(sub: &str, seq: u64, fields: &Map<String, Value>) -> Msg {
    Msg::Event(Event {
        event: "chat.delta".into(),
        sub: Some(sub.to_string()),
        seq: Some(seq),
        data: fields.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use faustian_proto::generated::types::{ChatDelta, ChatPage};

    fn chat() -> Chat {
        Chat::new(
            "hub:1".into(),
            "Chat 1".into(),
            "claude".into(),
            "/tmp".into(),
            7,
        )
    }

    #[test]
    fn streamed_text_is_one_item_with_utf16_offsets() {
        let mut c = chat();
        c.add("user", "hi");
        c.stream("agent", "Hé");
        c.stream("agent", "llo 😀");
        c.stream("agent", "!");
        assert_eq!(c.items.len(), 2);
        assert_eq!(c.items[1]["text"], "Héllo 😀!");
        let (_, last) = c.ring.back().unwrap();
        // "Héllo 😀" is 8 UTF-16 units (the emoji is two).
        assert_eq!(last["ops"][0]["at"], 8);
        c.close_open();
        c.stream("agent", "next");
        assert_eq!(c.items.len(), 3);
    }

    #[test]
    fn pages_and_deltas_read_as_the_schema_types() {
        let mut c = chat();
        c.add("user", "hi");
        c.stream("agent", "a");
        c.stream("agent", "b");
        c.set_state("idle");
        let page: ChatPage = serde_json::from_value(c.page(TAIL, Some("s1"), false)).unwrap();
        assert_eq!((page.total, page.first, page.seq), (2, 0, 4));
        for (_, d) in &c.ring {
            let _: ChatDelta = serde_json::from_value(Value::Object(d.clone())).unwrap();
        }
    }

    #[test]
    fn since_replays_only_from_the_ring_of_the_same_epoch() {
        let mut c = chat();
        for i in 0..5 {
            c.add("user", &i.to_string());
        }
        assert_eq!(c.since(7, 3).unwrap().len(), 2);
        assert_eq!(c.since(7, 5).unwrap().len(), 0);
        assert!(c.since(8, 3).is_none(), "another epoch");
        assert!(c.since(7, 9).is_none(), "ahead of the chat");
    }
}
