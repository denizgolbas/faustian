//! The envelope from plan/03-ui-stack-deep.md §4.3: `{v, t, id?, re?, ok?, err?, b?}`.
//!
//! `v` is the major version (1). Requests carry `id`; a reply carries `re` and `ok`, plus `err`
//! when `ok` is false. Fire-and-forget messages have no `id`. The island id is never in a
//! message: each island has its own handler, so the host always knows the sender.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const VERSION: u8 = 1;
/// Per-message limit (plan §4.3: 1 MiB; `chat.update` is larger, but not in v0).
pub const MAX_MESSAGE: usize = 1 << 20;
pub const MAX_TYPE_LEN: usize = 48;
pub const MAX_ERR_MSG: usize = 500;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    /// Any JSON value is taken here so that a wrong version (`2`, `257`, `1.0`, `"1"`) is a
    /// version error rather than a JSON error; anything that is not a whole number 0–255
    /// reads as 0.
    #[serde(deserialize_with = "any_version")]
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

fn any_version<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(v.as_u64().and_then(|n| u8::try_from(n).ok()).unwrap_or(0))
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BridgeError {
    pub code: ErrorCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub msg: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    TooLarge(usize),
    Json(String),
    Version(u8),
    BadType(String),
    /// `re` without `ok`, `ok:false` without `err`, `err` with `ok:true`, `id` and `re` together.
    Shape(&'static str),
}

/// `t` is `<area>.<name>`: lowercase ASCII area, one dot, an ASCII-letter name; at most 48 bytes.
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

/// Parses one message. The size is checked before any JSON work.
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
    env.check_shape()?;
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

    /// A successful reply to `to`. `t` is the reply's own type: usually the request's, but
    /// the reply to `sys.hello` is `sys.init` (plan §4.4).
    pub fn reply_ok(to: &Envelope, t: &str, b: Option<Value>) -> Self {
        Self {
            re: to.id,
            ok: Some(true),
            ..Self::event(t, b)
        }
    }

    pub fn reply_err(to: &Envelope, code: ErrorCode, msg: Option<&str>) -> Self {
        Self {
            re: to.id,
            ok: Some(false),
            err: Some(BridgeError {
                code,
                msg: msg.map(|m| m.chars().take(MAX_ERR_MSG).collect()),
            }),
            ..Self::event(&to.t, None)
        }
    }

    pub fn is_request(&self) -> bool {
        self.id.is_some()
    }

    pub fn is_reply(&self) -> bool {
        self.re.is_some()
    }

    /// The text that goes over the wire.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("an envelope always serializes")
    }

    /// The script that hands this envelope to the page: `window.__faustian.receive(<json>)`.
    /// The argument is JSON, which is a JavaScript expression (ES2019 made U+2028/9 legal in
    /// strings), so nothing from the message is ever spliced in as code. The same script on
    /// all three engines: wry's `evaluate_script` is the one host → page path it offers. A
    /// host that can give the page a value with a script that is always the same takes the
    /// JSON back out of it ([`page_json`]).
    pub fn to_page_script(&self) -> String {
        format!("{PAGE_HEAD}{}{PAGE_TAIL}", self.to_json())
    }

    fn check_shape(&self) -> Result<(), ParseError> {
        if self.id.is_some() && self.re.is_some() {
            return Err(ParseError::Shape("id and re together"));
        }
        if self.id == Some(0) || self.re == Some(0) {
            return Err(ParseError::Shape("ids start at 1"));
        }
        match (self.re.is_some(), self.ok, &self.err) {
            (false, None, None) => Ok(()),
            (false, _, _) => Err(ParseError::Shape("ok or err without re")),
            (true, None, _) => Err(ParseError::Shape("re without ok")),
            (true, Some(true), Some(_)) => Err(ParseError::Shape("err with ok:true")),
            (true, Some(false), None) => Err(ParseError::Shape("ok:false without err")),
            (true, Some(_), _) => Ok(()),
        }
    }
}

/// What [`Envelope::to_page_script`] puts before the envelope's JSON, and after it.
const PAGE_HEAD: &str = "window.__faustian&&window.__faustian.receive(";
const PAGE_TAIL: &str = ");";

