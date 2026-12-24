//! Bridge v0: the first cut of the island envelope from plan/03-ui-stack-deep.md §4.3.
//!
//! `{v, t, id?, re?, ok?, err?, b?}`. `v` is the envelope's major version (1, as in the schema
//! excerpt); "v0" names this groundwork, which UI-S1.6 (wqeph2) turns into the full
//! `sys.hello/init/ready/ping` set with the JSON schema and the three-OS round-trip test.
//! The island id is never in a message: each island has its own handler.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const VERSION: u8 = 1;
/// Per-message limit (plan §4.3: 1 MiB; `chat.update` is larger, but not in this spike).
pub const MAX_MESSAGE: usize = 1 << 20;
const MAX_TYPE_LEN: usize = 48;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub v: u8,
    pub t: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub re: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub err: Option<BridgeError>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<Value>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct BridgeError {
    pub code: ErrorCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub msg: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    UnknownType,
    BadBody,
    Denied,
    NotFound,
    TooLarge,
    Rate,
    Failed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    TooLarge(usize),
    Json(String),
    Version(u8),
    BadType(String),
}

/// `t` is `<area>.<name>`: lowercase area, a dot, an ASCII name; at most 48 bytes.
pub fn valid_type(t: &str) -> bool {
    let Some((area, name)) = t.split_once('.') else {
        return false;
    };
    t.len() <= MAX_TYPE_LEN
        && !area.is_empty()
        && area.bytes().all(|c| c.is_ascii_lowercase())
        && !name.is_empty()
        && name.bytes().all(|c| c.is_ascii_alphabetic())
}

/// Parses one page -> host message. Size is checked before any JSON work.
pub fn parse(raw: &str) -> Result<Envelope, ParseError> {
    if raw.len() > MAX_MESSAGE {
        return Err(ParseError::TooLarge(raw.len()));
    }
    let env: Envelope = serde_json::from_str(raw).map_err(|e| ParseError::Json(e.to_string()))?;
    if env.v != VERSION {
        return Err(ParseError::Version(env.v));
    }
    if !valid_type(&env.t) {
        return Err(ParseError::BadType(env.t));
    }
    Ok(env)
}

impl Envelope {
    pub fn event(t: &str, b: Option<Value>) -> Self {
        Self {
            v: VERSION,
            t: t.into(),
            id: None,
            re: None,
            ok: None,
            err: None,
            b,
        }
    }

    pub fn request(t: &str, id: u32, b: Option<Value>) -> Self {
        Self {
            id: Some(id),
            ..Self::event(t, b)
        }
    }

    pub fn reply_ok(to: &Envelope, b: Option<Value>) -> Self {
        Self {
            re: to.id,
            ok: Some(true),
            ..Self::event(&to.t, b)
        }
    }

    pub fn reply_err(to: &Envelope, code: ErrorCode) -> Self {
        Self {
            re: to.id,
            ok: Some(false),
            err: Some(BridgeError { code, msg: None }),
            ..Self::event(&to.t, None)
        }
    }

    /// The script that hands this envelope to the page. The argument is JSON, which is a
    /// JavaScript expression (ES2019 made U+2028/9 legal in strings), so nothing from the
    /// message is ever spliced in as code. UI-S1.6 swaps this for `callAsyncJavaScript`
    /// with arguments.
    pub fn to_page_script(&self) -> String {
        let json = serde_json::to_string(self).expect("an envelope always serializes");
        format!("window.__faustian && window.__faustian.receive({json});")
    }
}

/// What the probe page can send, as the host sees it.
#[derive(Debug, PartialEq)]
pub enum Inbound {
    /// `sys.hello` request: reply, then send `sys.init`.
    Hello { id: Option<u32> },
    /// `sys.ready` event with the page's CSP and visibility report.
    Ready(ReadyReport),
    /// A reply to a host request (e.g. `sys.ping`).
    Reply { re: u32, ok: bool },
    /// `probe.size`: the page's viewport after a resize.
    Size(SizeReport),
    /// A known type whose body didn't match.
    BadBody { id: Option<u32> },
    /// Any other type; requests get `unknown_type`.
    Unknown { id: Option<u32> },
}

#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReadyReport {
    pub inline_script_ran: bool,
    pub csp_violations: u32,
    pub visibility: String,
}

