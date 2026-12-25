//! The `sys` bodies of bridge v0 (plan/03-ui-stack-deep.md §4.4).
//!
//! | t | dir | body |
//! |---|---|---|
//! | `sys.hello` | page → host, request | [`Hello`] |
//! | `sys.init` | host → page, the reply to `sys.hello` | [`Init`] |
//! | `sys.ready` | page → host | [`Ready`] |
//! | `sys.ping` / `sys.pong` | host → page / page → host | [`Ping`] |
//!
//! Bodies accept unknown fields: inside a major version, changes are additive (plan §4.3).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The protocol major version a page speaks in `sys.hello.proto`.
pub const PROTO: u8 = 1;

pub const HELLO: &str = "sys.hello";
pub const INIT: &str = "sys.init";
pub const READY: &str = "sys.ready";
pub const PING: &str = "sys.ping";
pub const PONG: &str = "sys.pong";

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Hello {
    pub proto: u8,
    pub kind: String,
    /// The page's own version (semver), for logs.
    pub page: String,
    #[serde(default)]
    pub caps: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: String,
    pub mode: String,
    pub hc: bool,
    pub scale: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct Bind {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Init {
    pub theme: Theme,
    pub locale: String,
    pub strings: Map<String, Value>,
    /// `mac`, `win` or `linux`.
    pub platform: String,
    pub reserved: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<Value>,
    pub test: bool,
    pub bind: Bind,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    /// Milliseconds from navigation start to the first paint the page saw.
    pub painted_ms: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ping {
    pub n: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bodies_take_the_plan_field_names() {
        let hello: Hello = serde_json::from_value(
            json!({"proto": 1, "kind": "bridge", "page": "0.1.0", "caps": ["x"], "later": 1}),
        )
        .unwrap();
        assert_eq!(hello.caps, ["x"]);
        let ready: Ready = serde_json::from_value(json!({"paintedMs": 12.5})).unwrap();
        assert_eq!(ready.painted_ms, 12.5);
        assert!(serde_json::from_value::<Ready>(json!({"painted_ms": 1})).is_err());
        assert!(serde_json::from_value::<Ping>(json!({"n": -1})).is_err());
        let init = Init {
            theme: Theme {
                name: "koyu".into(),
                mode: "dark".into(),
                hc: false,
                scale: 1.0,
            },
            locale: "tr".into(),
            strings: Map::new(),
            platform: "linux".into(),
            reserved: vec![],
            state: None,
            test: true,
            bind: Bind::default(),
        };
        assert_eq!(
            serde_json::to_value(&init).unwrap(),
            json!({"theme": {"name": "koyu", "mode": "dark", "hc": false, "scale": 1.0},
                   "locale": "tr", "strings": {}, "platform": "linux", "reserved": [],
                   "test": true, "bind": {}})
        );
    }
}
