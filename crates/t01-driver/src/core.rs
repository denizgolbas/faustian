//! The app side of the driver, without any GUI: what the last frame drew, what the app said
//! happened, the waits, and the island calls in flight. The GUI feeds it and sends what it
//! returns; every method is a plain function of its inputs, so all of it is tested here.
//!
//! Waits are woken, never polled, and only by what can change their condition. An event is
//! declared against what it changes: a wait for app event `job.done` is changed only by an
//! event named `job.done`, so it is checked when it is made and then once per event of that
//! name ([`Core::emit`]); other events do not touch it. A wait on an element's text or presence
//! is checked once per drawn frame ([`Core::end_frame`]). Its only timer is the deadline, which
//! the GUI arms once per wait and cancels when the wait ends ([`Core::expire`]). [`WaitDone`]
//! makes that visible: `evals == 1 + relevant`, where `relevant` counts the wake-ups that could
//! change the condition; `events` and `frames` count every app event and frame meanwhile, so a
//! poller that wakes through synthetic events or redraws shows too (the scenario bounds both).

use std::{
    collections::{HashMap, VecDeque},
    time::Instant,
};

use serde_json::{Value, json};

use crate::{
    mutate::{self, Mutation},
    proto::{Cond, Event, Node, Response, WaitDone},
};

/// The app's request id on the driver connection.
pub type ReqId = u64;

/// The event log keeps this many events; an event wait with an older `after` may miss some.
pub const EVENT_LOG: usize = 4096;

struct Wait {
    re: ReqId,
    cond: Cond,
    since: Instant,
    evals: u32,
    /// Wake-ups that could change the condition (matching events, or frames).
    relevant: u32,
    frames_at_start: u64,
    events_at_start: u64,
}

impl Wait {
    /// True if `name` (an app event) can change this wait's condition.
    fn changed_by(&self, name: &str) -> bool {
        matches!(&self.cond, Cond::Event { event, .. } if event == name)
    }

    fn on_frames(&self) -> bool {
        !matches!(self.cond, Cond::Event { .. })
    }
}

/// An island call in flight: what to do with the page's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IslandCall {
    pub re: ReqId,
    /// For `query`: shift the page's rects into window coordinates.
    pub shift_rects: bool,
}

#[derive(Default)]
pub struct Core {
    frame: u64,
    nodes: Vec<Node>,
    building: Vec<Node>,
    events: VecDeque<Event>,
    seq: u64,
    waits: Vec<Wait>,
    /// Bridge request id → driver call.
    island_calls: HashMap<u32, IslandCall>,
    /// `island.eval` nonce → driver call.
    evals_out: HashMap<u64, ReqId>,
    /// The island's top-left corner in window coordinates (logical px), from the last frame.
    pub island_origin: (f32, f32),
    out: Vec<Response>,
}

impl Core {
    pub fn new() -> Self {
        Self::default()
    }

    /// The replies ready to send, in order.
    pub fn take_out(&mut self) -> Vec<Response> {
        std::mem::take(&mut self.out)
    }

    pub fn reply(&mut self, r: Response) {
        self.out.push(r);
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.events.iter()
    }

    /// Called by each tagged element while a frame is prepainted.
    pub fn record(&mut self, node: Node) {
        self.building.push(node);
    }

    /// Called once a frame has been painted: its elements become the current ones, and the
    /// waits on elements are checked.
    pub fn end_frame(&mut self, now: Instant) {
        self.frame += 1;
        self.nodes = std::mem::take(&mut self.building);
        if !mutate::on(Mutation::NoWake) {
            self.check_waits(now, |w| w.on_frames());
        }
    }

    /// The app says `name` happened; the waits on events are checked.
    pub fn emit(&mut self, name: &str, data: Value, now: Instant) {
        self.seq += 1;
        self.events.push_back(Event {
            seq: self.seq,
            name: name.into(),
            data,
        });
        while self.events.len() > EVENT_LOG {
            self.events.pop_front();
        }
        if !mutate::on(Mutation::NoWake) {
            self.check_waits(now, |w| w.changed_by(name));
        }
    }

