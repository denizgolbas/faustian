//! UI-1.16 (3d71k6): the island bridge v1, generated from `schema/island-bridge.json` by
//! `cargo xtask bridge` ([`generated`]), and the host's checks that use it.
//!
//! Built on bridge v0 (`s1-bridge`, wqeph2), not beside it: v0's [`Session`] keeps doing what it
//! did (sender origin, size, rate, JSON, version, envelope shape, the kind's areas, `sys.hello`
//! / `sys.ready` / `sys.pong`), and [`IslandBridge`] adds the v1 catalogue to every message the
//! session lets through: the type must be one a page may send, sent as a request or an event as
//! the table says, with a body that fits its def. Bodies are checked by the hub protocol's own
//! checker (`faustian_proto::validate::Checker`) over tables made by the same generator, so the
//! Rust and JavaScript checkers (`islands/shared/bridge-catalogue.js`) give the same verdicts
//! (the golden cases, `schema/tests/island-bridge.golden.json`).
//!
//! The origin is not decided here: [`IslandBridge`] takes the sender URL and the platform and
//! leaves the comparison to `s1_bridge::origin` through the session (plan/13 "ada kaynak adresi
//! `.localhost`": the bridge's one function, changed by `fix/origin-localhost`).

#[rustfmt::skip]
#[allow(clippy::all)]
pub mod generated;

use std::{sync::OnceLock, time::Instant};

use faustian_proto::validate::Checker;
use s1_bridge::{
    envelope::{Envelope, ErrorCode},
    origin::{self, Platform},
    session::{Inbound, Policy, Received, Refusal, Session},
};
use serde_json::{Map, Value};

pub use generated::{AUTOMATION_AREAS, Dir, KINDS, MESSAGES, Message, body, t};

/// What the catalogue says about one message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    /// The kind may not send this area (or it is an automation area outside an automation build).
    Denied,
    /// Not a type this side receives.
    UnknownType,
    /// The body does not fit, or a request was sent as an event (or the reverse).
    BadBody(String),
}

impl Verdict {
    /// `ok`, `denied`, `unknown_type` or `bad_body: <why>`: the words the JavaScript checker
    /// returns, compared by the golden cases.
    pub fn word(&self) -> String {
        match self {
            Verdict::Ok => "ok".into(),
            Verdict::Denied => "denied".into(),
            Verdict::UnknownType => "unknown_type".into(),
            Verdict::BadBody(why) => format!("bad_body: {why}"),
        }
    }

    pub fn is_ok(&self) -> bool {
        *self == Verdict::Ok
    }
}

/// The row of `t`, if the schema has it.
pub fn message(t: &str) -> Option<&'static Message> {
    MESSAGES.iter().find(|m| m.t == t)
}

/// The areas a page of `kind` may send; `None` for a kind the schema does not know.
pub fn areas(kind: &str) -> Option<&'static [&'static str]> {
    KINDS.iter().find(|(k, _)| *k == kind).map(|(_, a)| *a)
}

/// The allow-list (plan/03 §4.4 end), with automation areas only in automation builds.
pub fn area_allowed(kind: &str, area: &str, automation: bool) -> bool {
    if AUTOMATION_AREAS.contains(&area) && !automation {
        return false;
    }
    areas(kind).is_some_and(|a| a.contains(&area))
}

fn checker() -> &'static Checker {
    static C: OnceLock<Checker> = OnceLock::new();
    C.get_or_init(|| Checker::new(generated::TABLES).expect("generated tables are valid"))
}

fn body_check(def: &str, object_body: bool, b: Option<&Value>) -> Verdict {
    let empty = Value::Object(Map::new());
    let b = match b {
        None | Some(Value::Null) if object_body => Some(&empty),
        None | Some(Value::Null) => None,
        Some(v) => Some(v),
    };
    // `Any` takes nothing, too.
    if b.is_none() && !object_body {
        return Verdict::Ok;
    }
    match checker().validate(def, b) {
        e if e.is_empty() => Verdict::Ok,
        e => Verdict::BadBody(e),
    }
}

/// The verdict on a page → host envelope from an island of `kind` that the session already
/// parsed. Order: the kind's allow-list, the type, request or event, the body.
pub fn check_page(kind: &str, automation: bool, env: &Envelope) -> Verdict {
    let area = env.t.split_once('.').map_or("", |(a, _)| a);
    if !area_allowed(kind, area, automation) {
        return Verdict::Denied;
    }
    let row = message(&env.t);
    if env.re.is_some() {
        // A reply to a host request carries the request's type.
        let Some(row) = row.filter(|r| r.dir.host_sends() && r.req) else {
            return Verdict::UnknownType;
        };
        return match (env.ok, row.reply_body) {
            (Some(true), Some(def)) => body_check(def, row.reply_object_body, env.b.as_ref()),
            _ => Verdict::Ok,
        };
    }
    let Some(row) = row.filter(|r| r.dir.page_sends()) else {
        return Verdict::UnknownType;
    };
    if env.id.is_some() != row.req {
        return Verdict::BadBody("request or event used the wrong way".into());
    }
    body_check(row.body, row.object_body, env.b.as_ref())
}