/// The envelope's JSON in a script [`Envelope::to_page_script`] made; none for another script.
/// A page keeps each script it was given by its text (WebKit's code cache), so a host that
/// can pass the page a value hands it this with a script that is always the same, and a page
/// given many envelopes keeps one script, not one per envelope.
pub fn page_json(script: &str) -> Option<&str> {
    let json = script.strip_prefix(PAGE_HEAD)?.strip_suffix(PAGE_TAIL)?;
    (json.starts_with('{') && json.ends_with('}')).then_some(json)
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
        assert!(valid_type(&format!("sys.{}", "a".repeat(44))));
        assert!(!valid_type(&format!("sys.{}", "a".repeat(45))));
    }

    #[test]
    fn parse_checks_size_version_fields_type_and_shape() {
        assert!(matches!(
            parse(&"x".repeat(MAX_MESSAGE + 1)),
            Err(ParseError::TooLarge(_))
        ));
        assert_eq!(
            parse(r#"{"v":2,"t":"sys.hello"}"#),
            Err(ParseError::Version(2))
        );
        for v in ["257", "1.0", "\"1\"", "-1", "null", "[1]"] {
            assert_eq!(
                parse(&format!(r#"{{"v":{v},"t":"sys.hello"}}"#)),
                Err(ParseError::Version(0)),
                "v = {v}"
            );
        }
        assert!(matches!(
            parse(r#"{"t":"sys.hello"}"#),
            Err(ParseError::Json(_))
        ));
        assert_eq!(
            parse(r#"{"v":2,"t":"sys.hello"}"#),
            Err(ParseError::Version(2))
        );
        // The island id is never part of a message.
        assert!(matches!(
            parse(r#"{"v":1,"t":"sys.hello","island":3}"#),
            Err(ParseError::Json(_))
        ));
        assert!(matches!(
            parse(r#"{"v":1,"t":"bad type"}"#),
            Err(ParseError::BadType(_))
        ));
        for bad in [
            r#"{"v":1,"t":"sys.ping","id":1,"re":2,"ok":true}"#,
            r#"{"v":1,"t":"sys.ping","id":0}"#,
            r#"{"v":1,"t":"sys.ping","ok":true}"#,
            r#"{"v":1,"t":"sys.ping","re":1}"#,
            r#"{"v":1,"t":"sys.ping","re":1,"ok":false}"#,
            r#"{"v":1,"t":"sys.ping","re":1,"ok":true,"err":{"code":"failed"}}"#,
        ] {
            assert!(matches!(parse(bad), Err(ParseError::Shape(_))), "{bad}");
        }
        let env = parse(r#"{"v":1,"t":"sys.hello","id":7,"b":{"page":"x"}}"#).unwrap();
        assert_eq!(env.id, Some(7));
        assert!(env.is_request());
    }

    #[test]
    fn replies_carry_re_and_round_trip() {
        let req = Envelope::request("sys.hello", 9, None);
        let ok = Envelope::reply_ok(&req, "sys.init", Some(json!({"x": 1})));
        assert_eq!(
            (ok.re, ok.ok, ok.t.as_str()),
            (Some(9), Some(true), "sys.init")
        );
        let err = Envelope::reply_err(&req, ErrorCode::UnknownType, None);
        let text = err.to_json();
        assert_eq!(
            text,
            r#"{"v":1,"t":"sys.hello","re":9,"ok":false,"err":{"code":"unknown_type"}}"#
        );
        assert_eq!(parse(&text).unwrap(), err);
        let long = Envelope::reply_err(&req, ErrorCode::Failed, Some(&"é".repeat(900)));
        assert_eq!(long.err.unwrap().msg.unwrap().chars().count(), MAX_ERR_MSG);
    }

    #[test]
    fn page_script_embeds_json_not_code() {
        let env = Envelope::event(
            "sys.init",
            Some(json!({"kind": "probe\");alert(1);//\u{2028}</script>"})),
        );
        let js = env.to_page_script();
        assert!(js.starts_with("window.__faustian&&window.__faustian.receive({"));
        assert!(js.ends_with("});"));
        assert!(js.contains(r#"probe\");alert(1);//"#));
    }

    #[test]
    fn a_page_scripts_json_is_the_envelopes_and_no_other_script_has_one() {
        let env = Envelope::event(
            "sys.init",
            Some(json!({"kind": "probe\");alert(1);//\u{2028}</script>"})),
        );
        let js = env.to_page_script();
        assert_eq!(page_json(&js), Some(env.to_json().as_str()));
        assert_eq!(parse(page_json(&js).unwrap()).unwrap(), env);
        for other in [
            "window.frame()",
            "window.__faustian&&window.__faustian.receive(1);",
            "window.__faustian&&window.__faustian.receive({}); alert(1);",
            "",
        ] {
            assert_eq!(page_json(other), None, "{other}");
        }
    }
}