    pub fn find(&self, test_id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.test_id == test_id)
    }

    /// `query`: every field given must match exactly.
    pub fn query(&self, p: &Value) -> Vec<Node> {
        let want = |k: &str| p.get(k).and_then(Value::as_str);
        self.nodes
            .iter()
            .filter(|n| want("test_id").is_none_or(|v| v == n.test_id))
            .filter(|n| want("role").is_none_or(|v| v == n.role))
            .filter(|n| want("text").is_none_or(|v| v == n.text))
            .cloned()
            .collect()
    }

    /// `wait_for`: answers at once if the condition already holds, otherwise keeps it until
    /// what can change it makes it true, or [`Core::expire`] ends it. Returns true if the
    /// wait is still open (the GUI then arms its deadline).
    pub fn wait(&mut self, re: ReqId, cond: Cond, now: Instant) -> bool {
        self.waits.push(Wait {
            re,
            cond,
            since: now,
            evals: 0,
            relevant: 0,
            frames_at_start: self.frame,
            events_at_start: self.seq,
        });
        let i = self.waits.len() - 1;
        if let Some(done) = self.check(i, now) {
            let w = self.waits.remove(i);
            self.out.push(Response::ok(w.re, json!(done)));
            return false;
        }
        true
    }

    /// The `poll-wait` fault: check every wait without anything having happened.
    pub fn poll(&mut self, now: Instant) {
        let mut i = 0;
        while i < self.waits.len() {
            if let Some(done) = self.check(i, now) {
                let w = self.waits.remove(i);
                self.out.push(Response::ok(w.re, json!(done)));
            } else {
                i += 1;
            }
        }
    }

    /// The deadline of call `re` passed: a wait, an island call or an eval. No-op if it ended.
    pub fn expire(&mut self, re: ReqId, now: Instant) {
        if let Some(i) = self.waits.iter().position(|w| w.re == re) {
            let w = self.waits.remove(i);
            let msg = format!(
                "{:?} not met in {:.0} ms ({} checks, {} events, {} frames)",
                w.cond,
                now.saturating_duration_since(w.since).as_secs_f64() * 1e3,
                w.evals,
                self.seq - w.events_at_start,
                self.frame - w.frames_at_start,
            );
            self.out.push(Response::err(re, "timeout", msg));
            return;
        }
        let island = self
            .island_calls
            .iter()
            .find(|(_, c)| c.re == re)
            .map(|(id, _)| *id);
        if let Some(id) = island {
            self.island_calls.remove(&id);
            self.out.push(Response::err(
                re,
                "island_timeout",
                "the page did not answer in time",
            ));
            return;
        }
        let eval = self
            .evals_out
            .iter()
            .find(|(_, r)| **r == re)
            .map(|(n, _)| *n);
        if let Some(n) = eval {
            self.evals_out.remove(&n);
            self.out.push(Response::err(
                re,
                "island_timeout",
                "the page did not answer in time",
            ));
        }
    }

    pub fn waits_open(&self) -> usize {
        self.waits.len()
    }

    /// Checks every wait that `woken` says this wake-up can change (and counts it).
    fn check_waits(&mut self, now: Instant, woken: impl Fn(&Wait) -> bool) {
        let mut i = 0;
        while i < self.waits.len() {
            if !woken(&self.waits[i]) {
                i += 1;
                continue;
            }
            self.waits[i].relevant += 1;
            if let Some(done) = self.check(i, now) {
                let w = self.waits.remove(i);
                self.out.push(Response::ok(w.re, json!(done)));
            } else {
                i += 1;
            }
        }
    }

    fn check(&mut self, i: usize, now: Instant) -> Option<WaitDone> {
        self.waits[i].evals += 1;
        let w = &self.waits[i];
        let (hit, event) = match &w.cond {
            Cond::Event { event, after } => {
                let e = self
                    .events
                    .iter()
                    .find(|e| e.seq > *after && &e.name == event);
                (e.is_some(), e.cloned())
            }
            Cond::Text { test_id, text } => {
                (self.find(test_id).is_some_and(|n| &n.text == text), None)
            }
            Cond::Exists { test_id, exists } => (self.find(test_id).is_some() == *exists, None),
        };
        let events = (self.seq - w.events_at_start) as u32;
        let frames = (self.frame - w.frames_at_start) as u32;
        hit.then(|| WaitDone {
            evals: w.evals,
            relevant: w.relevant,
            events,
            frames,
            waited_ms: now.saturating_duration_since(w.since).as_secs_f64() * 1e3,
            frame: self.frame,
            event,
        })
    }

    /// An island call went out as bridge request `bridge_id`.
    pub fn island_sent(&mut self, bridge_id: u32, call: IslandCall) {
        self.island_calls.insert(bridge_id, call);
    }

    /// The page answered bridge request `re` (`ok`, body or error).
    pub fn island_reply(&mut self, re: u32, ok: bool, body: Option<Value>, err: Option<String>) {
        let Some(IslandCall {
            re: req,
            shift_rects,
        }) = self.island_calls.remove(&re)
        else {
            return;
        };
        if !ok {
            let msg = err.unwrap_or_else(|| "the page refused".into());
            self.out.push(Response::err(req, "island", msg));
            return;
        }
        let mut body = body.unwrap_or(Value::Null);
        if shift_rects && !mutate::on(Mutation::NoShift) {
            shift(&mut body, self.island_origin);
        }
        self.out.push(Response::ok(req, body));
    }

    /// The bridge dropped a page message unread (its rate limit): any island call in flight
    /// may have lost its answer, so every one fails now, by name, instead of hanging.
    pub fn rate_dropped(&mut self) {
        let mut res: Vec<ReqId> = self.island_calls.drain().map(|(_, c)| c.re).collect();
        res.extend(self.evals_out.drain().map(|(_, re)| re));
        res.sort_unstable();
        for re in res {
            self.out.push(Response::err(
                re,
                "rate_limited",
                "the bridge dropped a page message (over 500 a second); this call's answer may be lost",
            ));
        }
    }

    /// `island.eval` for request `re` went out with this nonce.
    pub fn eval_sent(&mut self, re: ReqId, nonce: u64) {
        self.evals_out.insert(nonce, re);
    }

    /// The page's `drv.evalResult {id, ok, value?, error?}`. Only a nonce the host handed out
    /// and has not seen answered counts; anything else is dropped.
    pub fn eval_result(&mut self, b: &Value) -> bool {
        let Some(mut id) = b["id"].as_u64() else {
            return false;
        };
        if mutate::on(Mutation::EvalAny)
            && let Some(any) = self.evals_out.keys().next()
        {
            id = *any;
        }
        let Some(re) = self.evals_out.remove(&id) else {
            return false;
        };
        if b["ok"] == true {
            self.out.push(Response::ok(re, b["value"].clone()));
        } else {
            let msg = b["error"].as_str().unwrap_or("error").to_string();
            self.out.push(Response::err(re, "js", msg));
        }
        true
    }

    pub fn island_calls_open(&self) -> usize {
        self.island_calls.len() + self.evals_out.len()
    }
}

