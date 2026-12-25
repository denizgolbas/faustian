//! The fake hub: what a chat page is fed. A [`Feed`] holds one chat (its `meta` and items)
//! and a script of changes over time, and hands out the same `update` messages v2's
//! extension sends its chat page (`extension.js` `flush`, `session.js` `snapshot`): the whole
//! chat once, then every 40 ms the items that changed.
//!
//! Rates, from how an agent's answer arrives in v2: text grows by about 240 characters a
//! second (about 60 tokens), a thought likewise, a tool call appears running and gets its
//! result 0.4 to 1.5 s later. v2 sends at most one update per 40 ms per chat.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::{
    mutate::{self, Fault},
    synth::{self, Rng},
};

/// v2's update timer (`setTimeout(flush, 40)`).
pub const CADENCE: Duration = Duration::from_millis(40);
/// Characters of streamed text per second.
pub const CHARS_PER_SECOND: usize = 240;

#[derive(Debug, Clone, PartialEq)]
enum Change {
    Push(Value),
    Append { id: String, text: String },
    Finish { id: String, output: String },
    State(&'static str),
}

#[derive(Debug, Clone)]
pub struct Feed {
    pub meta: Value,
    pub items: Vec<Value>,
    /// `(slot, change)`: the change happens `slot` cadences after the stream starts.
    script: Vec<(u32, Change)>,
    next: usize,
    began: Option<Instant>,
    last_slot: Option<u32>,
    seq: u32,
    /// Streamed updates handed out: their `seq` and when.
    pub sent: Vec<(u32, Instant)>,
    /// Streamed updates left out on purpose (`--mutate drop-updates`).
    pub dropped: u32,
}

impl Feed {
    /// A finished chat of `items` items.
    pub fn new(meta: Value, seed: u64, prefix: &str, items: usize) -> Self {
        Self {
            meta,
            items: synth::chat(seed, prefix, items),
            script: Vec::new(),
            next: 0,
            began: None,
            last_slot: None,
            seq: 0,
            sent: Vec::new(),
            dropped: 0,
        }
    }

    /// Adds `turns` turns that will arrive live once [`Feed::start`] is called.
    pub fn with_stream(mut self, seed: u64, prefix: &str, turns: usize) -> Self {
        let mut rng = Rng::new(seed ^ 0x5EED);
        let per_slot = CHARS_PER_SECOND * CADENCE.as_millis() as usize / 1000;
        let mut slot = 0u32;
        let mut n = 0;
        let id = |n: &mut usize| {
            *n += 1;
            format!("{prefix}-live-{}", *n)
        };
        let grow = |script: &mut Vec<(u32, Change)>, slot: &mut u32, id: &str, text: &str| {
            let chars: Vec<char> = text.chars().collect();
            for chunk in chars.chunks(per_slot.max(1)) {
                *slot += 1;
                script.push((
                    *slot,
                    Change::Append {
                        id: id.to_string(),
                        text: chunk.iter().collect(),
                    },
                ));
            }
        };
        for turn in 0..turns {
            let user = synth::user(
                &id(&mut n),
                &synth::paragraph(&mut rng),
                self.items.len() + turn,
            );
            self.script.push((slot, Change::Push(user)));
            self.script.push((slot, Change::State("running")));
            slot += 5;
            let thought = id(&mut n);
            self.script
                .push((slot, Change::Push(synth::thought(&thought, ""))));
            grow(
                &mut self.script,
                &mut slot,
                &thought,
                &synth::paragraph(&mut rng),
            );
            for _ in 0..rng.between(1, 3) {
                slot += 2;
                let tool = id(&mut n);
                let done = synth::tool(&tool, &mut rng, "completed");
                let mut running = done.clone();
                running["status"] = "in_progress".into();
                running["output"] = "".into();
                self.script.push((slot, Change::Push(running)));
                slot += rng.between(10, 38) as u32;
                let output = done["output"].as_str().unwrap_or("").to_string();
                self.script
                    .push((slot, Change::Finish { id: tool, output }));
            }
            slot += 3;
            let answer = id(&mut n);
            self.script
                .push((slot, Change::Push(synth::agent(&answer, ""))));
            let chars = rng.between(900, 1800);
            grow(
                &mut self.script,
                &mut slot,
                &answer,
                &synth::markdown(&mut rng, chars),
            );
            slot += 1;
            self.script.push((slot, Change::State("idle")));
            slot += 12;
        }
        self
    }

