//! The host side of every island in the spike: one bridge session (s1-bridge) per island,
//! what the fake hub feeds it, and the times at which things happened. The hosts feed it the
//! engine's events and run the actions it returns; the scenario driver asks it questions.
//!
//! Every time stamp is taken where the event arrives (the host's IPC callback), never where
//! it is read.

use std::{
    collections::{BTreeMap, HashMap},
    time::{Duration, Instant},
};

use s1_bridge::{
    envelope::Envelope,
    origin::{self, Platform},
    session::{Inbound, Policy, Session},
    test_run::Action,
};
use serde_json::{Value, json};

use crate::hub::Feed;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Chat,
    Shell,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Chat => "chat",
            Kind::Shell => "shell",
        }
    }
}

/// When things happened to one island, from the moment the host was asked to create it.
#[derive(Debug, Clone, Default)]
pub struct Times {
    /// The page's `sys.hello` arrived.
    pub hello: Option<Duration>,
    /// `sys.ready`, with the page's own first-paint time (ms since its navigation start).
    pub ready: Option<(Duration, f64)>,
    /// All of the page's scripts ran (`probe.loaded`).
    pub loaded: Option<Duration>,
    /// The chat page asked for its chat (`chat.ready`).
    pub asked: Option<Duration>,
    /// The chat page drew the whole chat (`chat.rendered`), with what it reported.
    pub rendered: Option<(Duration, Value)>,
}

#[derive(Debug, Clone, Copy)]
pub struct Ack {
    pub seq: u32,
    /// From the host posting the update to the page's answer arriving.
    pub lag: Duration,
    /// How long the page's own handlers ran, by its clock.
    pub page_ms: f64,
}

pub struct Island {
    pub kind: Kind,
    pub session: Session,
    pub created: Instant,
    pub times: Times,
    pub feed: Option<Feed>,
    /// Shell: the `state` message to answer the page's `ready` with.
    pub states: Vec<Value>,
    pub acks: Vec<Ack>,
    posted: HashMap<u32, Instant>,
    pub replies: HashMap<u32, (Instant, Envelope)>,
    /// Page → host messages by type, as counted after the bridge accepted them.
    pub from_page: BTreeMap<String, u32>,
    /// The last body of each `probe.*` event.
    pub last: HashMap<String, Value>,
    pub denied_navigations: Vec<String>,
    pub foreign: u32,
    /// What the engine did for this island, with the time since it was created: the files
    /// it asked for, its page load starting and ending, its web content process ending
    /// ([`Controller::note`]). An island that never says hello has nothing else to show.
    pub life: Vec<(Duration, String)>,
    /// Notes that were not kept ([`LIFE_KEPT`]).
    pub life_dropped: u32,
    /// How often the host loaded the page again because it had not started or its web
    /// content process had ended ([`Controller::restarted`]).
    pub restarts: u32,
    /// How often the host made the island's web view anew because loading its page again
    /// had not started it either ([`Controller::remade`]).
    pub remade: u32,
}

/// How many notes of an island's life are kept: a page asks for some eighty files, and the
/// first ones say whether it started at all.
pub const LIFE_KEPT: usize = 40;

pub struct Controller {
    pub platform: Platform,
    pub islands: HashMap<usize, Island>,
    /// Islands whose web view is to be made anew ([`Controller::wants_remake`]).
    to_remake: Vec<usize>,
    /// One JSON line per bridge message on stdout.
    pub verbose: bool,
    began: Instant,
}

impl Controller {
    pub fn new(platform: Platform) -> Self {
        Self {
            platform,
            islands: HashMap::new(),
            to_remake: Vec::new(),
            verbose: false,
            began: Instant::now(),
        }
    }

    /// Registers island `id` just before the host creates its web view.
    pub fn add(
        &mut self,
        id: usize,
        kind: Kind,
        feed: Option<Feed>,
        states: Vec<Value>,
        now: Instant,
    ) {
        let policy = Policy::new(kind.name(), &[kind.name(), "probe"], true);
        self.islands.insert(
            id,
            Island {
                kind,
                session: Session::new(policy, self.platform),
                created: now,
                times: Times::default(),
                feed,
                states,
                acks: Vec::new(),
                posted: HashMap::new(),
                replies: HashMap::new(),
                from_page: BTreeMap::new(),
                last: HashMap::new(),
                denied_navigations: Vec::new(),
                foreign: 0,
                life: Vec::new(),
                life_dropped: 0,
                restarts: 0,
                remade: 0,
            },
        );
    }

