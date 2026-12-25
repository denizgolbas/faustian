//! A stand-in for the hub until it runs chats: plays a recorded session and answers the
//! pane's calls the way the hub's chat ops do.
//!
//! The session is a `{meta, items}` file (by default `assets/replay-session.json`, synthetic).
//! `chat.subscribe` gets all but the last [`PLAYED`] items; those then arrive as `chat.delta`s,
//! agent text streamed in pieces. `chat.send` adds the user's item and streams a scripted
//! answer; `chat.stop` ends the stream. `chat.page {before}` pages back as the hub does.
//!
//! No clock of its own: the app passes its wall clock (ms since 1970) to [`Replay::call`] and
//! [`Replay::poll`], and asks [`Replay::next_due`] when to poll next. Sent items carry it as
//! their `time`.

use std::collections::VecDeque;

use serde_json::{Value, json};

use crate::pane::{Call, HubIn};

/// The built-in session.
pub const SESSION: &str = include_str!("../assets/replay-session.json");
/// How many of the session's last items are played after `chat.subscribe`.
pub const PLAYED: usize = 2;
/// Time between two pieces of streamed text.
pub const STEP_MS: u64 = 40;
/// Characters per piece of streamed text (at most).
pub const PIECE: usize = 12;

#[derive(Debug)]
pub struct Replay {
    chat: String,
    epoch: u64,
    meta: Value,
    /// The chat as the hub holds it, deltas delivered so far applied: `items[n].n == n`.
    items: Vec<Value>,
    /// Items numbered so far, delivered or due.
    numbered: u64,
    /// Items still to be played, in order.
    script: Vec<Value>,
    /// Deltas due: (at ms, delta).
    due: VecDeque<(u64, Value)>,
    sends: usize,
}

impl Replay {
    pub fn new(chat: &str) -> Self {
        Self::from_session(chat, SESSION).expect("the built-in session loads")
    }

    pub fn from_session(chat: &str, session: &str) -> Result<Self, String> {
        let doc: Value = serde_json::from_str(session).map_err(|e| e.to_string())?;
        let mut all = doc["items"]
            .as_array()
            .cloned()
            .ok_or("a session without items")?;
        let held = all.len().saturating_sub(PLAYED);
        let script = all.split_off(held);
        let mut r = Self {
            chat: chat.to_string(),
            epoch: 1,
            meta: doc.get("meta").cloned().unwrap_or_else(|| json!({})),
            items: Vec::new(),
            numbered: 0,
            script,
            due: VecDeque::new(),
            sends: 0,
        };
        for item in all {
            let kept = r.number(item);
            r.items.push(kept);
        }
        Ok(r)
    }

    /// Numbers `item` as the chat's next.
    fn number(&mut self, mut item: Value) -> Value {
        let n = self.numbered;
        self.numbered += 1;
        item["n"] = n.into();
        item["rev"] = 0.into();
        if item.get("id").is_none() {
            item["id"] = format!("replay-{n}").into();
        }
        item
    }

    /// What the hub's state becomes once `delta` is out.
    fn deliver(&mut self, delta: &Value) {
        if let Some(meta) = delta.get("meta") {
            self.meta = meta.clone();
        }
        for op in delta["ops"].as_array().into_iter().flatten() {
            let n = op["n"].as_u64().or(op["item"]["n"].as_u64()).unwrap_or(0) as usize;
            match op["op"].as_str() {
                Some("upsert") if n == self.items.len() => self.items.push(op["item"].clone()),
                Some("upsert") if n < self.items.len() => self.items[n] = op["item"].clone(),
                Some("text") if n < self.items.len() => {
                    let held = &mut self.items[n]["text"];
                    let add = op["add"].as_str().unwrap_or("");
                    *held = format!("{}{add}", held.as_str().unwrap_or("")).into();
                    let rev = self.items[n]["rev"].as_u64().unwrap_or(0) + 1;
                    self.items[n]["rev"] = rev.into();
                }
                _ => {}
            }
        }
    }

    fn page(&self, from: usize, to: usize) -> Value {
        let mut page = json!({
            "chat": self.chat,
            "epoch": self.epoch,
            "seq": 0,
            "total": self.items.len(),
            "first": from,
            "items": self.items[from..to],
            "meta": self.meta,
            "form": "full",
        });
        if from > 0 {
            page["nextBefore"] = from.into();
        }
        page
    }

    fn delta(&self, ops: Value, meta: Option<Value>) -> Value {
        let mut d =
            json!({ "chat": self.chat, "epoch": self.epoch, "total": self.numbered, "ops": ops });
        if let Some(meta) = meta {
            d["meta"] = meta;
        }
        d
    }

