//! The spike's scenario: one run of every driver call against the demo app, as named checks.
//! The report always lists every check; a check after a failed step still runs on its own.

use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    client::Client,
    proto::{Fail, Node, WaitDone},
};

/// Every check, in order. `ci/mutations.sh` names them.
pub const CHECKS: [&str; 18] = [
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
    "island wait_for without polling",
    "island eval",
    "island eval error",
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
    /// The native wait_for of the delayed job: checks and wake-ups.
    pub wait_evals: u32,
    pub wait_wakes: u32,
    pub wait_ms: f64,
    pub island_wait_evals: u32,
    pub island_wait_ms: f64,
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
        let (pass, detail) = match r {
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

/// Runs every check after `connect` (the caller records that one).
pub fn run(c: &Client, report: &mut Report, started: Instant) {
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
        n.wait_wakes = d.wakes;
        n.wait_ms = d.waited_ms;
        let detail = format!(
            "waited {:.1} ms, {} checks for {} wake-ups",
            d.waited_ms, d.evals, d.wakes
        );
        // The job takes JOB_MS on the app's clock; the click came first, so most of it is left.
        if d.waited_ms < JOB_MS * 0.5 {
            return Err(format!("{detail}: returned before the job could finish"));
        }
        if d.evals != 1 + d.wakes {
            return Err(format!("{detail}: checked without a wake-up (polling)"));
        }
        let status = wait(c, json!({"test_id": "top.status", "text": "done 1"}));
        status.map(|_| detail)
    });

    report.run("wait_for does not block other calls", |_| {
        let r = c
            .call("click", json!({"test_id": "top.start"}), CALL)
            .map_err(f)?;
        let after = r["seq"].as_u64().unwrap_or(0);
        let w = c.send(
            "wait_for",
            json!({"cond": {"event": "job.done", "after": after}, "timeout_ms": WAIT}),
        );
        let t = Instant::now();
        c.call("query", json!({"test_id": "top.count"}), CALL)
            .map_err(f)?;
        let q_ms = t.elapsed().as_secs_f64() * 1e3;
        let d = w.wait(CALL).map_err(f).and_then(wait_done)?;
        let detail = format!(
            "query answered in {q_ms:.1} ms; the wait ended after {:.1} ms",
            d.waited_ms
        );
        if q_ms < d.waited_ms {
            Ok(detail)
        } else {
            Err(detail)
        }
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
        let y = el["rect"][1].as_f64().unwrap_or(-1.0);
        if last.as_array().map(Vec::len) == Some(1) && el["text"] == "Selam" && y >= TOP_BAR as f64
        {
            Ok(format!("#go at {} (window coords)", el["rect"]))
        } else {
            Err(format!("got {last}"))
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
        if r["value"] == "Dünya" && q[0]["value"] == "Dünya" {
            Ok(String::new())
        } else {
            Err(format!("typed {r}, query {q}"))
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
        let ms = r["waited_ms"].as_f64().unwrap_or(0.0);
        n.island_wait_evals = evals;
        n.island_wait_ms = ms;
        let detail = format!("waited {ms:.1} ms, {evals} checks");
        // A 300 ms page timer; one check at the start, one per DOM change after it.
        if ms >= JOB_MS * 0.5 && (1..=10).contains(&evals) {
            Ok(detail)
        } else {
            Err(detail)
        }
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
        if c.wait_closed(Duration::from_secs(15)) {
            Ok("connection closed".into())
        } else {
            Err("the app did not exit in 15 s".into())
        }
    });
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
}
