//! The spike's scenario: one run of every driver call against the demo app, as named checks.
//! The report always lists every check; a check after a failed step still runs on its own.
//! Every check has a time limit ([`limit`]): a step that only ends because some deadline
//! rescued it fails, it never looks like a pass.

use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    client::Client,
    proto::{Fail, Node, WaitDone},
};

/// Every check, in order. `ci/mutations.sh` names them.
pub const CHECKS: [&str; 22] = [
    "connect",
    "island attached",
    "query native by test_id",
    "query native by role",
    "native click",
    "wait_for app event without polling",
    "wait_for does not block other calls",
    "native type",
    "native key",
    "island query",
    "island type",
    "island click reaches host over bridge",
    "wait right after input answers at once",
    "island wait_for without polling",
    "island eval",
    "island eval error",
    "island call without an answer fails by name",
    "island eval ignores blind answers",
    "bridge rate limit surfaces as error",
    "wait_for timeout",
    "unknown element refused",
    "quit",
];

/// The demo app's delayed job (`top.start`): 300 ms on the app's own clock.
pub const JOB_MS: f64 = 300.0;
/// Height of the native top bar; the island starts below it.
pub const TOP_BAR: f32 = 48.0;

const CALL: Duration = Duration::from_secs(20);
const WAIT: u64 = 10_000;
const LATENCY_SAMPLES: usize = 50;
/// Rounds of the back-to-back check.
const BACK_TO_BACK: usize = 5;
/// Calls sent at once by the rate-limit check: over the bridge's 500 page messages a second.
const BURST: usize = 700;