    /// How often an island's web view is made anew before the host leaves it.
    pub const REMAKES: u32 = 2;

    /// Island `id`'s page did not start even when it was loaded again: its web view is to be
    /// made anew, unless that was done often enough. `state` is what the web view says of
    /// itself, for the island's life.
    pub fn wants_remake(&mut self, id: usize, state: &str, now: Instant) {
        let Some(island) = self.islands.get(&id) else {
            return;
        };
        if island.remade >= Self::REMAKES {
            self.note(id, format!("left as it is ({state})"), now);
        } else if !self.to_remake.contains(&id) {
            self.to_remake.push(id);
            self.note(id, format!("to be made again ({state})"), now);
        }
    }

    /// The islands whose web view is to be made anew, once each.
    pub fn take_remakes(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.to_remake)
    }

    /// The host made island `id`'s web view anew: counted, and noted in its life.
    pub fn remade(&mut self, id: usize, now: Instant) {
        let Some(island) = self.islands.get_mut(&id) else {
            return;
        };
        island.remade += 1;
        let n = island.remade;
        self.note(id, format!("made again ({n})"), now);
    }

    /// The islands of `ids` whose chat page has not drawn its chat, or that are not there.
    pub fn not_drawn(&self, ids: &[usize]) -> Vec<usize> {
        ids.iter()
            .copied()
            .filter(|id| {
                self.islands
                    .get(id)
                    .is_none_or(|island| island.times.rendered.is_none())
            })
            .collect()
    }

    /// The host loaded island `id`'s page again, for `why`: counted, and noted in its life.
    pub fn restarted(&mut self, id: usize, why: &str, now: Instant) {
        let Some(island) = self.islands.get_mut(&id) else {
            return;
        };
        island.restarts += 1;
        let n = island.restarts;
        self.note(id, format!("loaded again ({n}): {why}"), now);
    }

    /// Something the engine did for island `id` (the host calls this from the engine's
    /// callbacks). The first [`LIFE_KEPT`] are kept, the rest counted.
    pub fn note(&mut self, id: usize, what: impl Into<String>, now: Instant) {
        let Some(island) = self.islands.get_mut(&id) else {
            return;
        };
        if island.life.len() < LIFE_KEPT {
            let at = now.saturating_duration_since(island.created);
            island.life.push((at, what.into()));
        } else {
            island.life_dropped += 1;
        }
    }

    pub fn remove(&mut self, id: usize) -> Option<Island> {
        self.islands.remove(&id)
    }

    /// The URL to give wry's builder for `path` on `kind`'s origin.
    pub fn start_url(&self, kind: Kind, path: &str) -> String {
        origin::start_url_on(kind.name(), path, self.platform)
    }

    /// `kind`'s origin as the engine reports it (`location.origin`).
    pub fn origin(&self, kind: Kind) -> String {
        origin::origin(kind.name(), self.platform)
    }

    /// The navigation rule: only the island's own origin.
    pub fn navigation_allowed(&self, id: usize, url: &str) -> bool {
        self.islands
            .get(&id)
            .is_some_and(|i| origin::navigation_allowed(url, i.kind.name(), self.platform))
    }

    pub fn navigation_denied(&mut self, id: usize, url: String) {
        if let Some(island) = self.islands.get_mut(&id) {
            island.denied_navigations.push(url);
        }
    }

    /// One page → host message. `from` is the URL the engine gives with it.
    pub fn on_message(&mut self, id: usize, from: &str, raw: &str, now: Instant) -> Vec<Action> {
        let (platform, verbose, began) = (self.platform, self.verbose, self.began);
        let Some(island) = self.islands.get_mut(&id) else {
            return vec![];
        };
        // The bridge session checks the sender's origin itself; this only counts it.
        if !origin::same_origin(from, island.kind.name(), platform) {
            island.foreign += 1;
        }
        let got = island.session.receive(from, raw, now);
        let since = now.saturating_duration_since(island.created);
        let mut out: Vec<Envelope> = got.reply.into_iter().collect();
        match got.inbound {
            Inbound::Hello(_) => island.times.hello = Some(since),
            Inbound::Ready(ready) => island.times.ready = Some((since, ready.painted_ms)),
            Inbound::Reply(env) => {
                if let Some(re) = env.re {
                    island.replies.insert(re, (now, env));
                }
            }
            Inbound::App(env) => {
                *island.from_page.entry(env.t.clone()).or_default() += 1;
                if verbose {
                    println!(
                        "{}",
                        json!({ "event": "page", "island": id, "t": env.t, "ms": now.saturating_duration_since(began).as_millis() as u64 })
                    );
                }
                let body = env.b.clone().unwrap_or(Value::Null);
                match env.t.as_str() {
                    "probe.loaded" => island.times.loaded = Some(since),
                    // v2's shell page asks the same way its chat page does.
                    "shell.ready" => {
                        island.times.asked = Some(since);
                        if let Some(state) = island.states.first().cloned() {
                            out.push(Envelope::event("shell.state", Some(state)));
                        }
                    }
                    "probe.applied" => {
                        let seq = body["seq"].as_u64().unwrap_or(0) as u32;
                        if let Some(sent) = island.posted.remove(&seq) {
                            island.acks.push(Ack {
                                seq,
                                lag: now.saturating_duration_since(sent),
                                page_ms: body["ms"].as_f64().unwrap_or(0.0),
                            });
                        }
                    }
                    "chat.ready" => {
                        island.times.asked = Some(since);
                        if let Some(feed) = island.feed.as_mut()
                            && let Some(full) = feed.full()
                        {
                            island.posted.insert(feed.seq(), now);
                            out.push(Envelope::event("chat.update", Some(full)));
                        }
                    }
                    "chat.rendered" => island.times.rendered = Some((since, body)),
                    t if t.starts_with("probe.") => {
                        island.last.insert(t.to_string(), body);
                    }
                    _ => {}
                }
            }
            Inbound::Pong { .. } | Inbound::Dropped(_) => {}
        }
        out.into_iter()
            .map(|e| Action::Post(e.to_page_script()))
            .collect()
    }

    /// The streamed updates that are due, as `(island, script)`.
    pub fn tick(&mut self, now: Instant) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        for (id, island) in &mut self.islands {
            let Some(feed) = island.feed.as_mut() else {
                continue;
            };
            if let Some(update) = feed.tick(now) {
                island.posted.insert(feed.seq(), now);
                out.push((
                    *id,
                    Envelope::event("chat.update", Some(update)).to_page_script(),
                ));
            }
        }
        out
    }

    /// A host → page request; its reply turns up in [`Island::replies`] under the returned id.
    pub fn request(&mut self, id: usize, t: &str, b: Value) -> Option<(u32, String)> {
        let island = self.islands.get_mut(&id)?;
        let env = island.session.request(t, Some(b));
        Some((env.id?, env.to_page_script()))
    }

    /// A host → page event of the island's own area (`shell.state`, `chat.update`).
    pub fn event(&self, t: &str, b: Value) -> String {
        Envelope::event(t, Some(b)).to_page_script()
    }

    pub fn take_reply(&mut self, id: usize, request: u32) -> Option<(Instant, Envelope)> {
        self.islands.get_mut(&id)?.replies.remove(&request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello(kind: &str) -> String {
        json!({ "v": 1, "t": "sys.hello", "id": 1, "b": { "proto": 1, "kind": kind, "page": "t", "caps": [] } })
            .to_string()
    }

    fn event(t: &str, b: Value) -> String {
        json!({ "v": 1, "t": t, "b": b }).to_string()
    }

    /// The engine's notes about an island are kept in order with the time since the island
    /// was created; only the first ones are kept, the rest are counted; a note for an island
    /// that is not there is dropped.
    #[test]
    fn an_islands_life_is_kept_in_order_and_capped() {
        let t0 = Instant::now();
        let mut c = Controller::new(Platform::Mac);
        c.add(3, Kind::Chat, None, vec![], t0);
        c.note(3, "asked /index.html 200 OK", t0 + Duration::from_millis(5));
        c.note(3, "load started", t0 + Duration::from_millis(9));
        c.note(9, "no such island", t0);
        let life = &c.islands[&3].life;
        assert_eq!(
            life.as_slice(),
            [
                (
                    Duration::from_millis(5),
                    "asked /index.html 200 OK".to_string()
                ),
                (Duration::from_millis(9), "load started".to_string()),
            ]
        );
        for n in 0..LIFE_KEPT + 5 {
            c.note(3, format!("asked /{n}.js 200 OK"), t0);
        }
        let island = &c.islands[&3];
        assert_eq!(island.life.len(), LIFE_KEPT);
        assert_eq!(island.life[1].1, "load started");
        assert_eq!(island.life_dropped, 7);
    }

    /// An island whose page does not start is asked to be made anew once, at most twice in
    /// all, and its life says each step.
    #[test]
    fn an_island_that_does_not_start_is_made_again_at_most_twice() {
        let t0 = Instant::now();
        let mut c = Controller::new(Platform::Mac);
        c.add(4, Kind::Chat, None, vec![], t0);
        c.wants_remake(4, "loading", t0 + Duration::from_secs(8));
        c.wants_remake(4, "loading", t0 + Duration::from_secs(8));
        c.wants_remake(9, "no such island", t0);
        assert_eq!(c.take_remakes(), [4]);
        assert!(c.take_remakes().is_empty());
        c.remade(4, t0 + Duration::from_secs(8));
        c.wants_remake(4, "loading", t0 + Duration::from_secs(16));
        assert_eq!(c.take_remakes(), [4]);
        c.remade(4, t0 + Duration::from_secs(16));
        // Twice is enough.
        c.wants_remake(4, "not loading", t0 + Duration::from_secs(24));
        assert!(c.take_remakes().is_empty());
        let island = &c.islands[&4];
        assert_eq!(island.remade, Controller::REMAKES);
        let life: Vec<&str> = island.life.iter().map(|(_, what)| what.as_str()).collect();
        assert_eq!(
            life,
            [
                "to be made again (loading)",
                "made again (1)",
                "to be made again (loading)",
                "made again (2)",
                "left as it is (not loading)",
            ]
        );
    }

    /// Which chats did not draw: the ones whose page never said so, and the ones that are
    /// not there at all.
    #[test]
    fn the_chats_that_did_not_draw_are_named() {
        let t0 = Instant::now();
        let mut c = Controller::new(Platform::Mac);
        for id in 0..3 {
            c.add(id, Kind::Chat, None, vec![], t0);
        }
        c.islands.get_mut(&1).unwrap().times.rendered =
            Some((Duration::from_millis(900), json!({})));
        assert_eq!(c.not_drawn(&[0, 1, 2, 7]), [0, 2, 7]);
        assert!(c.not_drawn(&[1]).is_empty());
    }

    /// A page the host loaded again is counted, and its life says when and why.
    #[test]
    fn a_page_loaded_again_is_counted_and_noted() {
        let t0 = Instant::now();
        let mut c = Controller::new(Platform::Mac);
        c.add(2, Kind::Chat, None, vec![], t0);
        c.restarted(2, "no file asked for", t0 + Duration::from_secs(4));
        c.note(
            2,
            "asked /index.html 200 OK",
            t0 + Duration::from_millis(5300),
        );
        c.restarted(7, "no such island", t0);
        let island = &c.islands[&2];
        assert_eq!(island.restarts, 1);
        assert_eq!(
            island.life.as_slice(),
            [
                (
                    Duration::from_secs(4),
                    "loaded again (1): no file asked for".to_string()
                ),
                (
                    Duration::from_millis(5300),
                    "asked /index.html 200 OK".to_string()
                ),
            ]
        );
    }

    fn posts(actions: &[Action]) -> Vec<&str> {
        actions
            .iter()
            .map(|a| match a {
                Action::Post(s) => s.as_str(),
                Action::Load(u) => u.as_str(),
            })
            .collect()
    }

    #[test]
    fn a_chat_page_on_the_suffixed_origin_gets_init_and_its_chat() {
        let from = "https://faustian-island.chat.localhost/index.html";
        let mut c = Controller::new(Platform::Win);
        let t0 = Instant::now();
        let feed = Feed::new(json!({ "state": "idle" }), 1, "c", 12);
        c.add(0, Kind::Chat, Some(feed), vec![], t0);
        assert_eq!(
            c.start_url(Kind::Chat, "/index.html"),
            "faustian-island://chat.localhost/index.html"
        );
        let init = c.on_message(0, from, &hello("chat"), t0 + Duration::from_millis(30));
        assert_eq!(init.len(), 1);
        assert!(posts(&init)[0].contains("sys.init"));
        let full = c.on_message(
            0,
            from,
            &event("chat.ready", json!({ "type": "ready" })),
            t0 + Duration::from_millis(50),
        );
        assert!(posts(&full)[0].contains("chat.update"));
        c.on_message(
            0,
            from,
            &event("probe.applied", json!({ "seq": 1, "ms": 4.5 })),
            t0 + Duration::from_millis(80),
        );
        c.on_message(
            0,
            from,
            &event(
                "chat.rendered",
                json!({ "type": "rendered", "items": 12, "drawn": 12, "ms": 3 }),
            ),
            t0 + Duration::from_millis(81),
        );
        let island = &c.islands[&0];
        assert_eq!(island.times.hello, Some(Duration::from_millis(30)));
        assert_eq!(island.times.asked, Some(Duration::from_millis(50)));
        assert_eq!(
            island.times.rendered.as_ref().unwrap().0,
            Duration::from_millis(81)
        );
        assert_eq!(island.acks.len(), 1);
        assert_eq!(island.acks[0].lag, Duration::from_millis(30));
        assert_eq!(island.session.counts.foreign_origin, 0);
        assert_eq!(island.from_page["chat.ready"], 1);
    }

    #[test]
    fn other_origins_are_refused_before_any_work() {
        let mut c = Controller::new(Platform::Win);
        c.add(0, Kind::Chat, None, vec![], Instant::now());
        for from in [
            // The kind as a bare top-level domain (bridge v0 before the suffix) is foreign.
            "https://faustian-island.chat/index.html",
            "https://faustian-island.shell.localhost/index.html",
            "https://faustian-island.chat.localhost.example/index.html",
            "https://example.com/",
        ] {
            assert!(
                c.on_message(0, from, &hello("chat"), Instant::now())
                    .is_empty(),
                "{from}"
            );
            assert!(!c.navigation_allowed(0, from), "{from}");
        }
        assert_eq!(c.islands[&0].session.counts.foreign_origin, 4);
        assert_eq!(c.islands[&0].foreign, 4);
        assert!(c.islands[&0].times.hello.is_none());
        assert!(c.navigation_allowed(0, "https://faustian-island.chat.localhost/x.html"));
        // An island that does not exist allows nothing.
        assert!(!c.navigation_allowed(9, "https://faustian-island.chat.localhost/"));
    }

    #[test]
    fn the_shell_gets_its_state_when_it_asks() {
        let from = "faustian-island://shell/index.html";
        let mut c = Controller::new(Platform::Linux);
        c.add(
            3,
            Kind::Shell,
            None,
            vec![json!({ "type": "state", "area": "pano" })],
            Instant::now(),
        );
        assert_eq!(
            c.on_message(3, from, &hello("shell"), Instant::now()).len(),
            1
        );
        assert!(
            c.on_message(3, from, &event("probe.loaded", json!({})), Instant::now())
                .is_empty()
        );
        let state = c.on_message(
            3,
            from,
            &event("shell.ready", json!({ "type": "ready" })),
            Instant::now(),
        );
        assert!(posts(&state)[0].contains("shell.state"));
        assert!(c.islands[&3].times.loaded.is_some() && c.islands[&3].times.asked.is_some());
        // A chat message from the shell page is outside its allow-list.
        c.on_message(3, from, &event("chat.ready", json!({})), Instant::now());
        assert_eq!(c.islands[&3].session.counts.denied, 1);
    }

    #[test]
    fn streamed_updates_are_timed_per_island() {
        let from = "faustian-island://chat/index.html";
        let mut c = Controller::new(Platform::Linux);
        let t0 = Instant::now();
        for id in 0..2 {
            let feed = Feed::new(json!({ "state": "idle" }), id as u64, "c", 4)
                .with_stream(id as u64, "c", 1);
            c.add(id, Kind::Chat, Some(feed), vec![], t0);
            c.on_message(id, from, &hello("chat"), t0);
            c.islands
                .get_mut(&id)
                .unwrap()
                .feed
                .as_mut()
                .unwrap()
                .start(t0);
        }
        let first = c.tick(t0);
        assert_eq!(first.len(), 2);
        assert!(c.tick(t0).is_empty());
        let seq = c.islands[&0].feed.as_ref().unwrap().seq();
        c.on_message(
            0,
            from,
            &event("probe.applied", json!({ "seq": seq, "ms": 1.0 })),
            t0 + Duration::from_millis(7),
        );
        assert_eq!(c.islands[&0].acks[0].lag, Duration::from_millis(7));
        assert!(c.islands[&1].acks.is_empty());
        let (id, script) = c.request(1, "probe.report", json!({})).unwrap();
        assert!(script.contains("probe.report"));
        let reply =
            json!({ "v": 1, "t": "probe.report", "re": id, "ok": true, "b": { "nodes": 5 } })
                .to_string();
        c.on_message(1, from, &reply, t0);
        assert_eq!(c.take_reply(1, id).unwrap().1.b.unwrap()["nodes"], 5);
        assert!(c.take_reply(1, id).is_none());
    }
}
