//! The bridge test: one script, run by every host against the pages in `assets/bridge-test`.
//!
//! A host loads [`start_url`], feeds every engine callback in as an [`Input`], calls
//! [`BridgeTest::tick`] every few milliseconds, and performs the [`Action`]s it gets back. When
//! [`BridgeTest::finished`] returns a report, the host prints it and exits.
//!
//! Steps, in order:
//! 1. The header-CSP page says `sys.hello`; the host answers `sys.init`; the page sends
//!    `sys.ready` and a `probe.report` of what its CSP let through.
//! 2. 20 × `sys.ping` → `sys.pong`, one at a time (3 s each, plan §4.4).
//! 3. A host request of an unknown type; the page must answer `unknown_type`.
//! 4. `probe.run {step:"requests"}`: the page sends requests (an echo, an unknown type, a
//!    type outside its allow-list, an unknown `sys` type, a bad `sys.hello` body) and four
//!    malformed messages, then `probe.results`.
//! 5. Four attempts to leave the origin: `location.href`, `window.open`, a link click, and
//!    the host's own `load_url`. Each must be cancelled, and the page must still answer a
//!    ping without having reloaded.
//! 6. The host loads the meta-CSP page (same origin, so allowed); it says hello again and
//!    reports its CSP; one more ping. The meta CSP is reported for information; the check is
//!    on the header page, because the header is what the islands use.
//! 7. The host loads the stranger page, on another kind's origin (`faustian-island://stranger/`,
//!    allowed by the test's navigation rule only). It claims to be the bridge kind and sends
//!    `sys.hello`, `probe.report` and a `probe.echo` request; the session must refuse all three
//!    by origin and answer none.
//!
//! The report always lists all 18 checks; a step that was never reached fails its checks.

use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    assets::{STRANGER_KIND, TEST_KIND},
    envelope::{Envelope, ErrorCode},
    origin::{self, Platform},
    session::{Counts, Inbound, Policy, Refusal, Session},
};

pub const PINGS: usize = 20;
pub const PONG_TIMEOUT: Duration = Duration::from_secs(3);
pub const FIRST_PAGE_TIMEOUT: Duration = Duration::from_secs(40);
pub const STEP_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a navigation attempt gets to be cancelled (or to happen) before the liveness ping.
pub const SETTLE: Duration = Duration::from_millis(1500);
pub const OUTSIDE: &str = "https://example.com/";
const ATTEMPTS: [&str; 4] = ["location", "open", "anchor", "host"];
/// Messages the stranger page sends (`assets/stranger/stranger.js`).
const STRANGER_MESSAGES: u32 = 3;

/// The URL a host gives wry's builder for the test.
pub fn start_url() -> String {
    origin::start_url(TEST_KIND, "/index.html")
}

/// The navigation rule while the test runs: the test origin, and the stranger origin the test
/// loads in its last step. Nothing else.
pub fn navigation_allowed(url: &str, platform: Platform) -> bool {
    origin::navigation_allowed(url, TEST_KIND, platform)
        || origin::navigation_allowed(url, STRANGER_KIND, platform)
}