    /// When the next delta is due, if one is.
    pub fn next_due(&self) -> Option<u64> {
        self.due.front().map(|(at, _)| *at)
    }

    /// The deltas due by `now`.
    pub fn poll(&mut self, now: u64) -> Vec<HubIn> {
        let mut out = Vec::new();
        while self.due.front().is_some_and(|(at, _)| *at <= now) {
            let (_, d) = self.due.pop_front().expect("checked");
            self.deliver(&d);
            out.push(HubIn::Delta(d));
        }
        out
    }

    /// Queues `item` as played from `at`: an agent's text in pieces, anything else at once.
    /// Returns when it is done.
    fn play(&mut self, item: Value, mut at: u64) -> u64 {
        let text = item["text"].as_str().unwrap_or("").to_string();
        let streamed = item["kind"] == "agent" && !text.is_empty();
        let mut first = self.number(item);
        if streamed {
            first["text"] = "".into();
        }
        let n = first["n"].clone();
        let d = self.delta(json!([{ "op": "upsert", "item": first }]), None);
        self.due.push_back((at, d));
        if !streamed {
            return at;
        }
        let mut sent = 0u64; // UTF-16 units, as the hub counts
        let chars: Vec<char> = text.chars().collect();
        for piece in chars.chunks(PIECE) {
            let add: String = piece.iter().collect();
            at += STEP_MS;
            let d = self.delta(
                json!([{ "op": "text", "n": n, "field": "text", "at": sent, "add": add }]),
                None,
            );
            sent += add.encode_utf16().count() as u64;
            self.due.push_back((at, d));
        }
        at
    }

    fn state(&mut self, state: &str, at: u64) {
        let mut meta = self.meta.clone();
        meta["state"] = state.into();
        let d = self.delta(json!([]), Some(meta));
        self.due.push_back((at, d));
    }

    /// The hub's answer to `call`, made at `now`: a reply at once (if the op has one the
    /// pane waits for), and deltas queued for [`Replay::poll`].
    pub fn call(&mut self, call: &Call, now: u64) -> Vec<HubIn> {
        let a = &call.args;
        match call.op {
            "chat.subscribe" => {
                let tail = a["tail"].as_u64().unwrap_or(50).min(200) as usize;
                let end = self.items.len();
                let page = self.page(end.saturating_sub(tail), end);
                let script = std::mem::take(&mut self.script);
                let mut at = now + 300;
                if !script.is_empty() {
                    self.state("running", at);
                    for item in script {
                        at = self.play(item, at) + 200;
                    }
                    self.state("idle", at);
                }
                vec![HubIn::Page(page)]
            }
            "chat.page" => {
                let limit = a["limit"].as_u64().unwrap_or(100).clamp(1, 200) as usize;
                let len = self.items.len();
                let (from, to) = match (a["before"].as_u64(), a["around"].as_u64()) {
                    (Some(before), _) => {
                        let to = (before as usize).min(len);
                        (to.saturating_sub(limit), to)
                    }
                    (None, Some(around)) => {
                        let from = (around as usize).saturating_sub(limit / 2).min(len);
                        (from, (from + limit).min(len))
                    }
                    (None, None) => (len.saturating_sub(limit), len),
                };
                let page = self.page(from, to);
                vec![HubIn::Paged {
                    tag: call.tag.unwrap_or(0),
                    page,
                }]
            }
            "chat.send" => {
                let text = a["text"].as_str().unwrap_or("").to_string();
                self.sends += 1;
                let user = json!({ "id": format!("replay-send-{}", self.sends), "kind": "user", "text": text, "time": now });
                self.state("running", now);
                let at = self.play(user, now);
                let answer = json!({
                    "id": format!("replay-answer-{}", self.sends),
                    "kind": "agent",
                    "time": at + 400,
                    "text": format!(
                        "(Replay: the hub does not run chats yet.) You wrote {} characters. \
                         This answer comes in pieces, as a real agent's would.",
                        text.chars().count()
                    ),
                });
                let at = self.play(answer, at + 400);
                self.state("idle", at + STEP_MS);
                vec![]
            }
            "chat.stop" => {
                // Text still due is dropped; items still due come now, as they were queued.
                let due: Vec<(u64, Value)> = self.due.drain(..).collect();
                for (_, d) in due {
                    let upsert = d["ops"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|op| op["op"] == "upsert");
                    if upsert {
                        self.due.push_back((now, d));
                    }
                }
                self.state("idle", now);
                vec![]
            }
            _ => vec![],
        }
    }
}
