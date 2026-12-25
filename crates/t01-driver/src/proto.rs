//! The driver's wire format: one JSON object per line, both ways, over a loopback TCP
//! connection the app opens to the runner (so the runner never polls for a socket file, and an
//! app started by `open -g -j` on macOS reaches it the same way).
//!
//! - app → runner, first line: [`Hello`] with the token the runner gave in the scratch home;
//! - runner → app: [`Request`] `{id, m, p}`;
//! - app → runner: [`Response`] `{re, ok, r?, err?}`. Calls may overlap: a `wait_for` in flight
//!   does not hold up other calls, and replies come in any order.
//!
//! Calls (`m`) and their params (`p`):
//!
//! | m | p | result |
//! |---|---|---|
//! | `query` | `{test_id?, role?, text?}` | `[Node]` of the last drawn frame |
//! | `tree` | `{}` | `{frame, nodes:[Node]}` |
//! | `click` | `{test_id}` | `{x, y, seq}`: window point clicked, event seq before the click |
//! | `type` | `{test_id?, text}` | `{seq}`; clicks `test_id` first if given |
//! | `key` | `{keys}` | `{seq, handled}`; GPUI keystroke syntax (`backspace`, `cmd-a`) |
//! | `wait_for` | `{cond, timeout_ms}` | [`WaitDone`] |
//! | `events` | `{after?}` | `[Event]` |
//! | `island.query` | `{selector}` | `[{tag, id, text, value, rect:[x,y,w,h]}]`, window coords |
//! | `island.click` | `{selector}` | `{}` |
//! | `island.type` | `{selector, text}` | `{value}` |
//! | `island.wait_for` | `{selector, text?, timeout_ms}` | `{text, evals, waited_ms}` |
//! | `island.eval` | `{js}` | the value the async function body returned (JSON) |
//! | `quit` | `{}` | `{}`, then the app exits 0 |
//!
//! `cond` is one of `{"event": name, "after": seq}`, `{"test_id": id, "text": t}`,
//! `{"test_id": id, "exists": bool}`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The first field of the app's hello line. Only automation builds contain it.
#[cfg(feature = "automation")]
pub const MARKER: &str = "faustian-driver-v0";

/// Env var / file name the runner and the app share in the scratch home.
pub const TOKEN_FILE: &str = "driver-token";
/// The runner's one-time token for the app, in the scratch home (owner-only from creation);
/// the app reads and deletes it at start. Never in argv or the environment (`ps eww` shows a
/// process's environment to other processes of the same user, even after `remove_var`).
pub const AUTH_FILE: &str = "runner-token";
/// The app refuses `--automation` unless the scratch home holds this file.
pub const SCRATCH_MARK: &str = ".faustian-scratch";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Hello {
    pub hello: String,
    pub token: String,
    pub pid: u32,
    pub os: String,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Request {
    pub id: u64,
    pub m: String,
    #[serde(default)]
    pub p: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Response {
    pub re: u64,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub err: Option<Fail>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fail {
    pub code: String,
    pub msg: String,
}

impl Response {
    pub fn ok(re: u64, r: Value) -> Self {
        Self {
            re,
            ok: true,
            r: Some(r),
            err: None,
        }
    }

    pub fn err(re: u64, code: &str, msg: impl Into<String>) -> Self {
        Self {
            re,
            ok: false,
            r: None,
            err: Some(Fail {
                code: code.into(),
                msg: msg.into(),
            }),
        }
    }
}

/// One native element of a drawn frame. `bounds` are logical pixels in window coordinates.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Node {
    pub test_id: String,
    pub role: String,
    pub text: String,
    pub bounds: [f32; 4],
    pub focused: bool,
    pub enabled: bool,
}

impl Node {
    pub fn center(&self) -> (f32, f32) {
        let [x, y, w, h] = self.bounds;
        (x + w / 2.0, y + h / 2.0)
    }
}

/// An app event: something the app says happened (a job finished, the island said hello).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub seq: u64,
    pub name: String,
    pub data: Value,
}

/// What to wait for.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Cond {
    /// An app event named `event` with a seq above `after`.
    Event {
        event: String,
        #[serde(default)]
        after: u64,
    },
    /// The element's text equals `text` in a drawn frame.
    Text { test_id: String, text: String },
    /// The element is (or is not) in a drawn frame.
    Exists { test_id: String, exists: bool },
}

/// The result of a `wait_for`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WaitDone {
    /// How many times the condition was checked: once when the wait was made, then once per
    /// thing that could change it (`relevant`). A poller checks it on a clock instead.
    pub evals: u32,
    /// What could change the condition while the wait was open: app events for an event
    /// wait, drawn frames for an element wait. Without polling `evals == 1 + relevant`.
    pub relevant: u32,
    /// App events emitted while the wait was open.
    pub events: u32,
    /// Frames drawn while the wait was open (a redraw poller shows here).
    pub frames: u32,
    pub waited_ms: f64,
    /// The frame that satisfied it (text and exists conditions).
    pub frame: u64,
    /// The event that satisfied it (event conditions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Event>,
}

/// True if `line` is the runner's auth line with exactly `token`.
pub fn auth_ok(line: &str, token: &str) -> bool {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        return false;
    };
    let Some(got) = v.get("auth").and_then(|a| a.as_str()) else {
        return false;
    };
    // Compare every byte, so the time taken does not tell how much matched.
    got.len() == token.len()
        && got
            .bytes()
            .zip(token.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn auth_line_must_match_exactly() {
        let t = "0123456789abcdef0123456789abcdef";
        assert!(auth_ok(&format!("{{\"auth\":\"{t}\"}}"), t));
        assert!(!auth_ok(
            "{\"auth\":\"0123456789abcdef0123456789abcdeX\"}",
            t
        ));
        assert!(!auth_ok("{\"auth\":\"0123\"}", t));
        assert!(!auth_ok("{\"id\":1,\"m\":\"quit\"}", t));
        assert!(!auth_ok("not json", t));
    }

    #[test]
    fn cond_forms_parse() {
        let c: Cond = serde_json::from_value(json!({"event": "job.done", "after": 3})).unwrap();
        assert_eq!(
            c,
            Cond::Event {
                event: "job.done".into(),
                after: 3
            }
        );
        let c: Cond = serde_json::from_value(json!({"test_id": "a", "text": "x"})).unwrap();
        assert!(matches!(c, Cond::Text { .. }));
        let c: Cond = serde_json::from_value(json!({"test_id": "a", "exists": false})).unwrap();
        assert!(matches!(c, Cond::Exists { exists: false, .. }));
        assert!(serde_json::from_value::<Cond>(json!({"test_id": "a"})).is_err());
    }

    #[test]
    fn response_round_trip() {
        let r = Response::err(4, "not_found", "no element top.x");
        let s = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Response>(&s).unwrap(), r);
        assert!(!s.contains("\"r\""));
    }
}