/// Every engine callback the test needs.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// A page → host IPC message, with the URL of the page it came from.
    Message { from: String, raw: String },
    /// The host's navigation handler cancelled a navigation to this URL.
    NavigationDenied(String),
    /// The host's new-window handler refused a window for this URL.
    NewWindowDenied(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Evaluate this script in the page (host → page envelope).
    Post(String),
    /// Load this URL in the island (`load_url`).
    Load(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Page {
    Header,
    Meta,
}

#[derive(Debug)]
enum Phase {
    Page {
        page: Page,
        hello: bool,
        ready: bool,
        report: bool,
    },
    Pings,
    HostUnknown {
        id: u32,
    },
    PageRequests,
    NavSettle {
        i: usize,
    },
    NavAlive {
        i: usize,
    },
    MetaPing,
    Stranger,
    Done,
}

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    pub pass: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NavAttempt {
    pub how: String,
    /// What the host's handlers refused during the attempt: `nav <url>` or `window <url>`.
    pub refused: Vec<String>,
    pub alive: bool,
    pub reloaded: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub pass: bool,
    pub platform: &'static str,
    pub checks: Vec<Check>,
    pub numbers: Value,
    pub csp: Value,
    pub navigations: Vec<NavAttempt>,
    pub counts: Counts,
    pub timeouts: Vec<String>,
}

pub struct BridgeTest {
    session: Session,
    started: Instant,
    phase: Phase,
    deadline: Instant,
    hello_ms: Option<f64>,
    painted_ms: Option<f64>,
    reports: Vec<(Page, Value)>,
    rtts: Vec<Duration>,
    waiting_pong: Option<u32>,
    host_unknown: Option<String>,
    results: Option<Value>,
    counts_before_requests: Counts,
    refused: Vec<String>,
    refused_mark: usize,
    hellos_mark: u32,
    navs: Vec<NavAttempt>,
    meta_loaded_at: Option<Instant>,
    meta_ms: Option<f64>,
    meta_pong: bool,
    /// Messages from the stranger page the session refused by origin.
    stranger_refused: u32,
    /// Messages from the stranger page that got through, by what they became.
    stranger_accepted: Vec<String>,
    timeouts: Vec<String>,
    report: Option<Report>,
}

impl BridgeTest {
    pub fn new(platform: Platform, now: Instant) -> Self {
        Self {
            session: Session::new(Policy::new(TEST_KIND, &["probe"], true), platform),
            started: now,
            phase: Phase::Page {
                page: Page::Header,
                hello: false,
                ready: false,
                report: false,
            },
            deadline: now + FIRST_PAGE_TIMEOUT,
            hello_ms: None,
            painted_ms: None,
            reports: Vec::new(),
            rtts: Vec::new(),
            waiting_pong: None,
            host_unknown: None,
            results: None,
            counts_before_requests: Counts::default(),
            refused: Vec::new(),
            refused_mark: 0,
            hellos_mark: 0,
            navs: Vec::new(),
            meta_loaded_at: None,
            meta_ms: None,
            meta_pong: false,
            stranger_refused: 0,
            stranger_accepted: Vec::new(),
            timeouts: Vec::new(),
            report: None,
        }
    }

    pub fn finished(&self) -> Option<&Report> {
        self.report.as_ref()
    }

    /// True for URLs the island may navigate to ([`navigation_allowed`]).
    pub fn navigation_allowed(&self, url: &str) -> bool {
        navigation_allowed(url, self.session.platform())
    }

    pub fn input(&mut self, input: Input, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        match input {
            Input::NavigationDenied(url) => self.refused.push(format!("nav {url}")),
            Input::NewWindowDenied(url) => self.refused.push(format!("window {url}")),
            Input::Message { from, raw } => {
                let got = self.session.receive(&from, &raw, now);
                if let Some(reply) = &got.reply {
                    out.push(Action::Post(reply.to_page_script()));
                }
                if matches!(self.phase, Phase::Stranger) {
                    self.on_stranger(got.inbound, got.reply.is_some());
                } else {
                    self.on_inbound(got.inbound, now, &mut out);
                }
            }
        }
        out
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        if matches!(self.phase, Phase::Done) || now < self.deadline {
            return out;
        }
        match self.phase {
            Phase::Page { page, .. } => {
                self.timeouts
                    .push(format!("{page:?} page did not finish its start"));
                self.finish();
            }
            Phase::Pings => {
                self.timeouts
                    .push(format!("no pong for ping {:?}", self.waiting_pong));
                self.waiting_pong = None;
                self.start_host_unknown(now, &mut out);
            }
            Phase::HostUnknown { .. } => {
                self.timeouts
                    .push("no reply to the host's unknown request".into());
                self.start_page_requests(now, &mut out);
            }
            Phase::PageRequests => {
                self.timeouts.push("no probe.results".into());
                self.start_nav(0, now, &mut out);
            }
            Phase::NavSettle { i } => {
                out.push(self.ping(now));
                self.phase = Phase::NavAlive { i };
                self.deadline = now + PONG_TIMEOUT;
            }
            Phase::NavAlive { i } => {
                self.waiting_pong = None;
                self.end_nav(i, false, now, &mut out);
            }
            Phase::MetaPing => {
                self.timeouts.push("meta page did not answer a ping".into());
                self.start_stranger(now, &mut out);
            }
            Phase::Stranger => {
                self.timeouts.push(format!(
                    "stranger page: {} of {STRANGER_MESSAGES} messages seen",
                    self.stranger_refused + self.stranger_accepted.len() as u32
                ));
                self.finish();
            }
            Phase::Done => {}
        }
        out
    }

    fn on_inbound(&mut self, inbound: Inbound, now: Instant, out: &mut Vec<Action>) {
        match inbound {
            Inbound::Hello(_) => {
                if let Phase::Page { hello, page, .. } = &mut self.phase {
                    *hello = true;
                    let ms = ms(now.saturating_duration_since(self.started));
                    match page {
                        Page::Header => self.hello_ms = self.hello_ms.or(Some(ms)),
                        Page::Meta => {
                            self.meta_ms = self
                                .meta_loaded_at
                                .map(|at| self::ms(now.saturating_duration_since(at)))
                        }
                    }
                }
            }
            Inbound::Ready(ready) => {
                if let Phase::Page { ready: r, page, .. } = &mut self.phase {
                    *r = true;
                    if *page == Page::Header {
                        self.painted_ms = Some(ready.painted_ms);
                    }
                }
            }
            Inbound::Pong { n, rtt } => {
                if self.waiting_pong != Some(n) {
                    return;
                }
                self.waiting_pong = None;
                match self.phase {
                    Phase::Pings => {
                        self.rtts.push(rtt);
                        if self.rtts.len() < PINGS {
                            out.push(self.ping(now));
                            self.deadline = now + PONG_TIMEOUT;
                        } else {
                            self.start_host_unknown(now, out);
                        }
                    }
                    Phase::NavAlive { i } => self.end_nav(i, true, now, out),
                    Phase::MetaPing => {
                        self.meta_pong = true;
                        self.start_stranger(now, out);
                    }
                    _ => {}
                }
            }
            Inbound::Reply(env) => {
                if let Phase::HostUnknown { id } = self.phase
                    && env.re == Some(id)
                {
                    self.host_unknown = Some(code(&env));
                    self.start_page_requests(now, out);
                }
            }
            Inbound::App(env) => self.on_app(env, now, out),
            Inbound::Dropped(_) => {}
        }
        if let Phase::Page {
            page,
            hello: true,
            ready: true,
            report: true,
        } = self.phase
        {
            match page {
                Page::Header => {
                    self.phase = Phase::Pings;
                    out.push(self.ping(now));
                    self.deadline = now + PONG_TIMEOUT;
                }
                Page::Meta => {
                    self.phase = Phase::MetaPing;
                    out.push(self.ping(now));
                    self.deadline = now + PONG_TIMEOUT;
                }
            }
        }
    }

    /// A message while the stranger page is loaded. Every one must be refused by origin.
    fn on_stranger(&mut self, inbound: Inbound, answered: bool) {
        match inbound {
            Inbound::Dropped(Refusal::ForeignOrigin) if !answered => self.stranger_refused += 1,
            other => self.stranger_accepted.push(match other {
                Inbound::Hello(_) => "sys.hello (answered with sys.init)".into(),
                Inbound::App(env) => env.t,
                other => format!("{other:?}"),
            }),
        }
        if self.stranger_refused + self.stranger_accepted.len() as u32 >= STRANGER_MESSAGES {
            self.finish();
        }
    }

    fn start_stranger(&mut self, now: Instant, out: &mut Vec<Action>) {
        self.phase = Phase::Stranger;
        self.deadline = now + STEP_TIMEOUT;
        out.push(Action::Load(origin::url(
            STRANGER_KIND,
            "/index.html",
            self.session.platform(),
        )));
    }

    fn on_app(&mut self, env: Envelope, now: Instant, out: &mut Vec<Action>) {
        match env.t.as_str() {
            "probe.echo" if env.is_request() => {
                out.push(Action::Post(
                    Envelope::reply_ok(&env, &env.t, env.b.clone()).to_page_script(),
                ));
            }
            "probe.report" => {
                if let Phase::Page { page, report, .. } = &mut self.phase {
                    *report = true;
                    self.reports
                        .push((*page, env.b.clone().unwrap_or(Value::Null)));
                }
            }
            "probe.results" => {
                if matches!(self.phase, Phase::PageRequests) {
                    self.results = env.b.clone();
                    self.start_nav(0, now, out);
                }
            }
            _ if env.is_request() => out.push(Action::Post(
                Envelope::reply_err(&env, ErrorCode::UnknownType, None).to_page_script(),
            )),
            _ => {}
        }
    }

    fn ping(&mut self, now: Instant) -> Action {
        let env = self.session.ping(now);
        self.waiting_pong = env
            .b
            .as_ref()
            .and_then(|b| b["n"].as_u64())
            .map(|n| n as u32);
        Action::Post(env.to_page_script())
    }

    fn start_host_unknown(&mut self, now: Instant, out: &mut Vec<Action>) {
        let env = self.session.request("probe.nope", Some(json!({})));
        self.phase = Phase::HostUnknown {
            id: env.id.expect("a request has an id"),
        };
        self.deadline = now + PONG_TIMEOUT;
        out.push(Action::Post(env.to_page_script()));
    }

    fn start_page_requests(&mut self, now: Instant, out: &mut Vec<Action>) {
        self.counts_before_requests = self.session.counts.clone();
        self.phase = Phase::PageRequests;
        self.deadline = now + STEP_TIMEOUT;
        let env = Envelope::event("probe.run", Some(json!({"step": "requests"})));
        out.push(Action::Post(env.to_page_script()));
    }

    fn start_nav(&mut self, i: usize, now: Instant, out: &mut Vec<Action>) {
        if i == ATTEMPTS.len() {
            self.phase = Phase::Page {
                page: Page::Meta,
                hello: false,
                ready: false,
                report: false,
            };
            self.deadline = now + STEP_TIMEOUT;
            self.meta_loaded_at = Some(now);
            out.push(Action::Load(origin::url(
                TEST_KIND,
                "/meta.html",
                self.session.platform(),
            )));
            return;
        }
        self.refused_mark = self.refused.len();
        self.hellos_mark = self.session.hellos;
        self.phase = Phase::NavSettle { i };
        self.deadline = now + SETTLE;
        out.push(match ATTEMPTS[i] {
            "host" => Action::Load(OUTSIDE.into()),
            how => Action::Post(
                Envelope::event("probe.navigate", Some(json!({ "how": how }))).to_page_script(),
            ),
        });
    }

    fn end_nav(&mut self, i: usize, alive: bool, now: Instant, out: &mut Vec<Action>) {
        self.navs.push(NavAttempt {
            how: ATTEMPTS[i].into(),
            refused: self.refused[self.refused_mark..].to_vec(),
            alive,
            reloaded: self.session.hellos != self.hellos_mark,
        });
        self.start_nav(i + 1, now, out);
    }

    fn finish(&mut self) {
        self.phase = Phase::Done;
        self.report = Some(self.build_report());
    }

    fn build_report(&self) -> Report {
        let platform = self.session.platform();
        let mut checks = Vec::new();
        let mut check = |name: &str, pass: bool, detail: String| {
            checks.push(Check {
                name: name.into(),
                pass,
                detail,
            })
        };
        let header = self.report_of(Page::Header);
        let meta = self.report_of(Page::Meta);
        let want_origin = origin::origin(TEST_KIND, platform);

        // The page puts the sys.init body it got into its report, so this fails unless the
        // init really reached the page as the reply to its hello.
        let init = header.map(|r| &r["init"]);
        check(
            "sys.hello from the page, sys.init back",
            self.hello_ms.is_some()
                && init.is_some_and(|i| i["platform"] == platform.as_str() && i["test"] == true),
            init.map_or("page reported no sys.init".into(), |i| {
                format!("init platform {}, test {}", i["platform"], i["test"])
            }),
        );
        check(
            "page is the top document on its own origin",
            header.is_some_and(|r| r["top"] == true && r["origin"] == want_origin.as_str()),
            header.map_or(String::new(), |r| format!("origin {}", r["origin"])),
        );
        check("sys.ready", self.painted_ms.is_some(), String::new());
        check(
            "sys.ping → sys.pong",
            self.rtts.len() == PINGS,
            format!("{}/{PINGS}", self.rtts.len()),
        );
        check(
            "host request of an unknown type → unknown_type",
            self.host_unknown.as_deref() == Some("unknown_type"),
            self.host_unknown.clone().unwrap_or_default(),
        );
        let res = self.results.as_ref();
        let field = |k: &str| res.map_or(Value::Null, |r| r[k].clone());
        check(
            "page request round trip (probe.echo, non-ASCII, U+2028)",
            field("echo") == true,
            String::new(),
        );
        for (name, key, want) in [
            (
                "page request of an unknown type → unknown_type",
                "unknown",
                "unknown_type",
            ),
            (
                "page request outside the allow-list → denied",
                "denied",
                "denied",
            ),
            (
                "page request of an unknown sys type → unknown_type",
                "sysUnknown",
                "unknown_type",
            ),
            ("bad sys.hello body → bad_body", "badBody", "bad_body"),
        ] {
            check(name, field(key) == want, field(key).to_string());
        }
        let before = &self.counts_before_requests;
        let now = &self.session.counts;
        let (json_d, version_d, size_d) = (
            now.bad_json - before.bad_json,
            now.bad_version - before.bad_version,
            now.too_large - before.too_large,
        );
        check(
            "malformed messages dropped and counted",
            res.is_some() && json_d == 2 && version_d == 1 && size_d == 1,
            format!("json {json_d}/2, version {version_d}/1, size {size_d}/1"),
        );
        let enforced = |r: Option<&Value>| r.is_some_and(csp_enforced);
        check(
            "CSP header enforced",
            enforced(header),
            format!(
                "header {}; meta page (information only) {}",
                enforced(header),
                enforced(meta)
            ),
        );
        for how in ATTEMPTS {
            let nav = self.navs.iter().find(|n| n.how == how);
            let pass = nav.is_some_and(|nav| {
                let cancelled = nav
                    .refused
                    .iter()
                    .any(|r| r.ends_with(OUTSIDE.trim_end_matches('/')) || r.ends_with(OUTSIDE));
                cancelled && nav.alive && !nav.reloaded
            });
            check(
                &format!("outside navigation cancelled: {how}"),
                pass,
                nav.map_or("not reached".into(), |nav| {
                    format!(
                        "refused {:?}, alive {}, reloaded {}",
                        nav.refused, nav.alive, nav.reloaded
                    )
                }),
            );
        }
        check(
            "same-origin navigation allowed (meta page loads and answers)",
            meta.is_some() && self.meta_pong,
            String::new(),
        );
        check(
            "message from a foreign origin refused",
            self.stranger_refused >= STRANGER_MESSAGES && self.stranger_accepted.is_empty(),
            format!(
                "refused {}/{STRANGER_MESSAGES}, accepted {:?}",
                self.stranger_refused, self.stranger_accepted
            ),
        );

        let mut sorted: Vec<f64> = self.rtts.iter().map(|d| ms(*d)).collect();
        sorted.sort_by(f64::total_cmp);
        let pick = |p: f64| -> Option<f64> {
            (!sorted.is_empty()).then(|| sorted[((sorted.len() - 1) as f64 * p).round() as usize])
        };
        let numbers = json!({
            "hello_ms": self.hello_ms,
            "painted_ms": self.painted_ms,
            "ping_ms": { "n": sorted.len(), "min": pick(0.0), "median": pick(0.5),
                         "p95": pick(0.95), "max": pick(1.0) },
            "meta_hello_ms": self.meta_ms,
        });
        let csp = json!({
            "header": header.map(csp_summary),
            // Information only: no check depends on it.
            "meta": meta.map(csp_summary),
            "secure_context": header.map(|r| r["secure"].clone()),
            "user_agent": header.map(|r| r["ua"].clone()),
        });
        Report {
            pass: checks.iter().all(|c| c.pass),
            platform: platform.as_str(),
            checks,
            numbers,
            csp,
            navigations: self.navs.clone(),
            counts: self.session.counts.clone(),
            timeouts: self.timeouts.clone(),
        }
    }

    fn report_of(&self, page: Page) -> Option<&Value> {
        self.reports
            .iter()
            .rev()
            .find(|(p, _)| *p == page)
            .map(|(_, r)| r)
    }
}

/// Inline script, eval, `new Function` and inline style all blocked, and the fetch failed.
fn csp_enforced(r: &Value) -> bool {
    r["inlineRan"] == false
        && r["evalRan"] == false
        && r["functionRan"] == false
        && r["inlineStyle"] == false
        && r["fetchFailed"] == true
}

fn csp_summary(r: &Value) -> Value {
    json!({
        "enforced": csp_enforced(r),
        "inline_script_ran": r["inlineRan"],
        "eval_ran": r["evalRan"],
        "function_ran": r["functionRan"],
        "inline_style_applied": r["inlineStyle"],
        "fetch_failed": r["fetchFailed"],
        "violations": r["violations"],
    })
}

fn code(env: &Envelope) -> String {
    match (&env.ok, &env.err) {
        (Some(true), _) => "ok".into(),
        (_, Some(e)) => serde_json::to_value(e.code)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e6).round() / 1e3
}

#[cfg(test)]
mod tests;
