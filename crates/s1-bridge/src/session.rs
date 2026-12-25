//! The host side of one island's bridge. The same code runs in all three hosts; a host only
//! feeds it what its engine delivered (the page URL the message came from, and the text) and
//! posts back what it returns.
//!
//! Order of checks for each page → host message, cheapest first: origin of the sender, size,
//! rate, JSON, version, type, shape, the kind's allow-list, then the body. Origin, size and
//! rate come before any JSON work: a message over the rate is dropped unparsed, so it has no
//! `id` to answer (plan §4.3: dropped with a rate error and a log line; the log line is the
//! `rate_limited` counter).

use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::{
    envelope::{self, Envelope, ErrorCode, MAX_MESSAGE, ParseError},
    mutate::{self, Mutation},
    origin::{self, Platform},
    sys::{self, Bind, Hello, Init, PROTO, Ping, Ready, Theme},
};

/// At most this many page → host messages per second per island (plan §4.3).
pub const RATE_PER_SECOND: usize = 500;

/// What the island's kind may send. `sys` is always allowed.
#[derive(Debug, Clone)]
pub struct Policy {
    pub kind: String,
    pub areas: Vec<String>,
    /// `sys.init.test`: true only in automation builds.
    pub test: bool,
    /// `sys.init.reserved`: the chords the app keeps while this island has focus (plan §4.6).
    /// Empty unless the host sets it; the list comes from the host's key table.
    pub reserved: Vec<String>,
}

impl Policy {
    pub fn new(kind: &str, extra_areas: &[&str], test: bool) -> Self {
        assert!(origin::valid_kind(kind), "bad island kind {kind:?}");
        let mut areas = vec!["sys".to_string()];
        areas.extend(extra_areas.iter().map(|a| a.to_string()));
        Self {
            kind: kind.into(),
            areas,
            test,
            reserved: Vec::new(),
        }
    }
}

/// Counters for everything the session dropped or refused. All three hosts report these.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub received: u32,
    pub foreign_origin: u32,
    pub too_large: u32,
    pub rate_limited: u32,
    pub bad_json: u32,
    pub bad_version: u32,
    pub bad_type: u32,
    pub bad_shape: u32,
    pub denied: u32,
    pub unknown_type: u32,
    pub bad_body: u32,
    pub stray_replies: u32,
}