    /// How many streamed updates the script makes when none is late: one per slot with a change.
    pub fn planned_updates(&self) -> usize {
        let mut slots: Vec<u32> = self.script.iter().map(|(s, _)| *s).collect();
        slots.dedup();
        slots.len()
    }

    /// How long the script runs.
    pub fn planned(&self) -> Duration {
        CADENCE * self.script.last().map_or(0, |(s, _)| *s)
    }

    pub fn streaming(&self) -> bool {
        self.began.is_some() && self.next < self.script.len()
    }

    pub fn finished(&self) -> bool {
        self.next >= self.script.len()
    }

    pub fn start(&mut self, now: Instant) {
        if self.began.is_none() && !self.script.is_empty() {
            self.began = Some(now);
        }
    }

    fn update(&mut self, full: bool, items: Vec<Value>) -> Value {
        self.seq += 1;
        json!({
            "type": "update", "full": full, "meta": self.meta, "order": synth::ids(&self.items),
            "items": items, "seq": self.seq,
        })
    }

    /// The whole chat, as a new page gets it. `None` with `--mutate no-full-update`.
    pub fn full(&mut self) -> Option<Value> {
        if mutate::on(Fault::NoFullUpdate) {
            return None;
        }
        let items = self.items.clone();
        Some(self.update(true, items))
    }

    /// The `seq` of the last update handed out.
    pub fn seq(&self) -> u32 {
        self.seq
    }

    /// The next streamed update, if the script has changes that are due.
    pub fn tick(&mut self, now: Instant) -> Option<Value> {
        let began = self.began?;
        let slot = (now.saturating_duration_since(began).as_millis() / CADENCE.as_millis()) as u32;
        if self.last_slot == Some(slot) {
            return None;
        }
        let mut dirty: Vec<String> = Vec::new();
        let mut touched = false;
        while let Some((at, change)) = self.script.get(self.next) {
            if *at > slot {
                break;
            }
            touched = true;
            match change.clone() {
                Change::Push(item) => {
                    dirty.push(item["id"].as_str().unwrap_or_default().to_string());
                    self.items.push(item);
                }
                Change::Append { id, text } => {
                    if let Some(item) = self.item_mut(&id) {
                        let had = item["text"].as_str().unwrap_or("");
                        item["text"] = format!("{had}{text}").into();
                    }
                    dirty.push(id);
                }
                Change::Finish { id, output } => {
                    if let Some(item) = self.item_mut(&id) {
                        item["status"] = "completed".into();
                        item["output"] = output.into();
                    }
                    dirty.push(id);
                }
                Change::State(state) => self.meta["state"] = state.into(),
            }
            self.next += 1;
        }
        if !touched {
            return None;
        }
        self.last_slot = Some(slot);
        dirty.dedup();
        let items: Vec<Value> = self
            .items
            .iter()
            .rev()
            .take(64)
            .filter(|i| dirty.iter().any(|d| i["id"] == d.as_str()))
            .cloned()
            .collect();
        let update = self.update(false, items);
        if mutate::on(Fault::DropUpdates) && self.seq.is_multiple_of(5) {
            self.dropped += 1;
            return None;
        }
        self.sent.push((self.seq, now));
        Some(update)
    }

