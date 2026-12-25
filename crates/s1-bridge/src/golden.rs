//! Rust half of the golden wire test. The Node half (`js/bridge.test.mjs`) runs the real
//! `assets/bridge.js` against the same file, so a change on either side that alters the wire
//! fails one of the two.

use std::time::Instant;

use serde_json::Value;

use crate::{
    envelope::{self, Envelope},
    origin::Platform,
    session::{Policy, Session},
};

const GOLDEN: &str = include_str!("../testdata/golden.json");
const PREFIX: &str = "window.__faustian&&window.__faustian.receive(";

fn golden() -> Value {
    serde_json::from_str(GOLDEN).unwrap()
}

/// Rust accepts the text and writes back the same JSON value. Byte equality is not required:
/// bodies are `serde_json::Value`, whose maps are sorted without `preserve_order`, and JSON
/// objects are unordered anyway. The envelope's own fields come out in struct order
/// (`v, t, id, re, ok, err, b`), which is the order `bridge.js` writes them in.
fn round_trip(wire: &str) -> Envelope {
    let env = envelope::parse(wire).unwrap_or_else(|e| panic!("{wire}: {e:?}"));
    let back = env.to_json();
    assert_eq!(value(&back), value(wire), "{wire}");
    assert_eq!(top_keys(&back), top_keys(wire), "{wire}");
    env
}

fn value(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

/// The envelope's top-level keys in the order they appear in the text.
fn top_keys(json: &str) -> Vec<&'static str> {
    let mut found: Vec<(usize, &'static str)> = ["v", "t", "id", "re", "ok", "err", "b"]
        .into_iter()
        .filter_map(|k| json.find(&format!(r#""{k}":"#)).map(|at| (at, k)))
        .collect();
    found.sort();
    found.into_iter().map(|(_, k)| k).collect()
}

#[test]
fn page_messages_parse_and_serialize_identically() {
    for case in golden()["page_to_host"].as_array().unwrap() {
        round_trip(case["wire"].as_str().unwrap());
    }
}

#[test]
fn host_scripts_are_what_rust_writes() {
    for case in golden()["host_to_page"].as_array().unwrap() {
        let script = case["script"].as_str().unwrap();
        let json = script
            .strip_prefix(PREFIX)
            .unwrap()
            .strip_suffix(");")
            .unwrap();
        if let Ok(env) = envelope::parse(json) {
            let back = env.to_page_script();
            assert!(back.starts_with(PREFIX) && back.ends_with(");"));
            assert_eq!(value(&back[PREFIX.len()..back.len() - 2]), value(json));
        }
        for reply in case["replies"].as_array().unwrap() {
            round_trip(reply.as_str().unwrap());
        }
    }
}

#[test]
fn init_reply_is_what_the_session_sends() {
    let mut s = Session::new(Policy::new("bridge", &["probe"], true), Platform::Linux);
    let hello = golden()["page_to_host"][3]["wire"]
        .as_str()
        .unwrap()
        .to_string();
    let got = s.receive(
        "faustian-island://bridge/index.html",
        &hello,
        Instant::now(),
    );
    let script = golden()["init_reply"].as_str().unwrap().to_string();
    let json = &script[PREFIX.len()..script.len() - 2];
    assert_eq!(value(&got.reply.unwrap().to_json()), value(json));
}