/// What a message turned out to be.
#[derive(Debug, Clone, PartialEq)]
pub enum Inbound {
    /// `sys.hello`; the session already answered with `sys.init`.
    Hello(Hello),
    Ready(Ready),
    /// `sys.pong` for a ping this session sent, with its round trip.
    Pong {
        n: u32,
        rtt: Duration,
    },
    /// A reply to a request from [`Session::request`].
    Reply(Envelope),
    /// An allowed non-`sys` message. If it is a request, the app must answer it.
    App(Envelope),
    /// Refused or dropped; the reason is counted in [`Counts`].
    Dropped(Refusal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    ForeignOrigin,
    TooLarge,
    Rate,
    BadJson,
    BadVersion,
    BadType,
    BadShape,
    Denied,
    UnknownType,
    BadBody,
    StrayReply,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Received {
    pub inbound: Inbound,
    /// Post this to the page, if any.
    pub reply: Option<Envelope>,
}

pub struct Session {
    policy: Policy,
    platform: Platform,
    pub counts: Counts,
    pub hellos: u32,
    pub hello: Option<Hello>,
    pub ready: Option<Ready>,
    next_ping: u32,
    pings_out: HashMap<u32, Instant>,
    next_id: u32,
    requests_out: HashSet<u32>,
    recent: VecDeque<Instant>,
    /// `sys` types beyond v0's own that pass through as [`Inbound::App`] (bridge v1, 3d71k6).
    sys_pass: Vec<String>,
}

impl Session {
    pub fn new(policy: Policy, platform: Platform) -> Self {
        Self {
            policy,
            platform,
            counts: Counts::default(),
            hellos: 0,
            hello: None,
            ready: None,
            next_ping: 0,
            pings_out: HashMap::new(),
            next_id: 0,
            requests_out: HashSet::new(),
            recent: VecDeque::new(),
            sys_pass: Vec::new(),
        }
    }

    /// Lets these `sys` page → host types through as [`Inbound::App`] instead of refusing them
    /// as unknown. Bridge v1 (`fa-island-proto`) adds `sys.painted`, `sys.stateSave`,
    /// `sys.log` and `sys.error`; v0's own three stay handled here.
    pub fn pass_sys_types(&mut self, types: impl IntoIterator<Item = String>) {
        self.sys_pass.extend(types);
    }

    pub fn kind(&self) -> &str {
        &self.policy.kind
    }

    pub fn platform(&self) -> Platform {
        self.platform
    }

    /// The `sys.init` body this host sends.
    pub fn init_body(&self) -> Init {
        Init {
            theme: Theme {
                name: "koyu".into(),
                mode: "dark".into(),
                hc: false,
                scale: 1.0,
            },
            locale: "tr".into(),
            strings: Map::new(),
            platform: self.platform.as_str().into(),
            reserved: self.policy.reserved.clone(),
            state: None,
            test: self.policy.test,
            bind: Bind::default(),
        }
    }

    /// One page → host message. `from` is the URL the engine gives with it, which is not the
    /// same thing on every engine: WKWebView gives the sending frame's request URL, WebView2
    /// the sending document's `Source`, and wry's WebKitGTK the web view's current URL
    /// (`webview.uri()`), whichever frame sent it. Subframes are blocked by the CSP
    /// (`frame-src 'none'`), not by this check.
    pub fn receive(&mut self, from: &str, raw: &str, now: Instant) -> Received {
        self.counts.received += 1;
        if !origin::same_origin(from, &self.policy.kind, self.platform)
            && !mutate::on(Mutation::NoOriginCheck)
        {
            return self.drop(Refusal::ForeignOrigin);
        }
        if raw.len() > MAX_MESSAGE {
            return self.drop(Refusal::TooLarge);
        }
        if self.over_rate(now) {
            return self.drop(Refusal::Rate);
        }
        let env = match envelope::parse(raw) {
            Ok(env) => env,
            Err(e) => {
                return self.drop(match e {
                    ParseError::TooLarge(_) => Refusal::TooLarge,
                    ParseError::Json(_) => Refusal::BadJson,
                    ParseError::Version(_) => Refusal::BadVersion,
                    ParseError::BadType(_) => Refusal::BadType,
                    ParseError::Shape(_) => Refusal::BadShape,
                });
            }
        };
        let area = env.t.split_once('.').map_or("", |(a, _)| a);
        if !self.policy.areas.iter().any(|a| a == area) {
            return self.refuse(&env, Refusal::Denied, ErrorCode::Denied);
        }
        if let Some(re) = env.re {
            if self.requests_out.remove(&re) {
                return Received {
                    inbound: Inbound::Reply(env),
                    reply: None,
                };
            }
            return self.drop(Refusal::StrayReply);
        }
        if area != "sys" {
            return Received {
                inbound: Inbound::App(env),
                reply: None,
            };
        }
        match env.t.as_str() {
            sys::HELLO if env.is_request() => self.on_hello(env),
            sys::READY if !env.is_request() => match body::<Ready>(&env) {
                Some(ready) => {
                    self.ready = Some(ready.clone());
                    Received {
                        inbound: Inbound::Ready(ready),
                        reply: None,
                    }
                }
                None => self.refuse(&env, Refusal::BadBody, ErrorCode::BadBody),
            },
            sys::PONG if !env.is_request() => match body::<Ping>(&env) {
                Some(Ping { n }) => match self.pings_out.remove(&n) {
                    Some(sent) => Received {
                        inbound: Inbound::Pong {
                            n,
                            rtt: now.saturating_duration_since(sent),
                        },
                        reply: None,
                    },
                    None => self.drop(Refusal::StrayReply),
                },
                None => self.refuse(&env, Refusal::BadBody, ErrorCode::BadBody),
            },
            // A known type used the wrong way (an event sent as a request or the reverse).
            sys::HELLO | sys::READY | sys::PONG => {
                self.refuse(&env, Refusal::BadShape, ErrorCode::BadBody)
            }
            t if self.sys_pass.iter().any(|x| x == t) => Received {
                inbound: Inbound::App(env),
                reply: None,
            },
            _ => self.refuse(&env, Refusal::UnknownType, ErrorCode::UnknownType),
        }
    }

    /// A host → page `sys.ping {n}`. The page answers with `sys.pong {n}`.
    pub fn ping(&mut self, now: Instant) -> Envelope {
        self.next_ping += 1;
        self.pings_out.insert(self.next_ping, now);
        Envelope::event(sys::PING, Some(json!({ "n": self.next_ping })))
    }

    /// Pings sent that have no pong yet, with the time each was sent.
    pub fn pings_waiting(&self) -> impl Iterator<Item = (u32, Instant)> + '_ {
        self.pings_out.iter().map(|(n, at)| (*n, *at))
    }

    /// A host → page request. Its reply comes back as [`Inbound::Reply`].
    pub fn request(&mut self, t: &str, b: Option<Value>) -> Envelope {
        self.next_id += 1;
        self.requests_out.insert(self.next_id);
        Envelope::request(t, self.next_id, b)
    }

    fn on_hello(&mut self, env: Envelope) -> Received {
        let Some(hello) = body::<Hello>(&env) else {
            return self.refuse(&env, Refusal::BadBody, ErrorCode::BadBody);
        };
        if hello.proto != PROTO || hello.kind != self.policy.kind {
            return self.refuse(&env, Refusal::BadBody, ErrorCode::BadBody);
        }
        self.hellos += 1;
        self.hello = Some(hello.clone());
        self.ready = None;
        let init = serde_json::to_value(self.init_body()).expect("init serializes");
        let mut reply = Envelope::reply_ok(&env, sys::INIT, Some(init));
        if mutate::on(Mutation::WrongInit) {
            reply.re = reply.re.map(|re| re.wrapping_add(1000));
        }
        Received {
            inbound: Inbound::Hello(hello),
            reply: Some(reply),
        }
    }

    fn over_rate(&mut self, now: Instant) -> bool {
        while let Some(&first) = self.recent.front() {
            if now.saturating_duration_since(first) >= Duration::from_secs(1) {
                self.recent.pop_front();
            } else {
                break;
            }
        }
        if self.recent.len() >= RATE_PER_SECOND {
            return true;
        }
        self.recent.push_back(now);
        false
    }

    fn drop(&mut self, why: Refusal) -> Received {
        self.count(why);
        Received {
            inbound: Inbound::Dropped(why),
            reply: None,
        }
    }

    /// Counts the refusal and, if the message was a request, answers it with `code`.
    fn refuse(&mut self, env: &Envelope, why: Refusal, code: ErrorCode) -> Received {
        self.count(why);
        Received {
            inbound: Inbound::Dropped(why),
            reply: env
                .is_request()
                .then(|| Envelope::reply_err(env, code, None)),
        }
    }

    fn count(&mut self, why: Refusal) {
        let c = &mut self.counts;
        let n = match why {
            Refusal::ForeignOrigin => &mut c.foreign_origin,
            Refusal::TooLarge => &mut c.too_large,
            Refusal::Rate => &mut c.rate_limited,
            Refusal::BadJson => &mut c.bad_json,
            Refusal::BadVersion => &mut c.bad_version,
            Refusal::BadType => &mut c.bad_type,
            Refusal::BadShape => &mut c.bad_shape,
            Refusal::Denied => &mut c.denied,
            Refusal::UnknownType => &mut c.unknown_type,
            Refusal::BadBody => &mut c.bad_body,
            Refusal::StrayReply => &mut c.stray_replies,
        };
        *n += 1;
    }
}

fn body<T: serde::de::DeserializeOwned>(env: &Envelope) -> Option<T> {
    serde_json::from_value(env.b.clone().unwrap_or(Value::Null)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: &str = "faustian-island://bridge/index.html";

    fn session() -> Session {
        Session::new(Policy::new("bridge", &["probe"], true), Platform::Linux)
    }

    fn hello(id: u32) -> String {
        format!(
            r#"{{"v":1,"t":"sys.hello","id":{id},"b":{{"proto":1,"kind":"bridge","page":"0.1.0","caps":[]}}}}"#
        )
    }

    #[test]
    fn hello_is_answered_with_init() {
        let mut s = session();
        let r = s.receive(FROM, &hello(1), Instant::now());
        assert!(matches!(r.inbound, Inbound::Hello(ref h) if h.kind == "bridge"));
        let reply = r.reply.unwrap();
        assert_eq!(
            (reply.t.as_str(), reply.re, reply.ok),
            ("sys.init", Some(1), Some(true))
        );
        let init: Init = serde_json::from_value(reply.b.unwrap()).unwrap();
        assert_eq!((init.platform.as_str(), init.test), ("linux", true));
        assert_eq!(s.hellos, 1);
    }

    #[test]
    fn init_carries_the_policys_reserved_chords() {
        let mut s = session();
        assert!(s.init_body().reserved.is_empty());
        let mut policy = Policy::new("bridge", &[], true);
        policy.reserved = vec!["ctrl-k".into(), "f6".into()];
        s = Session::new(policy, Platform::Linux);
        let reply = s.receive(FROM, &hello(1), Instant::now()).reply.unwrap();
        assert_eq!(reply.b.unwrap()["reserved"], json!(["ctrl-k", "f6"]));
    }

    #[test]
    fn hello_for_another_kind_or_proto_is_bad_body() {
        let mut s = session();
        for raw in [
            r#"{"v":1,"t":"sys.hello","id":1,"b":{"proto":1,"kind":"chat","page":"x"}}"#,
            r#"{"v":1,"t":"sys.hello","id":2,"b":{"proto":2,"kind":"bridge","page":"x"}}"#,
            r#"{"v":1,"t":"sys.hello","id":3}"#,
        ] {
            let r = s.receive(FROM, raw, Instant::now());
            assert_eq!(
                r.reply.unwrap().err.unwrap().code,
                ErrorCode::BadBody,
                "{raw}"
            );
        }
        assert_eq!((s.counts.bad_body, s.hellos), (3, 0));
    }

    #[test]
    fn passed_sys_types_reach_the_host_and_others_stay_unknown() {
        let painted = r#"{"v":1,"t":"sys.painted","b":{"ms":12}}"#;
        let nope = r#"{"v":1,"t":"sys.nope","id":7}"#;
        let mut s = session();
        let r = s.receive(FROM, painted, Instant::now());
        assert_eq!(r.inbound, Inbound::Dropped(Refusal::UnknownType));
        s.pass_sys_types(["sys.painted".to_string()]);
        let r = s.receive(FROM, painted, Instant::now());
        assert!(
            matches!(r.inbound, Inbound::App(ref e) if e.t == "sys.painted"),
            "{r:?}"
        );
        assert!(r.reply.is_none());
        let r = s.receive(FROM, nope, Instant::now());
        assert_eq!(r.inbound, Inbound::Dropped(Refusal::UnknownType));
        assert_eq!(r.reply.unwrap().err.unwrap().code, ErrorCode::UnknownType);
        // v0's own sys types are still handled by the session.
        let r = s.receive(FROM, &hello(2), Instant::now());
        assert!(matches!(r.inbound, Inbound::Hello(_)));
    }

    #[test]
    fn ping_pong_measures_round_trip() {
        let mut s = session();
        let t0 = Instant::now();
        let ping = s.ping(t0);
        assert_eq!(ping.to_json(), r#"{"v":1,"t":"sys.ping","b":{"n":1}}"#);
        let r = s.receive(
            FROM,
            r#"{"v":1,"t":"sys.pong","b":{"n":1}}"#,
            t0 + Duration::from_millis(3),
        );
        assert_eq!(
            r.inbound,
            Inbound::Pong {
                n: 1,
                rtt: Duration::from_millis(3)
            }
        );
        // A second pong for the same ping is stray.
        let r = s.receive(FROM, r#"{"v":1,"t":"sys.pong","b":{"n":1}}"#, t0);
        assert_eq!(r.inbound, Inbound::Dropped(Refusal::StrayReply));
    }

    #[test]
    fn refusals_are_counted_and_requests_answered() {
        let mut s = session();
        let now = Instant::now();
        let cases: &[(&str, &str, Refusal, Option<ErrorCode>)] = &[
            (
                "https://example.com/",
                &hello(1),
                Refusal::ForeignOrigin,
                None,
            ),
            (
                "faustian-island://probe/",
                &hello(1),
                Refusal::ForeignOrigin,
                None,
            ),
            (FROM, "{", Refusal::BadJson, None),
            (
                FROM,
                r#"{"v":1,"t":"sys.hello","island":2}"#,
                Refusal::BadJson,
                None,
            ),
            (
                FROM,
                r#"{"v":2,"t":"sys.hello","id":1}"#,
                Refusal::BadVersion,
                None,
            ),
            (FROM, r#"{"v":1,"t":"no","id":1}"#, Refusal::BadType, None),
            (
                FROM,
                r#"{"v":1,"t":"sys.ping","ok":true}"#,
                Refusal::BadShape,
                None,
            ),
            (
                FROM,
                r#"{"v":1,"t":"chat.send","id":4}"#,
                Refusal::Denied,
                Some(ErrorCode::Denied),
            ),
            (
                FROM,
                r#"{"v":1,"t":"sys.nope","id":5}"#,
                Refusal::UnknownType,
                Some(ErrorCode::UnknownType),
            ),
            (
                FROM,
                r#"{"v":1,"t":"sys.nope"}"#,
                Refusal::UnknownType,
                None,
            ),
            (
                FROM,
                r#"{"v":1,"t":"sys.ready","b":{}}"#,
                Refusal::BadBody,
                None,
            ),
            (
                FROM,
                r#"{"v":1,"t":"sys.ready","id":6,"b":{"paintedMs":1}}"#,
                Refusal::BadShape,
                Some(ErrorCode::BadBody),
            ),
            (
                FROM,
                r#"{"v":1,"t":"probe.x","re":77,"ok":true}"#,
                Refusal::StrayReply,
                None,
            ),
        ];
        for (from, raw, why, code) in cases {
            let r = s.receive(from, raw, now);
            assert_eq!(r.inbound, Inbound::Dropped(*why), "{raw}");
            assert_eq!(r.reply.and_then(|e| e.err).map(|e| e.code), *code, "{raw}");
        }
        let big = format!(
            r#"{{"v":1,"t":"probe.x","b":"{}"}}"#,
            "x".repeat(MAX_MESSAGE)
        );
        assert_eq!(
            s.receive(FROM, &big, now).inbound,
            Inbound::Dropped(Refusal::TooLarge)
        );
        assert_eq!(s.counts.received, cases.len() as u32 + 1);
        assert_eq!(s.counts.foreign_origin, 2);
        assert_eq!(s.counts.unknown_type, 2);
        assert_eq!(s.counts.too_large, 1);
    }

    #[test]
    fn app_messages_and_replies_pass_through() {
        let mut s = session();
        let now = Instant::now();
        let r = s.receive(
            FROM,
            r#"{"v":1,"t":"probe.echo","id":3,"b":{"s":"x"}}"#,
            now,
        );
        assert!(matches!(r.inbound, Inbound::App(ref e) if e.id == Some(3)));
        assert!(r.reply.is_none());
        let req = s.request("probe.nope", None);
        let raw = format!(
            r#"{{"v":1,"t":"probe.nope","re":{},"ok":false,"err":{{"code":"unknown_type"}}}}"#,
            req.id.unwrap()
        );
        assert!(matches!(
            s.receive(FROM, &raw, now).inbound,
            Inbound::Reply(_)
        ));
    }

    #[test]
    fn rate_limit_refuses_past_500_per_second() {
        let mut s = session();
        let t0 = Instant::now();
        for i in 0..RATE_PER_SECOND {
            let r = s.receive(
                FROM,
                r#"{"v":1,"t":"probe.tick"}"#,
                t0 + Duration::from_micros(i as u64),
            );
            assert!(matches!(r.inbound, Inbound::App(_)));
        }
        let r = s.receive(
            FROM,
            r#"{"v":1,"t":"probe.tick","id":9}"#,
            t0 + Duration::from_millis(5),
        );
        // Dropped before parsing: there is no id to answer.
        assert_eq!(r.inbound, Inbound::Dropped(Refusal::Rate));
        assert_eq!(r.reply, None);
        let r = s.receive(
            FROM,
            r#"{"v":1,"t":"probe.tick"}"#,
            t0 + Duration::from_millis(1001),
        );
        assert!(matches!(r.inbound, Inbound::App(_)));
        assert_eq!(s.counts.rate_limited, 1);
    }

    /// The reviewer's case: a flood of broken messages in one instant. Only the first 500
    /// reach the JSON parser; the rest are dropped by the rate check.
    #[test]
    fn a_flood_is_rate_limited_before_parsing() {
        let mut s = session();
        let t0 = Instant::now();
        for _ in 0..10_000 {
            let r = s.receive(FROM, "{", t0);
            assert_eq!(r.reply, None);
        }
        assert_eq!(s.counts.received, 10_000);
        assert_eq!(s.counts.bad_json, RATE_PER_SECOND as u32);
        assert_eq!(s.counts.rate_limited, 10_000 - RATE_PER_SECOND as u32);
        // Valid but over-rate messages of nearly 1 MiB are not parsed either.
        let big = format!(
            r#"{{"v":1,"t":"probe.big","id":1,"b":"{}"}}"#,
            "x".repeat(MAX_MESSAGE - 64)
        );
        let r = s.receive(FROM, &big, t0);
        assert_eq!(
            (r.inbound, r.reply),
            (Inbound::Dropped(Refusal::Rate), None)
        );
        // A foreign origin is refused before it can use up the island's rate.
        let mut s = session();
        for _ in 0..1_000 {
            s.receive("https://example.com/", "{", t0);
        }
        assert_eq!(s.counts.foreign_origin, 1_000);
        assert!(matches!(
            s.receive(FROM, r#"{"v":1,"t":"probe.tick"}"#, t0).inbound,
            Inbound::App(_)
        ));
    }

    #[test]
    fn windows_spelling_of_the_origin() {
        let mut s = Session::new(Policy::new("bridge", &[], false), Platform::Win);
        let r = s.receive(
            "https://faustian-island.bridge.localhost/index.html",
            &hello(1),
            Instant::now(),
        );
        assert!(matches!(r.inbound, Inbound::Hello(_)));
        // The other platforms' spelling, and the kind as a bare top-level domain.
        for from in [FROM, "https://faustian-island.bridge/index.html"] {
            let r = s.receive(from, &hello(2), Instant::now());
            assert_eq!(
                r.inbound,
                Inbound::Dropped(Refusal::ForeignOrigin),
                "{from}"
            );
        }
    }
}