/// Each check's time limit, ms. Far above a normal run (see the reports), far below the
/// 10 s deadlines inside the app, so a check rescued by a deadline fails here.
pub fn limit(name: &str) -> f64 {
    match name {
        "island attached" => 30_000.0,
        "query native by test_id" => 5_000.0,
        "island query" => 10_000.0,
        "bridge rate limit surfaces as error" => 15_000.0,
        "quit" => 15_000.0,
        _ => 2_500.0,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub pass: bool,
    pub ms: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Latency {
    pub n: usize,
    pub min: f64,
    pub median: f64,
    pub p95: f64,
    pub max: f64,
}

impl Latency {
    pub fn of(mut ms: Vec<f64>) -> Self {
        if ms.is_empty() {
            return Self::default();
        }
        ms.sort_by(f64::total_cmp);
        let at = |p: f64| ms[((ms.len() - 1) as f64 * p).round() as usize];
        Self {
            n: ms.len(),
            min: ms[0],
            median: at(0.5),
            p95: at(0.95),
            max: ms[ms.len() - 1],
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Numbers {
    /// Runner start → app's hello on the socket (app start, window, connect).
    pub connect_ms: f64,
    /// Runner start → `island.attached` event (page loaded, hello, driver.js injected).
    pub attached_ms: f64,
    /// `query` round trips, runner ↔ app, with the app idle.
    pub query: Latency,
    /// `island.query` round trips, runner ↔ app ↔ page.
    pub island_query: Latency,
    /// The native wait_for of the delayed job (an event wait): checks, app events and frames
    /// while it waited.
    pub wait_evals: u32,
    pub wait_events: u32,
    pub wait_frames: u32,
    pub wait_ms: f64,
    /// The native wait_for on a label's text (an element wait) while another call ran.
    pub text_wait_evals: u32,
    pub text_wait_frames: u32,
    pub text_wait_ms: f64,
    /// The page's wait_for: checks, DOM changes and input events while it waited.
    pub island_wait_evals: u32,
    pub island_wait_changes: u32,
    pub island_wait_ms: f64,
    /// The slowest round of input + wait sent back to back.
    pub back_to_back_max_ms: f64,
    /// The burst over the bridge's rate limit: answered, rate_limited, other errors.
    pub burst_ok: u32,
    pub burst_rate_limited: u32,
    pub burst_other: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub os: String,
    pub arch: String,
    pub mutate: Option<String>,
    pub checks: Vec<Check>,
    pub numbers: Numbers,
}

impl Report {
    pub fn new(mutate: Option<String>) -> Self {
        Self {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            mutate,
            checks: vec![],
            numbers: Numbers::default(),
        }
    }

    pub fn passed(&self) -> usize {
        self.checks.iter().filter(|c| c.pass).count()
    }

    pub fn all_pass(&self) -> bool {
        self.checks.len() == CHECKS.len() && self.checks.iter().all(|c| c.pass)
    }

    pub fn check(&self, name: &str) -> Option<&Check> {
        self.checks.iter().find(|c| c.name == name)
    }

    /// Records one check; `f` returns `Ok(detail)` or `Err(detail)`.
    pub fn run(&mut self, name: &str, f: impl FnOnce(&mut Numbers) -> Result<String, String>) {
        debug_assert!(CHECKS.contains(&name), "{name}");
        let t = Instant::now();
        let r = f(&mut self.numbers);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        let max = limit(name);
        let (pass, detail) = match r {
            Ok(d) if ms > max => (
                false,
                format!("{d}; took {ms:.0} ms, over its {max:.0} ms limit"),
            ),
            Ok(d) => (true, d),
            Err(d) => (false, d),
        };
        println!(
            "{} {name} ({ms:.1} ms){}",
            if pass { "PASS" } else { "FAIL" },
            if detail.is_empty() {
                String::new()
            } else {
                format!(": {detail}")
            }
        );
        self.checks.push(Check {
            name: name.into(),
            pass,
            ms,
            detail,
        });
    }

    /// Adds a failed entry for every check not run (the app never connected, for one).
    pub fn fill_missing(&mut self, why: &str) {
        for name in CHECKS {
            if self.check(name).is_none() {
                self.checks.push(Check {
                    name: name.into(),
                    pass: false,
                    ms: 0.0,
                    detail: why.into(),
                });
            }
        }
    }
}

fn f(e: Fail) -> String {
    format!("{}: {}", e.code, e.msg)
}

fn nodes(v: Value) -> Result<Vec<Node>, String> {
    serde_json::from_value(v).map_err(|e| e.to_string())
}

fn wait_done(v: Value) -> Result<WaitDone, String> {
    serde_json::from_value(v).map_err(|e| e.to_string())
}

fn wait(c: &Client, cond: Value) -> Result<WaitDone, String> {
    c.call("wait_for", json!({"cond": cond, "timeout_ms": WAIT}), CALL)
        .map_err(f)
        .and_then(wait_done)
}

/// Runs every check after `connect` (the caller records that one). `exited(limit)` waits up to
/// `limit` for the app's process to end and says how (`Err` if it is still running or did not
/// exit 0).
pub fn run(
    c: &Client,
    report: &mut Report,
    started: Instant,
    exited: &mut dyn FnMut(Duration) -> Result<String, String>,
) {
    report.run("island attached", |n| {
        wait(c, json!({"event": "island.attached"}))?;
        n.attached_ms = started.elapsed().as_secs_f64() * 1e3;
        Ok(format!("{:.0} ms after start", n.attached_ms))
    });

    report.run("query native by test_id", |n| {
        let mut ms = vec![];
        let mut last = vec![];
        for _ in 0..LATENCY_SAMPLES {
            let t = Instant::now();
            last = nodes(
                c.call("query", json!({"test_id": "top.start"}), CALL)
                    .map_err(f)?,
            )?;
            ms.push(t.elapsed().as_secs_f64() * 1e3);
        }
        n.query = Latency::of(ms);
        match last.as_slice() {
            [b] if b.text == "Start"
                && b.role == "button"
                && b.bounds[2] > 0.0
                && b.bounds[3] > 0.0 =>
            {
                Ok(format!("bounds {:?}", b.bounds))
            }
            other => Err(format!("got {other:?}")),
        }
    });

    report.run("query native by role", |_| {
        let all = nodes(
            c.call("query", json!({"role": "button"}), CALL)
                .map_err(f)?,
        )?;
        let ids: Vec<_> = all.iter().map(|n| n.test_id.as_str()).collect();
        if ids.contains(&"top.start") && !ids.contains(&"top.status") {
            Ok(format!("{ids:?}"))
        } else {
            Err(format!("{ids:?}"))
        }
    });

    // The click starts the app's delayed job; its event is waited for in the next check.
    let mut after = 0;
    report.run("native click", |_| {
        let r = c
            .call("click", json!({"test_id": "top.start"}), CALL)
            .map_err(f)?;
        after = r["seq"].as_u64().unwrap_or(0);
        let d = wait(c, json!({"test_id": "top.count", "text": "1"}))?;
        Ok(format!(
            "clicked at ({}, {}); count 1 at frame {}",
            r["x"], r["y"], d.frame
        ))
    });

    report.run("wait_for app event without polling", |n| {
        let w = c.send(
            "wait_for",
            json!({"cond": {"event": "job.done", "after": after}, "timeout_ms": WAIT}),
        );
        let d = w.wait(CALL).map_err(f).and_then(wait_done)?;
        n.wait_evals = d.evals;
        n.wait_events = d.events;
        n.wait_frames = d.frames;
        n.wait_ms = d.waited_ms;
        let detail = format!(
            "waited {:.1} ms, {} checks for {} app events; {} frames meanwhile",
            d.waited_ms, d.evals, d.events, d.frames
        );
        // The job takes JOB_MS on the app's clock; the click came first, so most of it is left.
        if d.waited_ms < JOB_MS * 0.5 {
            return Err(format!("{detail}: returned before the job could finish"));
        }
        // Checks equal the app events that could change the condition (`job.done` only):
        // no other wake-up.
        if d.evals != 1 + d.relevant {
            return Err(format!(
                "{detail}: checked without a matching app event (polling)"
            ));
        }
        // In this step the app emits exactly one event (`job.done`); one more at most. A flood
        // of other or synthetic events (a poller through events) is red.
        if d.events > 2 {
            return Err(format!(
                "{detail}: app events without a cause (a poller through events)"
            ));
        }
        // Nothing else draws while the job runs: the status frame and the done frame, at most
        // a couple more. A redraw timer shows here.
        if d.frames > 4 {
            return Err(format!(
                "{detail}: frames without a cause (a redraw poller)"
            ));
        }
        let status = wait(c, json!({"test_id": "top.status", "text": "done 1"}));
        status.map(|_| detail)
    });

    // An element wait (woken by frames only) while another call is answered.
    report.run("wait_for does not block other calls", |n| {
        c.call("click", json!({"test_id": "top.start"}), CALL)
            .map_err(f)?;
        let w = c.send(
            "wait_for",
            json!({"cond": {"test_id": "top.status", "text": "done 2"}, "timeout_ms": WAIT}),
        );
        let t = Instant::now();
        c.call("query", json!({"test_id": "top.count"}), CALL)
            .map_err(f)?;
        let q_ms = t.elapsed().as_secs_f64() * 1e3;
        let d = w.wait(CALL).map_err(f).and_then(wait_done)?;
        n.text_wait_evals = d.evals;
        n.text_wait_frames = d.frames;
        n.text_wait_ms = d.waited_ms;
        let detail = format!(
            "query answered in {q_ms:.1} ms; the wait ended after {:.1} ms, {} checks for {} frames",
            d.waited_ms, d.evals, d.frames
        );
        if q_ms >= d.waited_ms / 2.0 {
            return Err(format!("{detail}: the query waited for the wait"));
        }
        if d.waited_ms < JOB_MS * 0.5 {
            return Err(format!("{detail}: returned before the job could finish"));
        }
        if d.evals != 1 + d.relevant || d.relevant != d.frames {
            return Err(format!("{detail}: checked without a frame (polling)"));
        }
        if d.frames > 6 {
            return Err(format!("{detail}: frames without a cause (a redraw poller)"));
        }
        Ok(detail)
    });

    const TYPED: &str = "Merhaba ş1";
    report.run("native type", |_| {
        c.call("type", json!({"test_id": "top.input", "text": TYPED}), CALL)
            .map_err(f)?;
        let d = wait(c, json!({"test_id": "top.input", "text": TYPED}))?;
        let n = nodes(
            c.call("query", json!({"test_id": "top.input"}), CALL)
                .map_err(f)?,
        )?;
        match n.first() {
            Some(n) if n.focused => Ok(format!("{TYPED:?} at frame {}, focused", d.frame)),
            other => Err(format!("not focused: {other:?}")),
        }
    });

    report.run("native key", |_| {
        let r = c
            .call("key", json!({"keys": "backspace"}), CALL)
            .map_err(f)?;
        let want: String = TYPED.chars().take(TYPED.chars().count() - 1).collect();
        wait(c, json!({"test_id": "top.input", "text": want}))?;
        Ok(format!("handled {}", r["handled"]))
    });

    report.run("island query", |n| {
        let mut ms = vec![];
        let mut last = Value::Null;
        for _ in 0..LATENCY_SAMPLES {
            let t = Instant::now();
            last = c
                .call("island.query", json!({"selector": "#go"}), CALL)
                .map_err(f)?;
            ms.push(t.elapsed().as_secs_f64() * 1e3);
        }
        n.island_query = Latency::of(ms);
        let el = &last[0];
        if last.as_array().map(Vec::len) != Some(1) || el["text"] != "Selam" {
            return Err(format!("got {last}"));
        }
        // Exact: window rect = the page's own rect + the island's origin in the window.
        let tree = c.call("tree", json!({}), CALL).map_err(f)?;
        let origin = num2(&tree["island_origin"]).ok_or(format!("no origin in {tree}"))?;
        let page = c
            .call(
                "island.eval",
                json!({"js": "const r = document.querySelector('#go').getBoundingClientRect(); return [r.x, r.y];"}),
                CALL,
            )
            .map_err(f)?;
        let page = num2(&page).ok_or(format!("page rect {page}"))?;
        let win = num2(&el["rect"]).ok_or(format!("rect {}", el["rect"]))?;
        let detail = format!(
            "#go at {win:?} in the window = page {page:?} + island origin {origin:?}"
        );
        let close = |a: f64, b: f64| (a - b).abs() < 0.5;
        if close(win[0], page[0] + origin[0])
            && close(win[1], page[1] + origin[1])
            && close(origin[1], TOP_BAR as f64)
        {
            Ok(detail)
        } else {
            Err(format!("{detail}: not shifted exactly"))
        }
    });

    report.run("island type", |_| {
        let r = c
            .call(
                "island.type",
                json!({"selector": "#name", "text": "Dünya"}),
                CALL,
            )
            .map_err(f)?;
        let q = c
            .call("island.query", json!({"selector": "#name"}), CALL)
            .map_err(f)?;
        // #echo follows #name on `input` events only: typing must fire them, as a user would.
        let echo = c
            .call("island.query", json!({"selector": "#echo"}), CALL)
            .map_err(f)?;
        if r["value"] == "Dünya" && q[0]["value"] == "Dünya" && echo[0]["text"] == "Dünya" {
            Ok("value and the page's input listener".into())
        } else {
            Err(format!("typed {r}, query {q}, echo {echo}"))
        }
    });

    report.run("island click reaches host over bridge", |_| {
        c.call("island.click", json!({"selector": "#go"}), CALL)
            .map_err(f)?;
        let d = wait(c, json!({"event": "island.greet"}))?;
        wait(
            c,
            json!({"test_id": "top.island", "text": "Merhaba, Dünya"}),
        )?;
        Ok(format!(
            "demo.greet {} → native label",
            d.event.map(|e| e.data).unwrap_or_default()
        ))
    });

    // Review B1: input and a wait sent back to back, with no older wait pending (so no older
    // deadline can wake the app). A frame the window defers and nobody asks for again leaves
    // the wait open until its 3 s deadline; here every round must answer within 300 ms.
    report.run("wait right after input answers at once", |n| {
        let mut worst: f64 = 0.0;
        for i in 1..=BACK_TO_BACK {
            let t = Instant::now();
            let a = c.send("click", json!({"test_id": "top.input"}));
            let b = c.send("island.type", json!({"selector": "#name", "text": i.to_string()}));
            let k = c.send("island.click", json!({"selector": "#go"}));
            let want = format!("Merhaba, Dünya{}", (1..=i).map(|j| j.to_string()).collect::<String>());
            let w = c.send(
                "wait_for",
                json!({"cond": {"test_id": "top.island", "text": want}, "timeout_ms": 3000}),
            );
            let d = w.wait(CALL).map_err(f).and_then(wait_done);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            for p in [a, b, k] {
                p.wait(CALL).map_err(|e| format!("round {i}: {}", f(e)))?;
            }
            let d = d.map_err(|e| format!("round {i} after {ms:.0} ms: {e}"))?;
            worst = worst.max(ms);
            if ms > 300.0 {
                return Err(format!(
                    "round {i}: {want:?} after {ms:.0} ms ({} frames): a deferred frame nobody redrew",
                    d.frames
                ));
            }
        }
        n.back_to_back_max_ms = worst;
        Ok(format!("{BACK_TO_BACK} rounds, slowest {worst:.1} ms"))
    });

    report.run("island wait_for without polling", |n| {
        c.call("island.click", json!({"selector": "#later"}), CALL)
            .map_err(f)?;
        let r = c
            .call(
                "island.wait_for",
                json!({"selector": "#late", "text": "ok", "timeout_ms": WAIT}),
                CALL,
            )
            .map_err(f)?;
        let evals = r["evals"].as_u64().unwrap_or(0) as u32;
        let changes = r["changes"].as_u64().unwrap_or(u64::MAX) as u32;
        let ms = r["waited_ms"].as_f64().unwrap_or(0.0);
        n.island_wait_evals = evals;
        n.island_wait_changes = changes;
        n.island_wait_ms = ms;
        let detail = format!("waited {ms:.1} ms, {evals} checks for {changes} DOM changes");
        // A 300 ms page timer: one check at the start, then one per DOM change or input event,
        // and the one change that ends it (a couple more at most).
        if !(JOB_MS * 0.5..=1000.0).contains(&ms) {
            return Err(format!("{detail}: not the page's 300 ms timer"));
        }
        if evals != 1 + changes {
            return Err(format!("{detail}: checked without a DOM change (polling)"));
        }
        // The page's timer changes #late once; one more at most. A poller that counts its own
        // polls as changes is red here.
        if changes > 2 {
            return Err(format!(
                "{detail}: DOM changes without a cause (a counting poller)"
            ));
        }
        Ok(detail)
    });

    report.run("island eval", |_| {
        let v = c
            .call(
                "island.eval",
                json!({"js": "await null; return document.title + ':' + (1 + 2) + ':' + typeof window.__faustianTest;"}),
                CALL,
            )
            .map_err(f)?;
        if v == "T-0.1 ada:3:object" { Ok(format!("{v}")) } else { Err(format!("{v}")) }
    });

    report.run("island eval error", |_| {
        match c.call(
            "island.eval",
            json!({"js": "throw new Error('boom')"}),
            CALL,
        ) {
            Err(e) if e.code == "js" && e.msg.contains("boom") => Ok(e.msg),
            other => Err(format!("{other:?}")),
        }
    });

    // A page that never answers: the app's own deadline ends the call by name.
    report.run("island call without an answer fails by name", |_| {
        let t = Instant::now();
        let r = c
            .send(
                "island.eval",
                json!({"js": "await new Promise(() => {});", "deadline_ms": 300}),
            )
            .wait(Duration::from_secs(3));
        let ms = t.elapsed().as_secs_f64() * 1e3;
        match r {
            Err(e) if e.code == "island_timeout" && (250.0..2000.0).contains(&ms) => {
                Ok(format!("after {ms:.0} ms: {}", e.msg))
            }
            other => Err(format!("after {ms:.0} ms: {other:?}")),
        }
    });

    // A page that answers evals it was never sent (guessed ids) and tries to swap the
    // driver's object: blind answers are ignored. This is all it shows: the driver script runs
    // in the page's own JS world, so a page that wraps the message path (`JSON.stringify`,
    // `postMessage`) sees the nonce and can rewrite any island answer (see the report).
    report.run("island eval ignores blind answers", |_| {
        let v = c
            .call("island.eval", json!({"js": FORGE_JS}), CALL)
            .map_err(f)?;
        let after = c
            .call("island.eval", json!({"js": "return 'after';"}), CALL)
            .map_err(f)?;
        if v == "real:fixed" && after == "after" {
            Ok("67 blind answers ignored; the driver object cannot be swapped".into())
        } else {
            Err(format!("got {v}, then {after}"))
        }
    });

    report.run("bridge rate limit surfaces as error", |n| {
        let calls: Vec<_> = (0..BURST)
            .map(|_| c.send("island.query", json!({"selector": "#go"})))
            .collect();
        let deadline = Instant::now() + Duration::from_secs(14);
        let (mut ok, mut rl, mut other, mut first_other) = (0, 0, 0, None);
        for p in calls {
            match p.wait(deadline.saturating_duration_since(Instant::now())) {
                Ok(_) => ok += 1,
                Err(e) if e.code == "rate_limited" => rl += 1,
                Err(e) => {
                    other += 1;
                    first_other.get_or_insert(f(e));
                }
            }
        }
        n.burst_ok = ok;
        n.burst_rate_limited = rl;
        n.burst_other = other;
        let detail =
            format!("{BURST} calls at once: {ok} answered, {rl} rate_limited, {other} other");
        if ok + rl == BURST as u32 && rl > 0 {
            Ok(detail)
        } else {
            Err(format!("{detail} (first other: {first_other:?})"))
        }
    });

    report.run("wait_for timeout", |_| {
        let t = Instant::now();
        let r = c.call(
            "wait_for",
            json!({"cond": {"event": "never"}, "timeout_ms": 300}),
            CALL,
        );
        let ms = t.elapsed().as_secs_f64() * 1e3;
        match r {
            Err(e) if e.code == "timeout" && (250.0..5000.0).contains(&ms) => {
                Ok(format!("after {ms:.0} ms: {}", e.msg))
            }
            other => Err(format!("after {ms:.0} ms: {other:?}")),
        }
    });

    report.run("unknown element refused", |_| {
        match c.call("click", json!({"test_id": "top.nope"}), CALL) {
            Err(e) if e.code == "not_found" => Ok(e.msg),
            other => Err(format!("{other:?}")),
        }
    });

    report.run("quit", |_| {
        c.call("quit", json!({}), CALL).map_err(f)?;
        if !c.wait_closed(Duration::from_secs(5)) {
            return Err("the connection stayed open 5 s after quit".into());
        }
        exited(Duration::from_secs(8)).map(|how| format!("connection closed; {how}"))
    });
}

/// The hostile page's eval: 64 small and 3 large guessed ids, then two ways to swap
/// `__faustianDriver`, then its own answer (`real:fixed` if the swap did not take).
const FORGE_JS: &str = "\
const fb = window.faustianBridge;
for (let i = 0; i < 64; i++) fb.send('drv.evalResult', { id: i, ok: true, value: 'FORGED' });
for (const id of [Number.MAX_SAFE_INTEGER, 2 ** 52, 2 ** 53 - 2]) fb.send('drv.evalResult', { id, ok: true, value: 'FORGED' });
try { window.__faustianDriver = { evalResult() {} }; } catch (e) {}
try { Object.defineProperty(window, '__faustianDriver', { value: { evalResult() {} } }); } catch (e) {}
const d = Object.getOwnPropertyDescriptor(window, '__faustianDriver');
return 'real:' + (d.writable || d.configurable ? 'swappable' : 'fixed');";

fn num2(v: &Value) -> Option<[f64; 2]> {
    Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latency_percentiles() {
        let l = Latency::of((1..=100).map(f64::from).collect());
        assert_eq!((l.min, l.max, l.n), (1.0, 100.0, 100));
        assert_eq!(l.median, 51.0);
        assert_eq!(l.p95, 95.0);
        assert_eq!(Latency::of(vec![]).n, 0);
    }

    #[test]
    fn report_lists_every_check() {
        let mut r = Report::new(None);
        r.run("connect", |_| Ok(String::new()));
        r.fill_missing("never connected");
        assert_eq!(r.checks.len(), CHECKS.len());
        assert_eq!(r.passed(), 1);
        assert!(!r.all_pass());
        assert_eq!(r.check("quit").unwrap().detail, "never connected");
    }

    #[test]
    fn a_pass_over_its_limit_is_a_failure() {
        let mut r = Report::new(None);
        r.run("unknown element refused", |_| {
            // Busy work, not a sleep: the check must take longer than its limit.
            let t = Instant::now();
            while t.elapsed().as_secs_f64() * 1e3 <= limit("unknown element refused") {
                std::hint::spin_loop();
            }
            Ok("fine".into())
        });
        let c = r.check("unknown element refused").unwrap();
        assert!(!c.pass);
        assert!(c.detail.contains("over its"), "{}", c.detail);
    }
}
