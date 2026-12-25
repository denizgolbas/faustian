//! The app side of the driver, without any GUI: what the last frame drew, what the app said
//! happened, the waits, and the island calls in flight. The GUI feeds it and sends what it
//! returns; every method is a plain function of its inputs, so all of it is tested here.
//!
//! Waits are woken, never polled. A wait is checked once when it is made, then once each time
//! the app calls [`Core::end_frame`] (a frame was drawn) or [`Core::emit`] (an app event).
//! Its only timer is the deadline, which the GUI arms once per wait ([`Core::expire`]).
//! [`WaitDone::evals`] and [`WaitDone::wakes`] make that visible: without polling,
//! `evals == 1 + wakes` exactly.

use std::{collections::HashMap, time::Instant};

use serde_json::{Value, json};

use crate::{
    mutate::{self, Mutation},
    proto::{Cond, Event, Node, Response, WaitDone},
};

/// The app's request id on the driver connection.
pub type ReqId = u64;

struct Wait {
    re: ReqId,
    cond: Cond,
    since: Instant,
    evals: u32,
    wakes_at_start: u64,
}

/// An island call in flight: what to do with the page's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandCall {
    /// Answer `re` with the page's reply body; for `query`, shift rects into window coords.
    Plain { re: ReqId, shift_rects: bool },
}

#[derive(Default)]
pub struct Core {
    frame: u64,
    nodes: Vec<Node>,
    building: Vec<Node>,
    events: Vec<Event>,
    seq: u64,
    waits: Vec<Wait>,
    /// Frames drawn plus events emitted, since start.
    wakes: u64,
    /// Bridge request id → driver call.
    island_calls: HashMap<u32, IslandCall>,
    /// `island.eval` id → driver call.
    evals_out: HashMap<u32, ReqId>,
    next_eval: u32,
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

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Called by each tagged element while a frame is prepainted.
    pub fn record(&mut self, node: Node) {
        self.building.push(node);
    }

    /// Called once a frame has been painted: its elements become the current ones.
    pub fn end_frame(&mut self, now: Instant) {
        self.frame += 1;
        self.nodes = std::mem::take(&mut self.building);
        if mutate::on(Mutation::NoWake) {
            return;
        }
        self.wakes += 1;
        self.check_waits(now);
    }