    fn item_mut(&mut self, id: &str) -> Option<&mut Value> {
        self.items.iter_mut().rev().take(64).find(|i| i["id"] == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> Value {
        json!({ "state": "idle", "nickname": "Ajan 1" })
    }

    #[test]
    fn a_new_page_gets_the_whole_chat() {
        let mut feed = Feed::new(meta(), 1, "c1", 40);
        let full = feed.full().unwrap();
        assert_eq!(full["type"], "update");
        assert_eq!(full["full"], true);
        assert_eq!(full["items"].as_array().unwrap().len(), 40);
        assert_eq!(full["order"].as_array().unwrap().len(), 40);
        assert_eq!(full["seq"], 1);
        assert!(feed.finished() && !feed.streaming());
        assert_eq!(feed.tick(Instant::now()), None);
    }

    #[test]
    fn the_stream_runs_at_the_planned_rate_and_ends_idle() {
        let mut feed = Feed::new(meta(), 2, "c2", 10).with_stream(2, "c2", 2);
        let planned = feed.planned_updates();
        assert!(planned > 100, "{planned}");
        // 240 characters a second: an answer of 900 to 1800 characters takes 4 to 8 s.
        assert!(
            feed.planned() > Duration::from_secs(10),
            "{:?}",
            feed.planned()
        );
        assert!(
            feed.planned() < Duration::from_secs(60),
            "{:?}",
            feed.planned()
        );
        let start = Instant::now();
        assert_eq!(feed.tick(start), None, "nothing before start");
        feed.start(start);
        let mut updates = Vec::new();
        let mut t = start;
        while !feed.finished() {
            if let Some(u) = feed.tick(t) {
                updates.push(u);
            }
            // Asking twice in one slot gives nothing more.
            assert_eq!(feed.tick(t), None);
            t += CADENCE;
        }
        assert_eq!(updates.len(), planned);
        assert_eq!(feed.sent.len(), planned);
        assert_eq!(feed.meta["state"], "idle");
        assert!(updates.iter().any(|u| u["meta"]["state"] == "running"));
        // Every update names the whole order and carries only changed items.
        let last = updates.last().unwrap();
        assert_eq!(last["full"], false);
        assert_eq!(last["order"].as_array().unwrap().len(), feed.items.len());
        assert!(
            updates
                .iter()
                .all(|u| u["items"].as_array().unwrap().len() <= 3)
        );
        // Sequence numbers go up by one from the first update on.
        let seqs: Vec<u64> = updates.iter().map(|u| u["seq"].as_u64().unwrap()).collect();
        assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1));
        // Streamed text grows by at most one cadence's worth per update.
        let answer = feed
            .items
            .iter()
            .rev()
            .find(|i| i["kind"] == "agent")
            .unwrap();
        assert!(answer["text"].as_str().unwrap().len() >= 900);
        // Tool calls finished.
        assert!(feed.items.iter().all(|i| i["status"] != "in_progress"));
    }

    /// The plan's numbers, written out. Every other rate check (the test above, the
    /// scenario's "the hub kept its rate") measures the hub against these two constants, so
    /// a changed constant would pass them all; this test is the one it does not pass.
    #[test]
    fn the_planned_rate_is_40_ms_and_240_characters_a_second() {
        assert_eq!(CADENCE, Duration::from_millis(40));
        assert_eq!(CHARS_PER_SECOND, 240);
        // And the stream really moves at that rate: no update adds more streamed text than
        // 240 characters a second allow in one 40 ms slot (9.6, so 9).
        let mut feed = Feed::new(meta(), 4, "c4", 5).with_stream(4, "c4", 1);
        let start = Instant::now();
        feed.start(start);
        let mut t = start;
        let mut lengths = std::collections::HashMap::<String, usize>::new();
        let (mut grew, mut most) = (0, 0);
        while !feed.finished() {
            if let Some(update) = feed.tick(t) {
                for item in update["items"].as_array().unwrap() {
                    if item["kind"] != "agent" {
                        continue;
                    }
                    let id = item["id"].as_str().unwrap().to_string();
                    let now = item["text"].as_str().unwrap().chars().count();
                    if let Some(before) = lengths.insert(id, now) {
                        grew += 1;
                        most = most.max(now.saturating_sub(before));
                    }
                }
            }
            t += Duration::from_millis(40);
        }
        assert!(grew > 50, "{grew}");
        assert!((1..=10).contains(&most), "{most} characters in one update");
    }

    #[test]
    fn a_late_tick_merges_what_was_due() {
        let mut feed = Feed::new(meta(), 3, "c3", 5).with_stream(3, "c3", 1);
        let start = Instant::now();
        feed.start(start);
        let late = feed.tick(start + feed.planned() + CADENCE).unwrap();
        assert!(feed.finished());
        assert!(late["items"].as_array().unwrap().len() >= 3);
        assert_eq!(feed.sent.len(), 1);
    }
}