/// Page rects are relative to the island's viewport; the runner wants window coordinates.
fn shift(body: &mut Value, (dx, dy): (f32, f32)) {
    if let Some(items) = body.as_array_mut() {
        for item in items {
            if let Some(r) = item.get_mut("rect").and_then(Value::as_array_mut)
                && r.len() == 4
            {
                for (k, d) in [(0, dx), (1, dy)] {
                    if let Some(v) = r[k].as_f64() {
                        r[k] = json!(v + d as f64);
                    }
                }
            }
        }
    }
}

/// A nonce for one `island.eval`: random, below 2^53 so JavaScript keeps it exact. The page
/// cannot know it before the host sends the script that carries it.
#[cfg(feature = "automation")]
pub fn nonce() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(N.fetch_add(1, Ordering::Relaxed));
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    (h.finish() & ((1 << 53) - 1)).max(1)
}

/// The script that runs `js` as the body of an async function in the island and sends the
/// outcome back over the bridge as `drv.evalResult`. It goes in through the same host → page
/// path as every bridge envelope (wry's `evaluate_script`); the page's CSP forbids `eval`, so
/// this is the only way to run new code there, and only automation builds have it.
#[cfg(feature = "automation")]
pub fn eval_script(nonce: u64, js: &str) -> String {
    // `js` is placed as code on purpose (that is what island.eval is); the nonce is a number.
    format!(
        "(async()=>{{let ok=true,value,error;try{{value=await (async()=>{{{js}\n}})();}}\
         catch(e){{ok=false;error=String(e&&e.message||e);}}\
         window.__faustianDriver&&window.__faustianDriver.evalResult({nonce},ok,value,error);}})();"
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn node(id: &str, text: &str) -> Node {
        Node {
            test_id: id.into(),
            role: "label".into(),
            text: text.into(),
            bounds: [10.0, 20.0, 100.0, 30.0],
            focused: false,
            enabled: true,
        }
    }

    fn frame(core: &mut Core, nodes: &[Node], now: Instant) {
        for n in nodes {
            core.record(n.clone());
        }
        core.end_frame(now);
    }

    fn done(r: &Response) -> WaitDone {
        serde_json::from_value(r.r.clone().unwrap()).unwrap()
    }

    #[test]
    fn query_matches_last_frame_only() {
        let mut c = Core::new();
        let t = Instant::now();
        frame(&mut c, &[node("a", "1"), node("b", "2")], t);
        c.record(node("c", "3")); // a frame in progress is not visible yet
        assert_eq!(c.query(&json!({})).len(), 2);
        assert_eq!(c.query(&json!({"test_id": "b"}))[0].text, "2");
        assert!(c.query(&json!({"test_id": "c"})).is_empty());
        assert_eq!(c.query(&json!({"role": "label", "text": "1"})).len(), 1);
        assert!(c.query(&json!({"role": "button"})).is_empty());
        c.end_frame(t);
        assert_eq!(c.query(&json!({})).len(), 1);
    }

    #[test]
    fn wait_already_true_answers_at_once_with_one_check() {
        let mut c = Core::new();
        let t = Instant::now();
        frame(&mut c, &[node("a", "x")], t);
        let open = c.wait(
            1,
            Cond::Text {
                test_id: "a".into(),
                text: "x".into(),
            },
            t,
        );
        assert!(!open);
        let d = done(&c.take_out()[0]);
        assert_eq!((d.evals, d.relevant, d.frames, d.events), (1, 0, 0, 0));
    }

    #[test]
    fn event_wait_is_checked_once_per_event_and_never_on_frames() {
        let mut c = Core::new();
        let t = Instant::now();
        assert!(c.wait(
            7,
            Cond::Event {
                event: "job.done".into(),
                after: 0,
            },
            t,
        ));
        for _ in 0..3 {
            frame(&mut c, &[], t);
        }
        c.emit("other", json!({}), t);
        assert!(c.take_out().is_empty());
        c.emit("job.done", json!({"n": 1}), t + Duration::from_millis(300));
        let d = done(&c.take_out()[0]);
        // `other` cannot change a wait for `job.done`: counted as an event, never checked.
        assert_eq!((d.events, d.frames, d.relevant), (2, 3, 1));
        assert_eq!(d.evals, 1 + d.relevant);
        assert_eq!(d.event.unwrap().data["n"], 1);
        assert!((d.waited_ms - 300.0).abs() < 1.0);
        assert_eq!(c.waits_open(), 0);
    }

    #[test]
    fn element_wait_is_checked_once_per_frame_and_never_on_events() {
        let mut c = Core::new();
        let t = Instant::now();
        assert!(c.wait(
            1,
            Cond::Text {
                test_id: "s".into(),
                text: "done".into(),
            },
            t,
        ));
        c.emit("e", json!({}), t);
        frame(&mut c, &[node("s", "running")], t);
        frame(&mut c, &[node("s", "done")], t);
        let d = done(&c.take_out()[0]);
        assert_eq!((d.evals, d.relevant, d.frames, d.events), (3, 2, 2, 1));
    }

    #[test]
    fn event_wait_ignores_events_before_after() {
        let mut c = Core::new();
        let t = Instant::now();
        c.emit("job.done", json!({}), t);
        let after = c.seq();
        c.wait(
            1,
            Cond::Event {
                event: "job.done".into(),
                after,
            },
            t,
        );
        assert!(c.take_out().is_empty());
        c.emit("job.done", json!({}), t);
        assert_eq!(c.take_out().len(), 1);
    }

    #[test]
    fn event_log_is_bounded() {
        let mut c = Core::new();
        let t = Instant::now();
        for _ in 0..EVENT_LOG + 10 {
            c.emit("e", json!({}), t);
        }
        assert_eq!(c.events().count(), EVENT_LOG);
        assert_eq!(c.events().next().unwrap().seq, 11);
    }

    #[test]
    fn expire_fails_open_wait_once() {
        let mut c = Core::new();
        let t = Instant::now();
        c.wait(
            3,
            Cond::Exists {
                test_id: "x".into(),
                exists: true,
            },
            t,
        );
        c.expire(3, t + Duration::from_millis(50));
        c.expire(3, t + Duration::from_millis(60));
        let out = c.take_out();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].err.as_ref().unwrap().code, "timeout");
        // An answered wait is not failed by its deadline later.
        frame(&mut c, &[node("x", "")], t);
        c.wait(
            4,
            Cond::Exists {
                test_id: "x".into(),
                exists: true,
            },
            t,
        );
        c.expire(4, t);
        let out = c.take_out();
        assert_eq!(out.len(), 1);
        assert!(out[0].ok);
    }

    #[test]
    fn exists_false_waits_for_element_to_go() {
        let mut c = Core::new();
        let t = Instant::now();
        frame(&mut c, &[node("x", "")], t);
        c.wait(
            1,
            Cond::Exists {
                test_id: "x".into(),
                exists: false,
            },
            t,
        );
        assert!(c.take_out().is_empty());
        frame(&mut c, &[], t);
        assert!(c.take_out()[0].ok);
    }

    #[test]
    fn a_flood_of_other_events_is_counted_but_never_checks() {
        let mut c = Core::new();
        let t = Instant::now();
        c.wait(
            1,
            Cond::Event {
                event: "job.done".into(),
                after: 0,
            },
            t,
        );
        for _ in 0..50 {
            c.emit("tick", json!({}), t);
        }
        c.emit("job.done", json!({}), t);
        let d = done(&c.take_out()[0]);
        assert_eq!((d.evals, d.relevant, d.events), (2, 1, 51));
    }

    #[test]
    fn polling_breaks_the_evals_equation() {
        let mut c = Core::new();
        let t = Instant::now();
        c.wait(
            1,
            Cond::Event {
                event: "e".into(),
                after: 0,
            },
            t,
        );
        for _ in 0..10 {
            c.poll(t);
        }
        c.emit("e", json!({}), t);
        let d = done(&c.take_out()[0]);
        assert_eq!((d.relevant, d.evals), (1, 12));
        assert_ne!(d.evals, 1 + d.relevant);
    }

    #[test]
    fn island_replies_are_routed_shifted_and_expire() {
        let mut c = Core::new();
        c.island_origin = (0.0, 40.0);
        let t = Instant::now();
        c.island_sent(
            5,
            IslandCall {
                re: 11,
                shift_rects: true,
            },
        );
        c.island_sent(
            6,
            IslandCall {
                re: 12,
                shift_rects: false,
            },
        );
        c.island_sent(
            7,
            IslandCall {
                re: 13,
                shift_rects: false,
            },
        );
        c.island_reply(
            5,
            true,
            Some(json!([{"tag": "button", "rect": [1.0, 2.0, 3.0, 4.0]}])),
            None,
        );
        c.island_reply(6, false, None, Some("no element #x".into()));
        c.island_reply(99, true, None, None); // stray: ignored
        c.expire(13, t);
        c.island_reply(7, true, None, None); // after its deadline: ignored
        let out = c.take_out();
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].re, 11);
        assert_eq!(
            out[0].r.as_ref().unwrap()[0]["rect"],
            json!([1.0, 42.0, 3.0, 4.0])
        );
        assert_eq!(out[1].err.as_ref().unwrap().msg, "no element #x");
        assert_eq!(
            (out[2].re, out[2].err.as_ref().unwrap().code.as_str()),
            (13, "island_timeout")
        );
        assert_eq!(c.island_calls_open(), 0);
    }

    #[test]
    fn rate_drop_fails_every_call_in_flight_by_name() {
        let mut c = Core::new();
        c.island_sent(
            1,
            IslandCall {
                re: 20,
                shift_rects: false,
            },
        );
        c.island_sent(
            2,
            IslandCall {
                re: 21,
                shift_rects: false,
            },
        );
        c.eval_sent(22, 777);
        c.rate_dropped();
        let out = c.take_out();
        assert_eq!(
            out.iter().map(|r| r.re).collect::<Vec<_>>(),
            vec![20, 21, 22]
        );
        assert!(
            out.iter()
                .all(|r| r.err.as_ref().unwrap().code == "rate_limited")
        );
        assert_eq!(c.island_calls_open(), 0);
    }

    #[test]
    fn eval_answers_need_the_exact_nonce() {
        let mut c = Core::new();
        c.eval_sent(20, 9_000_000_001);
        c.eval_sent(21, 9_000_000_002);
        // A hostile page guessing small ids gets nothing.
        for id in 0..2000u64 {
            assert!(!c.eval_result(&json!({"id": id, "ok": true, "value": "FORGED"})));
        }
        assert!(c.take_out().is_empty());
        assert!(c.eval_result(&json!({"id": 9_000_000_002u64, "ok": false, "error": "boom"})));
        assert!(c.eval_result(&json!({"id": 9_000_000_001u64, "ok": true, "value": {"x": 3}})));
        assert!(!c.eval_result(&json!({"id": 9_000_000_001u64, "ok": true, "value": 1}))); // once
        let out = c.take_out();
        assert_eq!((out[0].re, out[0].ok), (21, false));
        assert_eq!(out[1].r.as_ref().unwrap()["x"], 3);
    }

    #[cfg(feature = "automation")]
    #[test]
    fn nonces_differ_and_fit_javascript() {
        let a = nonce();
        let b = nonce();
        assert_ne!(a, b);
        assert!(a < (1 << 53) && b < (1 << 53));
        let s = eval_script(a, "return 1+2");
        assert!(s.contains(&format!("evalResult({a},")));
        assert!(s.contains("return 1+2\n"));
    }
}