    /// The app says `name` happened.
    pub fn emit(&mut self, name: &str, data: Value, now: Instant) {
        self.seq += 1;
        self.events.push(Event {
            seq: self.seq,
            name: name.into(),
            data,
        });
        if mutate::on(Mutation::NoWake) {
            return;
        }
        self.wakes += 1;
        self.check_waits(now);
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

    /// `wait_for`: answers at once if the condition already holds, otherwise keeps it until a
    /// frame or an event makes it true, or [`Core::expire`] ends it.
    pub fn wait(&mut self, re: ReqId, cond: Cond, now: Instant) {
        self.waits.push(Wait {
            re,
            cond,
            since: now,
            evals: 0,
            wakes_at_start: self.wakes,
        });
        let i = self.waits.len() - 1;
        if let Some(done) = self.check(i, now) {
            let w = self.waits.remove(i);
            self.out.push(Response::ok(w.re, json!(done)));
        }
    }

    /// The `poll-wait` fault: check every wait without a wake-up.
    pub fn poll(&mut self, now: Instant) {
        self.check_waits(now);
    }

    /// The deadline of wait `re` passed. No-op if it already ended.
    pub fn expire(&mut self, re: ReqId, now: Instant) {
        if let Some(i) = self.waits.iter().position(|w| w.re == re) {
            let w = self.waits.remove(i);
            let msg = format!(
                "{:?} not met in {:.0} ms ({} checks, {} wake-ups)",
                w.cond,
                now.saturating_duration_since(w.since).as_secs_f64() * 1e3,
                w.evals,
                self.wakes - w.wakes_at_start
            );
            self.out.push(Response::err(re, "timeout", msg));
        }
    }

    pub fn waits_open(&self) -> usize {
        self.waits.len()
    }

    fn check_waits(&mut self, now: Instant) {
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
        hit.then(|| WaitDone {
            evals: w.evals,
            wakes: (self.wakes - w.wakes_at_start) as u32,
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
        let Some(IslandCall::Plain {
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
        if shift_rects {
            shift(&mut body, self.island_origin);
        }
        self.out.push(Response::ok(req, body));
    }

    /// A new `island.eval` id for request `re`.
    pub fn eval_sent(&mut self, re: ReqId) -> u32 {
        self.next_eval += 1;
        self.evals_out.insert(self.next_eval, re);
        self.next_eval
    }

    /// The page's `drv.evalResult {id, ok, value?, error?}`.
    pub fn eval_result(&mut self, b: &Value) {
        let Some(id) = b["id"].as_u64() else { return };
        let Some(re) = self.evals_out.remove(&(id as u32)) else {
            return;
        };
        if b["ok"] == true {
            self.out.push(Response::ok(re, b["value"].clone()));
        } else {
            let msg = b["error"].as_str().unwrap_or("error").to_string();
            self.out.push(Response::err(re, "js", msg));
        }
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

/// The script that runs `js` as the body of an async function in the island and sends the
/// outcome back over the bridge as `drv.evalResult`. It goes in through the same host → page
/// path as every bridge envelope (wry's `evaluate_script`); the page's CSP forbids `eval`, so
/// this is the only way to run new code there, and only automation builds have it.
#[cfg(feature = "automation")]
pub fn eval_script(id: u32, js: &str) -> String {
    // `js` is placed as code on purpose (that is what island.eval is); the id is a number.
    format!(
        "(async()=>{{let ok=true,value,error;try{{value=await (async()=>{{{js}\n}})();}}\
         catch(e){{ok=false;error=String(e&&e.message||e);}}\
         window.__faustianDriver&&window.__faustianDriver.evalResult({id},ok,value,error);}})();"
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
        c.end_frame(t);
        assert_eq!(c.query(&json!({})).len(), 1);
    }

    #[test]
    fn wait_already_true_answers_at_once_with_one_check() {
        let mut c = Core::new();
        let t = Instant::now();
        frame(&mut c, &[node("a", "x")], t);
        c.wait(
            1,
            Cond::Text {
                test_id: "a".into(),
                text: "x".into(),
            },
            t,
        );
        let out = c.take_out();
        assert_eq!(out.len(), 1);
        let done: WaitDone = serde_json::from_value(out[0].r.clone().unwrap()).unwrap();
        assert_eq!((done.evals, done.wakes), (1, 0));
    }

    #[test]
    fn wait_is_checked_once_per_wake_and_never_otherwise() {
        let mut c = Core::new();
        let t = Instant::now();
        c.wait(
            7,
            Cond::Event {
                event: "job.done".into(),
                after: 0,
            },
            t,
        );
        assert!(c.take_out().is_empty());
        // Time passing alone does nothing: there is no timer to wake the wait.
        for _ in 0..3 {
            frame(&mut c, &[], t);
        }
        c.emit("other", json!({}), t);
        assert!(c.take_out().is_empty());
        c.emit("job.done", json!({"n": 1}), t + Duration::from_millis(300));
        let out = c.take_out();
        let done: WaitDone = serde_json::from_value(out[0].r.clone().unwrap()).unwrap();
        assert_eq!(done.wakes, 5);
        assert_eq!(done.evals, 1 + done.wakes);
        assert_eq!(done.event.unwrap().data["n"], 1);
        assert!((done.waited_ms - 300.0).abs() < 1.0);
        assert_eq!(c.waits_open(), 0);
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
    fn polling_breaks_the_evals_equation() {
        // What the `poll-wait` fault does, seen from the numbers the scenario checks.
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
        let done: WaitDone = serde_json::from_value(c.take_out()[0].r.clone().unwrap()).unwrap();
        assert_eq!(done.wakes, 1);
        assert_eq!(done.evals, 12);
        assert_ne!(done.evals, 1 + done.wakes);
    }

    #[test]
    fn island_replies_are_routed_and_shifted() {
        let mut c = Core::new();
        c.island_origin = (0.0, 40.0);
        c.island_sent(
            5,
            IslandCall::Plain {
                re: 11,
                shift_rects: true,
            },
        );
        c.island_sent(
            6,
            IslandCall::Plain {
                re: 12,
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
        let out = c.take_out();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].re, 11);
        assert_eq!(
            out[0].r.as_ref().unwrap()[0]["rect"],
            json!([1.0, 42.0, 3.0, 4.0])
        );
        assert_eq!(out[1].re, 12);
        assert_eq!(out[1].err.as_ref().unwrap().msg, "no element #x");
        assert_eq!(c.island_calls_open(), 0);
    }

    #[test]
    fn eval_results_are_routed() {
        let mut c = Core::new();
        let a = c.eval_sent(20);
        let b = c.eval_sent(21);
        c.eval_result(&json!({"id": b, "ok": false, "error": "boom"}));
        c.eval_result(&json!({"id": a, "ok": true, "value": {"x": 3}}));
        c.eval_result(&json!({"id": a, "ok": true, "value": 1})); // twice: ignored
        let out = c.take_out();
        assert_eq!(out.len(), 2);
        assert_eq!((out[0].re, out[0].ok), (21, false));
        assert_eq!(out[1].r.as_ref().unwrap()["x"], 3);
        #[cfg(feature = "automation")]
        {
            let s = eval_script(a, "return 1+2");
            assert!(s.contains("evalResult(1,"));
            assert!(s.contains("return 1+2\n"));
        }
    }
}