#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct SizeReport {
    pub w: f32,
    pub h: f32,
    pub dpr: f32,
    pub kind: String,
}

pub fn classify(env: &Envelope) -> Inbound {
    if let Some(re) = env.re {
        return Inbound::Reply {
            re,
            ok: env.ok == Some(true),
        };
    }
    let body = || env.b.clone().unwrap_or(Value::Null);
    let id = env.id;
    match env.t.as_str() {
        "sys.hello" => Inbound::Hello { id },
        "sys.ready" => serde_json::from_value(body())
            .map(Inbound::Ready)
            .unwrap_or(Inbound::BadBody { id }),
        "probe.size" => serde_json::from_value(body())
            .map(Inbound::Size)
            .unwrap_or(Inbound::BadBody { id }),
        _ => Inbound::Unknown { id },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn type_pattern() {
        for ok in ["sys.hello", "probe.size", "chat.sendMessage"] {
            assert!(valid_type(ok), "{ok}");
        }
        for bad in [
            "",
            "sys",
            ".x",
            "sys.",
            "Sys.hello",
            "sys.he-llo",
            "a.b.c",
            "sys.1",
        ] {
            assert!(!valid_type(bad), "{bad}");
        }
        assert!(!valid_type(&format!("sys.{}", "a".repeat(45))));
    }

    #[test]
    fn parse_checks_size_version_fields_and_type() {
        assert!(matches!(
            parse(&"x".repeat(MAX_MESSAGE + 1)),
            Err(ParseError::TooLarge(_))
        ));
        assert_eq!(
            parse(r#"{"v":2,"t":"sys.hello"}"#),
            Err(ParseError::Version(2))
        );
        assert!(matches!(
            parse(r#"{"v":1,"t":"sys.hello","island":3}"#),
            Err(ParseError::Json(_))
        ));
        assert!(matches!(
            parse(r#"{"v":1,"t":"bad type"}"#),
            Err(ParseError::BadType(_))
        ));
        let env = parse(r#"{"v":1,"t":"sys.hello","id":7,"b":{"page":"probe"}}"#).unwrap();
        assert_eq!(env.id, Some(7));
        assert_eq!(classify(&env), Inbound::Hello { id: Some(7) });
    }

    #[test]
    fn replies_carry_re_and_round_trip() {
        let req = Envelope::request("sys.ping", 9, None);
        let ok = Envelope::reply_ok(&req, Some(json!({"x": 1})));
        assert_eq!(
            (ok.re, ok.ok, ok.t.as_str()),
            (Some(9), Some(true), "sys.ping")
        );
        let err = Envelope::reply_err(&req, ErrorCode::UnknownType);
        let text = serde_json::to_string(&err).unwrap();
        assert_eq!(
            text,
            r#"{"v":1,"t":"sys.ping","re":9,"ok":false,"err":{"code":"unknown_type"}}"#
        );
        assert_eq!(parse(&text).unwrap(), err);
        assert_eq!(classify(&err), Inbound::Reply { re: 9, ok: false });
    }

    #[test]
    fn classifies_probe_messages() {
        let size = Envelope::event(
            "probe.size",
            Some(json!({"w": 800, "h": 600, "dpr": 2, "kind": "raf"})),
        );
        assert!(matches!(classify(&size), Inbound::Size(SizeReport { w, .. }) if w == 800.0));
        let ready = Envelope::event(
            "sys.ready",
            Some(json!({"inlineScriptRan": false, "cspViolations": 1, "visibility": "hidden"})),
        );
        assert!(matches!(classify(&ready), Inbound::Ready(r) if !r.inline_script_ran));
        let bad = Envelope::request("probe.size", 3, Some(json!({"w": "wide"})));
        assert_eq!(classify(&bad), Inbound::BadBody { id: Some(3) });
        let other = Envelope::request("chat.send", 4, None);
        assert_eq!(classify(&other), Inbound::Unknown { id: Some(4) });
    }

    #[test]
    fn page_script_embeds_json_not_code() {
        let env = Envelope::event(
            "sys.init",
            Some(json!({"kind": "probe\");alert(1);//\u{2028}"})),
        );
        let js = env.to_page_script();
        assert!(js.starts_with("window.__faustian && window.__faustian.receive({"));
        assert!(js.ends_with("});"));
        assert!(js.contains(r#"probe\");alert(1);//"#));
    }
}