/// The same for what the host sends (a debug check on every post; the golden cases).
pub fn check_host(env: &Envelope) -> Verdict {
    let row = message(&env.t);
    if env.re.is_some() {
        let Some(row) = row.filter(|r| r.dir.page_sends() && r.req) else {
            return Verdict::UnknownType;
        };
        if env.ok != Some(true) {
            return Verdict::Ok;
        }
        if let Some(reply) = row.reply {
            return Verdict::BadBody(format!("the reply to {} is {reply}", env.t));
        }
        return match row.reply_body {
            Some(def) => body_check(def, row.reply_object_body, env.b.as_ref()),
            None => Verdict::Ok,
        };
    }
    let Some(row) = row.filter(|r| r.dir.host_sends()) else {
        return Verdict::UnknownType;
    };
    if env.id.is_some() != row.req {
        return Verdict::BadBody("request or event used the wrong way".into());
    }
    body_check(row.body, row.object_body, env.b.as_ref())
}

/// A typed reply (`sys.init` for `sys.hello`) is checked as its own type's body.
pub fn check_typed_reply(env: &Envelope) -> Verdict {
    match message(&env.t) {
        Some(row) if env.re.is_some() && row.dir.host_sends() && !row.req => {
            body_check(row.body, row.object_body, env.b.as_ref())
        }
        _ => check_host(env),
    }
}

/// The s1-bridge policy for `kind`: its allowed areas (automation areas only in automation
/// builds). `None` when the kind has no handler (`web`) or is not in the schema.
pub fn policy(kind: &str, automation: bool) -> Option<Policy> {
    let list = areas(kind).filter(|a| !a.is_empty())?;
    if !origin::valid_kind(kind) {
        return None;
    }
    let extra: Vec<&str> = list
        .iter()
        .copied()
        .filter(|a| *a != "sys" && (automation || !AUTOMATION_AREAS.contains(a)))
        .collect();
    Some(Policy::new(kind, &extra, automation))
}

/// One island's bridge: the v0 session plus the v1 catalogue.
pub struct IslandBridge {
    session: Session,
    kind: &'static str,
    automation: bool,
}

impl IslandBridge {
    /// `None` for a kind with no handler (`web`) or one the schema does not know.
    pub fn new(kind: &str, platform: Platform, automation: bool) -> Option<Self> {
        let policy = policy(kind, automation)?;
        let kind = KINDS.iter().find(|(k, _)| *k == kind)?.0;
        let mut session = Session::new(policy, platform);
        session.pass_sys_types(
            MESSAGES
                .iter()
                .filter(|m| m.area == "sys" && m.dir.page_sends() && !m.v0)
                .map(|m| m.t.to_string()),
        );
        Some(Self {
            session,
            kind,
            automation,
        })
    }

    pub fn kind(&self) -> &'static str {
        self.kind
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// One page → host message: the session's checks, then the catalogue's. A refused request
    /// is answered with the matching error; a refused event or reply is only counted.
    pub fn receive(&mut self, from: &str, raw: &str, now: Instant) -> Received {
        let got = self.session.receive(from, raw, now);
        let env = match &got.inbound {
            Inbound::App(env) | Inbound::Reply(env) => env.clone(),
            _ => return got,
        };
        let verdict = check_page(self.kind, self.automation, &env);
        let (why, code) = match verdict {
            Verdict::Ok => return got,
            Verdict::Denied => (Refusal::Denied, ErrorCode::Denied),
            Verdict::UnknownType => (Refusal::UnknownType, ErrorCode::UnknownType),
            Verdict::BadBody(_) => (Refusal::BadBody, ErrorCode::BadBody),
        };
        let c = &mut self.session.counts;
        match why {
            Refusal::Denied => c.denied += 1,
            Refusal::UnknownType => c.unknown_type += 1,
            _ => c.bad_body += 1,
        }
        Received {
            inbound: Inbound::Dropped(why),
            reply: env
                .is_request()
                .then(|| Envelope::reply_err(&env, code, None)),
        }
    }
}

#[cfg(test)]
mod tests;
