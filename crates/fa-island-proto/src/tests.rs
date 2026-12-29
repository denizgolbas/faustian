//! The golden cases (`schema/tests/island-bridge.golden.json`, shared with the Node test), bridge
//! v0's own wire texts (`s1-bridge/testdata/golden.json`) read as v1, and the allow-list end to
//! end through [`IslandBridge`].

use std::time::Instant;

use s1_bridge::{
    envelope::{self, Envelope, ErrorCode},
    origin::Platform,
    session::{Inbound, Refusal},
};
use serde_json::{Value, json};

use super::*;
use crate::generated::{HostToPage, PageToHost};

const GOLDEN: &str = include_str!("../../../schema/tests/island-bridge.golden.json");
const V0_GOLDEN: &str = include_str!("../../s1-bridge/testdata/golden.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).unwrap()
}

fn env_of(v: &Value) -> Envelope {
    serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"))
}

/// A kind that may send `area` (chat first).
fn kind_for(area: &str) -> &'static str {
    ["chat", "shell", "viewer", "term"]
        .into_iter()
        .find(|k| area_allowed(k, area, true))
        .unwrap_or("chat")
}

/// JSON equality with numbers compared by value (`1` and `1.0` are the same number).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn every_type_has_one_sample_and_no_more() {
    let g = golden();
    let samples = g["samples"].as_object().unwrap();
    for m in MESSAGES {
        assert!(samples.contains_key(m.t), "no golden sample for {}", m.t);
        assert_eq!(
            samples[m.t].get("reply").is_some(),
            m.req && m.reply.is_none(),
            "{}: a request (with no typed reply) has a reply sample, nothing else does",
            m.t
        );
    }
    for t in samples.keys() {
        assert!(message(t).is_some(), "sample for unknown type {t}");
    }
}

#[test]
fn samples_pass_and_round_trip_through_the_types() {
    let g = golden();
    let mut id = 0;
    for m in MESSAGES {
        let s = &g["samples"][m.t];
        let b = s["b"].clone();
        let mut next = || {
            id += 1;
            Some(id)
        };
        let env = Envelope {
            id: if m.req { next() } else { None },
            ..Envelope::event(m.t, Some(b.clone()))
        };
        if m.dir.page_sends() {
            assert_eq!(
                check_page(kind_for(m.area), true, &env),
                Verdict::Ok,
                "page {}",
                m.t
            );
            let typed = PageToHost::decode(m.t, Some(b.clone()))
                .unwrap()
                .unwrap_or_else(|e| panic!("{}: {e}", m.t));
            assert_eq!(typed.t(), m.t);
            assert!(same(&typed.body(), &b), "{}: {} ≠ {b}", m.t, typed.body());
        }
        if m.dir.host_sends() {
            if m.t == t::SYS_INIT {
                let reply = Envelope::reply_ok(
                    &Envelope::request(t::SYS_HELLO, 1, None),
                    m.t,
                    Some(b.clone()),
                );
                assert_eq!(check_typed_reply(&reply), Verdict::Ok);
            } else {
                assert_eq!(check_host(&env), Verdict::Ok, "host {}", m.t);
            }
            let typed = HostToPage::decode(m.t, Some(b.clone()))
                .unwrap()
                .unwrap_or_else(|e| panic!("{}: {e}", m.t));
            assert!(same(&typed.body(), &b), "{}: {} ≠ {b}", m.t, typed.body());
        }
        if let Some(reply) = s.get("reply") {
            let req = Envelope::request(m.t, 9, Some(b.clone()));
            let ok = Envelope::reply_ok(&req, m.t, Some(reply.clone()));
            let v = if m.dir.page_sends() {
                check_host(&ok)
            } else {
                check_page(kind_for(m.area), true, &ok)
            };
            assert_eq!(v, Verdict::Ok, "reply to {}", m.t);
        }
        // Every sample is also a valid wire text for bridge v0's parser.
        let wire = env.to_json();
        assert!(envelope::parse(&wire).is_ok(), "{wire}");
    }
}

#[test]
fn golden_cases_give_their_verdicts() {
    let g = golden();
    for c in g["cases"].as_array().unwrap() {
        let env = env_of(&c["env"]);
        let got = match c["side"].as_str().unwrap() {
            "page" => check_page(
                c["kind"].as_str().unwrap(),
                c["automation"].as_bool().unwrap(),
                &env,
            ),
            _ => check_host(&env),
        };
        assert_eq!(got.word(), c["verdict"].as_str().unwrap(), "{}", c["name"]);
    }
}

/// A v0 page stays readable: every `sys` message bridge v0's page and host put on the wire is a
/// v1 message with a fitting body.
#[test]
fn bridge_v0_wire_texts_are_v1_messages() {
    let g: Value = serde_json::from_str(V0_GOLDEN).unwrap();
    let mut seen = 0;
    for case in g["page_to_host"].as_array().unwrap() {
        let env = envelope::parse(case["wire"].as_str().unwrap()).unwrap();
        if env.t.starts_with("sys.") {
            assert_eq!(check_page("chat", false, &env), Verdict::Ok, "{}", env.t);
            seen += 1;
        }
    }
    for case in g["host_to_page"].as_array().unwrap() {
        let script = case["script"].as_str().unwrap();
        let json = script
            .strip_prefix("window.__faustian&&window.__faustian.receive(")
            .and_then(|s| s.strip_suffix(");"))
            .unwrap();
        if let Ok(env) = envelope::parse(json)
            && env.t.starts_with("sys.")
        {
            assert_eq!(check_host(&env), Verdict::Ok, "{}", env.t);
            seen += 1;
        }
        for reply in case["replies"].as_array().unwrap() {
            let env = envelope::parse(reply.as_str().unwrap()).unwrap();
            if env.t.starts_with("sys.") {
                assert_eq!(check_page("chat", false, &env), Verdict::Ok, "{}", env.t);
                seen += 1;
            }
        }
    }
    let init = g["init_reply"].as_str().unwrap();
    let json = &init["window.__faustian&&window.__faustian.receive(".len()..init.len() - 2];
    assert_eq!(
        check_typed_reply(&envelope::parse(json).unwrap()),
        Verdict::Ok
    );
    // v0's sys.init is what s1-bridge's session sends today: it must stay a valid v1 Init.
    let init: Value = serde_json::to_value(
        s1_bridge::session::Session::new(policy("chat", false).unwrap(), Platform::Linux)
            .init_body(),
    )
    .unwrap();
    assert!(HostToPage::decode(t::SYS_INIT, Some(init)).unwrap().is_ok());
    assert!(seen >= 3, "v0's golden file lost its sys messages ({seen})");
}

/// The schema's envelope and limits are bridge v0's.
#[test]
fn the_envelope_is_bridge_v0s() {
    assert_eq!(generated::VERSION, envelope::VERSION);
    assert_eq!(generated::PROTO, s1_bridge::sys::PROTO);
    assert_eq!(generated::MAX_MESSAGE, envelope::MAX_MESSAGE);
    assert_eq!(generated::MAX_TYPE, envelope::MAX_TYPE_LEN);
    assert_eq!(generated::MAX_ERR_MSG, envelope::MAX_ERR_MSG);
    assert_eq!(
        generated::RATE_PER_SECOND,
        s1_bridge::session::RATE_PER_SECOND
    );
    let codes: Vec<String> = [
        ErrorCode::UnknownType,
        ErrorCode::BadBody,
        ErrorCode::Denied,
        ErrorCode::NotFound,
        ErrorCode::TooLarge,
        ErrorCode::Rate,
        ErrorCode::Failed,
    ]
    .iter()
    .map(|c| {
        serde_json::to_value(c)
            .unwrap()
            .as_str()
            .unwrap()
            .to_string()
    })
    .collect();
    assert_eq!(codes, generated::ERROR_CODES);
    for m in MESSAGES {
        assert!(envelope::valid_type(m.t), "{}", m.t);
    }
}

fn bridge(kind: &str, automation: bool) -> IslandBridge {
    IslandBridge::new(kind, Platform::Linux, automation).unwrap()
}

const FROM_CHAT: &str = "faustian-island://chat/index.html";

#[test]
fn a_denied_type_is_rejected_end_to_end() {
    let mut b = bridge("chat", false);
    let now = Instant::now();
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"shell.openPage","id":4,"b":{"page":"ayarlar"}}"#,
        now,
    );
    assert_eq!(r.inbound, Inbound::Dropped(Refusal::Denied));
    let reply = r.reply.unwrap();
    assert_eq!(
        (reply.re, reply.err.unwrap().code),
        (Some(4), ErrorCode::Denied)
    );
    // An automation area outside an automation build: denied too.
    let r = b.receive(FROM_CHAT, r#"{"v":1,"t":"test.event","b":{}}"#, now);
    assert_eq!(r.inbound, Inbound::Dropped(Refusal::Denied));
    assert_eq!(b.session().counts.denied, 2);
    // web has no handler at all; an unknown kind neither.
    assert!(IslandBridge::new("web", Platform::Linux, true).is_none());
    assert!(IslandBridge::new("probe", Platform::Linux, true).is_none());
}

#[test]
fn the_catalogue_checks_what_the_session_lets_through() {
    let mut b = bridge("chat", true);
    let now = Instant::now();
    let hello = r#"{"v":1,"t":"sys.hello","id":1,"b":{"proto":1,"kind":"chat","page":"1"}}"#;
    let r = b.receive(FROM_CHAT, hello, now);
    assert!(matches!(r.inbound, Inbound::Hello(_)));
    let init = r.reply.unwrap();
    assert_eq!(check_typed_reply(&init), Verdict::Ok);
    // v1's new sys types pass through the v0 session.
    let r = b.receive(FROM_CHAT, r#"{"v":1,"t":"sys.painted","b":{"seq":1}}"#, now);
    assert!(matches!(r.inbound, Inbound::App(ref e) if e.t == "sys.painted"));
    // Unknown type in an allowed area, bad body, wrong way: refused, requests answered.
    for (raw, why, code) in [
        (
            r#"{"v":1,"t":"chat.nope","id":2}"#,
            Refusal::UnknownType,
            Some(ErrorCode::UnknownType),
        ),
        (
            r#"{"v":1,"t":"chat.send","b":{"text":1}}"#,
            Refusal::BadBody,
            None,
        ),
        (
            r#"{"v":1,"t":"ui.menu","b":{"x":1,"y":1,"items":[]}}"#,
            Refusal::BadBody,
            None,
        ),
        (
            r#"{"v":1,"t":"chat.cancel","id":3}"#,
            Refusal::BadBody,
            Some(ErrorCode::BadBody),
        ),
        (
            r#"{"v":1,"t":"theme.set","b":{}}"#,
            Refusal::UnknownType,
            None,
        ),
        (
            r#"{"v":1,"t":"sys.nope","id":5}"#,
            Refusal::UnknownType,
            Some(ErrorCode::UnknownType),
        ),
    ] {
        let r = b.receive(FROM_CHAT, raw, now);
        assert_eq!(r.inbound, Inbound::Dropped(why), "{raw}");
        assert_eq!(r.reply.and_then(|e| e.err).map(|e| e.code), code, "{raw}");
    }
    // A good one.
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.send","b":{"text":"x","attachments":[],"mode":"steer"}}"#,
        now,
    );
    assert!(matches!(r.inbound, Inbound::App(_)));
    // A handed-over chat's "Sohbeti aç": from the page only, with nothing in it (the pane
    // reads the chat from its meta).
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.openHandedFrom","b":{}}"#,
        now,
    );
    assert!(matches!(r.inbound, Inbound::App(ref e) if e.t == t::CHAT_OPEN_HANDED_FROM));
    assert!(message(t::CHAT_OPEN_HANDED_FROM).is_some_and(|m| m.dir.page_sends() && !m.req));
    // Faustian's automatic approval, on as the page confirmed it.
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.autoApprove","b":{"on":true,"confirmed":"yes"}}"#,
        now,
    );
    assert!(
        matches!(r.inbound, Inbound::App(ref e) if e.t == t::CHAT_AUTO_APPROVE
        && e.b.as_ref().is_some_and(|b| b["confirmed"] == "yes"))
    );
    // A reach card's "Sohbeti aç": the card it is on.
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.openFrom","b":{"item":"r1"}}"#,
        now,
    );
    assert!(matches!(r.inbound, Inbound::App(ref e) if e.t == t::CHAT_OPEN_FROM));
    // A balance card's buttons: the free model, the card it is on; another account, the card and
    // the account picked (without one: refused).
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.balanceFree","b":{"item":"b1"}}"#,
        now,
    );
    assert!(matches!(r.inbound, Inbound::App(ref e) if e.t == t::CHAT_BALANCE_FREE));
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.balanceOther","b":{"item":"b1","account":"claude-2"}}"#,
        now,
    );
    assert!(matches!(r.inbound, Inbound::App(ref e) if e.t == t::CHAT_BALANCE_OTHER));
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.balanceOther","b":{"item":"b1"}}"#,
        now,
    );
    assert_eq!(r.inbound, Inbound::Dropped(Refusal::BadBody));
    // An MCP sign-in card's buttons: the card and the choice, nothing else (without the choice:
    // refused); the page has no address to send.
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.signin","b":{"item":"s1","accept":true}}"#,
        now,
    );
    assert!(matches!(r.inbound, Inbound::App(ref e) if e.t == t::CHAT_SIGNIN));
    let r = b.receive(
        FROM_CHAT,
        r#"{"v":1,"t":"chat.signin","b":{"item":"s1"}}"#,
        now,
    );
    assert_eq!(r.inbound, Inbound::Dropped(Refusal::BadBody));
    // Where the page is (chat.view): with what it opened; an id longer than an item's is refused.
    let view = |opened: &str| {
        format!(
            r#"{{"v":1,"t":"chat.view","b":{{"anchor":"a","offset":-3.5,"atBottom":false,"scrollTop":40,"opened":["{opened}"],"sub":"s"}}}}"#
        )
    };
    let r = b.receive(FROM_CHAT, &view("step:a"), now);
    assert!(matches!(r.inbound, Inbound::App(ref e) if e.t == t::CHAT_VIEW));
    let r = b.receive(FROM_CHAT, &view(&"x".repeat(161)), now);
    assert_eq!(r.inbound, Inbound::Dropped(Refusal::BadBody));
    // A reply to the host's own request is checked against its reply body.
    let req = b
        .session_mut()
        .request(t::TEST_QUERY, Some(json!({"selector": "a"})));
    let raw = format!(
        r#"{{"v":1,"t":"test.query","re":{},"ok":true,"b":1}}"#,
        req.id.unwrap()
    );
    assert!(matches!(
        b.receive(FROM_CHAT, &raw, now).inbound,
        Inbound::Reply(_)
    ));
    // The sender's origin is still the session's (s1_bridge::origin).
    let r = b.receive("faustian-island://shell/index.html", hello, now);
    assert_eq!(r.inbound, Inbound::Dropped(Refusal::ForeignOrigin));
}

#[test]
fn policies_follow_the_allow_list() {
    let p = policy("shell", false).unwrap();
    assert!(p.areas.contains(&"shell".to_string()));
    assert!(!p.areas.contains(&"chat".to_string()));
    assert!(!p.areas.contains(&"test".to_string()));
    assert!(
        policy("shell", true)
            .unwrap()
            .areas
            .contains(&"test".to_string())
    );
    assert!(policy("web", true).is_none());
}

const HELLO_CHAT: &str =
    r#"{"v":1,"t":"sys.hello","id":1,"b":{"proto":1,"kind":"chat","page":"1"}}"#;

#[test]
fn nothing_but_hello_is_taken_before_hello() {
    let mut b = bridge("chat", false);
    let now = Instant::now();
    let send = r#"{"v":1,"t":"chat.send","b":{"text":"x","attachments":[],"mode":"queue"}}"#;
    let ask = r#"{"v":1,"t":"chat.fetchEarlier","id":9,"b":{"before":"a","count":1}}"#;
    assert_eq!(
        b.receive(FROM_CHAT, send, now).inbound,
        Inbound::Dropped(Refusal::Denied)
    );
    let r = b.receive(FROM_CHAT, ask, now);
    assert_eq!(r.inbound, Inbound::Dropped(Refusal::Denied));
    assert_eq!(
        r.reply.and_then(|e| e.err).map(|e| e.code),
        Some(ErrorCode::Denied)
    );
    let ready = r#"{"v":1,"t":"sys.ready","b":{"paintedMs":1}}"#;
    assert_eq!(
        b.receive(FROM_CHAT, ready, now).inbound,
        Inbound::Dropped(Refusal::Denied)
    );
    assert!(matches!(
        b.receive(FROM_CHAT, HELLO_CHAT, now).inbound,
        Inbound::Hello(_)
    ));
    assert!(matches!(
        b.receive(FROM_CHAT, send, now).inbound,
        Inbound::App(_)
    ));
    assert!(matches!(
        b.receive(FROM_CHAT, ready, now).inbound,
        Inbound::Ready(_)
    ));
}

#[test]
fn link_open_takes_web_addresses_only() {
    let mut b = bridge("chat", false);
    let now = Instant::now();
    b.receive(FROM_CHAT, HELLO_CHAT, now);
    let open = |url: &str| {
        json!({ "v": 1, "t": "link.open", "b": { "url": url, "where": "browser" } }).to_string()
    };
    for url in [
        "https://example.com/a",
        "HTTP://example.com",
        "http://localhost:8080/x?y=1",
    ] {
        assert!(
            matches!(
                b.receive(FROM_CHAT, &open(url), now).inbound,
                Inbound::App(_)
            ),
            "{url}"
        );
    }
    for url in [
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "java\tscript:alert(1)",
        " https://example.com",
        "file:///etc/passwd",
        "mailto:a@example.com",
        "data:text/html,x",
        "https://exa mple.com",
        "",
    ] {
        assert_eq!(
            b.receive(FROM_CHAT, &open(url), now).inbound,
            Inbound::Dropped(Refusal::BadBody),
            "{url:?}"
        );
    }
}

#[test]
fn init_carries_state_bind_and_visibility_and_a_saved_state_comes_back() {
    let mut b = bridge("chat", false);
    let now = Instant::now();
    b.set_bind(Some("w1:c1"), None);
    b.set_visibility("warm");
    b.set_state(Some(json!({ "draft": "half a mess" })));
    let init = b.receive(FROM_CHAT, HELLO_CHAT, now).reply.unwrap();
    assert_eq!(check_typed_reply(&init), Verdict::Ok);
    let body = init.b.unwrap();
    assert_eq!(body["bind"]["chat"], "w1:c1");
    assert_eq!(body["visibility"], "warm");
    assert_eq!(body["state"]["draft"], "half a mess");
    // The page saves; a reload's sys.init gives it back, and the host can keep it.
    let save = r#"{"v":1,"t":"sys.stateSave","b":{"data":{"draft":"half a message"}}}"#;
    assert!(matches!(
        b.receive(FROM_CHAT, save, now).inbound,
        Inbound::App(_)
    ));
    assert_eq!(b.state().unwrap()["draft"], "half a message");
    let again = r#"{"v":1,"t":"sys.hello","id":2,"b":{"proto":1,"kind":"chat","page":"1"}}"#;
    let init = b.receive(FROM_CHAT, again, now).reply.unwrap();
    assert_eq!(init.b.unwrap()["state"]["draft"], "half a message");
}

#[test]
fn web_url_is_strict_about_the_scheme() {
    assert!(web_url("https://a.example"));
    assert!(!web_url("httpx://a.example"));
    assert!(!web_url("https:/\n/a.example"));
    assert!(!web_url("ğhttps://a.example"));
}

/// chat.draft's `note` (why a message came back) and attach.cancel (an attachment taken off) are
/// additive: a draft without a note is as before, one with a long note is refused, and
/// attach.cancel is an event a chat or shell page may send.
#[test]
fn a_drafts_note_and_attach_cancel_are_read() {
    let draft = |b: Value| Envelope::event("chat.draft", Some(b));
    assert!(check_host(&draft(json!({"text": "hi", "prepend": true}))).is_ok());
    assert!(
        check_host(&draft(
            json!({"text": "hi", "note": "\"a.png\" saklanamadı"})
        ))
        .is_ok()
    );
    let long = "x".repeat(2001);
    assert!(!check_host(&draft(json!({"text": "hi", "note": long}))).is_ok());
    assert!(!check_host(&draft(json!({"text": "hi", "note": 7}))).is_ok());
    let typed: generated::body::ChatDraft =
        serde_json::from_value(json!({"text": "hi", "note": "why"})).unwrap();
    assert_eq!(typed.note.as_deref(), Some("why"));

    let cancel = Envelope::event("attach.cancel", Some(json!({"token": "a1"})));
    for kind in ["chat", "shell"] {
        assert!(check_page(kind, false, &cancel).is_ok(), "{kind}");
    }
    let asked = Envelope::request("attach.cancel", 1, Some(json!({"token": "a1"})));
    assert!(
        !check_page("chat", false, &asked).is_ok(),
        "an event, not a request"
    );
    let none = Envelope::event("attach.cancel", Some(json!({})));
    assert!(
        !check_page("chat", false, &none).is_ok(),
        "the token is needed"
    );
    assert!(matches!(
        PageToHost::decode("attach.cancel", Some(json!({"token": "a1"}))),
        Some(Ok(PageToHost::AttachCancel(_)))
    ));
}

/// chat.limits {draftMax} goes only to a page, and only a most chat.draftMax may have.
#[test]
fn the_limits_a_chat_page_says_are_read() {
    let limits = |b: Value| Envelope::event("chat.limits", Some(b));
    assert!(check_host(&limits(json!({"draftMax": 100_000}))).is_ok());
    for bad in [
        json!({"draftMax": 0}),
        json!({"draftMax": 1_000_001}),
        json!({"draftMax": "x"}),
        json!({}),
    ] {
        assert!(!check_host(&limits(bad.clone())).is_ok(), "{bad}");
    }
    assert!(
        !check_page("chat", false, &limits(json!({"draftMax": 10}))).is_ok(),
        "the host's, not the page's"
    );
    let typed: generated::body::ChatLimits =
        serde_json::from_value(json!({"draftMax": 10_000})).unwrap();
    assert_eq!(typed.draft_max, 10_000);
}

#[test]
fn a_pick_and_the_files_added_by_their_path_are_read() {
    let pick = Envelope::event("attach.pick", Some(json!({})));
    for kind in ["chat", "shell"] {
        assert!(check_page(kind, false, &pick).is_ok(), "{kind}");
    }
    assert!(matches!(
        PageToHost::decode("attach.pick", Some(json!({}))),
        Some(Ok(PageToHost::AttachPick(_)))
    ));
    let added = |b: Value| Envelope::event("attach.added", Some(b));
    let file = json!({"name": "notes.pdf", "mime": "", "size": 7, "token": "a1"});
    assert!(check_host(&added(json!({"files": [file]}))).is_ok());
    assert!(
        check_host(&added(
            json!({"files": [], "refused": "attachment_too_many"})
        ))
        .is_ok()
    );
    assert!(
        !check_host(&added(json!({}))).is_ok(),
        "the files are needed"
    );
    assert!(
        !check_host(&added(json!({"files": [{"name": "a"}]}))).is_ok(),
        "each with its token"
    );
}

/// The terminal's island (fpbz85) sends its own messages and the common ones, and a web link the
/// user asked to open from its menu (`link.open`, http and https only, as any page's); nothing
/// that opens a file, a diff, writes the clipboard or does another page's action: a program's
/// output cannot become one.
/// Its input is checked like any body (no more than the schema's 64 KiB of text at once). A tab
/// it picks or closes is a terminal's id, nothing else (closing may say the user is sure), and a
/// name it gives one is at most the hub's 200 characters; its
/// tabs come from the host, and so do why a terminal did not open, the question before a
/// running one is closed, and whether the drawer is maximised (the page asks for it, ⇧Esc).
#[test]
fn the_terminal_island_sends_only_its_own_messages() {
    let env = |t: &str, b: Value| Envelope::event(t, Some(b));
    for ok in [
        env("term.input", json!({"data": "ls ışık\r"})),
        env("term.resize", json!({"cols": 120, "rows": 30})),
        env("term.restart", json!({})),
        env("term.rerun", json!({})),
        env(
            "term.toChat",
            json!({"text": "sh terminalinin son satırları:\n```\nx\n```\n"}),
        ),
        env("term.pick", json!({"term": "t2"})),
        env("term.new", json!({})),
        env("term.max", json!({})),
        env("term.input", json!({"data": "ls\r", "term": "t4"})),
        env("term.resize", json!({"cols": 60, "rows": 30, "term": "t4"})),
        env("term.restart", json!({"term": "t4"})),
        env("term.rerun", json!({"term": "t4"})),
        env("term.beside", json!({"cols": 60, "rows": 30})),
        env("term.close", json!({"term": "t2"})),
        env("term.close", json!({"term": "t2", "sure": true})),
        env("term.rename", json!({"term": "t2", "title": "derleme"})),
        env("term.rename", json!({"term": "t2", "title": ""})),
        env("ui.action", json!({"id": "drawer.toggle"})),
        env(
            "link.open",
            json!({"url": "https://example.com/", "where": "browser"}),
        ),
    ] {
        assert_eq!(check_page("term", false, &ok), Verdict::Ok, "{}", ok.t);
    }
    // Only a web address, as from any page.
    let mut b = bridge("term", false);
    let now = Instant::now();
    let from = "faustian-island://term/index.html";
    b.receive(
        from,
        r#"{"v":1,"t":"sys.hello","id":1,"b":{"proto":1,"kind":"term","page":"1"}}"#,
        now,
    );
    for (url, opens) in [
        ("https://example.com/yol", true),
        ("file:///etc/passwd", false),
        ("javascript:alert(1)", false),
    ] {
        let open = json!({"v": 1, "t": "link.open", "b": {"url": url, "where": "browser"}});
        let got = b.receive(from, &open.to_string(), now).inbound;
        assert_eq!(matches!(got, Inbound::App(_)), opens, "{url}: {got:?}");
    }
    for denied in [
        env("file.open", json!({"path": "/etc/passwd"})),
        env("clip.write", json!({"text": "x"})),
        env(
            "chat.send",
            json!({"text": "x", "attachments": [], "mode": "queue"}),
        ),
        env("shell.openPage", json!({"page": "ayarlar"})),
    ] {
        assert_eq!(
            check_page("term", false, &denied),
            Verdict::Denied,
            "{}",
            denied.t
        );
    }
    let big = env("term.input", json!({"data": "x".repeat(65_537)}));
    let long = env("term.toChat", json!({"text": "x".repeat(131_073)}));
    assert_ne!(
        check_page("term", false, &long),
        Verdict::Ok,
        "at most 128 KiB to a chat"
    );
    assert_ne!(check_page("term", false, &big), Verdict::Ok);
    assert_ne!(
        check_page("term", false, &env("term.pick", json!({}))),
        Verdict::Ok,
        "a pick names its terminal"
    );
    assert_ne!(
        check_page(
            "term",
            false,
            &env(
                "term.rename",
                json!({"term": "t2", "title": "x".repeat(201)})
            )
        ),
        Verdict::Ok,
        "a name no longer than the hub's"
    );
    assert_ne!(
        check_page("term", false, &env("term.rename", json!({"term": "t2"}))),
        Verdict::Ok,
        "a rename says the name"
    );
    let state = |b: Value| Envelope::event("term.state", Some(b));
    let no_claude = json!({"state": "failed", "why": "sign_in_no_claude",
                           "command": "curl -fsSL https://claude.ai/install.sh | bash"});
    assert!(check_host(&state(no_claude)).is_ok(), "why it did not open");
    let no_program = json!({"state": "failed", "why": "sign_in_no_program",
                            "tool": "DeepSeek", "via": "OpenCode"});
    assert!(
        check_host(&state(no_program)).is_ok(),
        "another tool's program"
    );
    assert!(
        !check_host(&state(
            json!({"state": "failed", "why": "sign_in_no_program", "tool": "x".repeat(65)})
        ))
        .is_ok(),
        "a name no longer than the hub's"
    );
    let stopped = json!({"state": "exited", "title": "make", "signal": "Terminated"});
    assert!(
        check_host(&state(stopped)).is_ok(),
        "the signal that ended it"
    );
    assert!(
        !check_host(&state(
            json!({"state": "failed", "command": "x".repeat(1001)})
        ))
        .is_ok(),
        "a command no longer than the schema's"
    );
    let tabs = |b: Value| Envelope::event("term.tabs", Some(b));
    let tab = json!({"term": "t1", "title": "zsh", "ended": false});
    assert!(check_host(&tabs(json!({"tabs": [tab], "shown": "t1"}))).is_ok());
    assert!(check_host(&tabs(json!({"tabs": []}))).is_ok(), "none shown");
    let failed = json!({"term": "t2", "title": "make", "ended": true, "failed": true});
    assert!(
        check_host(&tabs(json!({"tabs": [failed]}))).is_ok(),
        "ended with an error"
    );
    let sized = |b: Value| Envelope::event("term.sized", Some(b));
    assert!(
        check_host(&sized(json!({"max": true}))).is_ok(),
        "maximised"
    );
    assert!(!check_host(&sized(json!({}))).is_ok(), "says which");
    assert_ne!(
        check_page("term", false, &sized(json!({"max": true}))),
        Verdict::Ok,
        "the host says it, not the page"
    );
    assert!(
        !check_host(&tabs(
            json!({"tabs": [{"term": "t2", "title": "make", "ended": true, "failed": 2}]})
        ))
        .is_ok(),
        "failed is yes or no"
    );
    assert!(
        !check_host(&tabs(json!({"tabs": [{"term": "t1"}]}))).is_ok(),
        "each tab with its title and whether it ended"
    );
    // Closing a tab whose program runs: the host asks, naming the program when it is known.
    let ask = |b: Value| Envelope::event("term.ask", Some(b));
    assert!(check_host(&ask(json!({"term": "t1", "program": "vim"}))).is_ok());
    assert!(check_host(&ask(json!({"term": "t1"}))).is_ok(), "no name");
    assert!(
        !check_host(&ask(json!({"term": "t1", "program": "v".repeat(65)}))).is_ok(),
        "a name no longer than the hub's"
    );
    assert_ne!(
        check_page(
            "term",
            false,
            &env("term.close", json!({"term": "t1", "sure": "yes"}))
        ),
        Verdict::Ok,
        "sure is yes or no"
    );
    // ⌘L (agent.give) in the terminal: the host asks the page to give its error; the page
    // does not send it itself.
    let give = Envelope::event("term.give", Some(json!({})));
    assert!(check_host(&give).is_ok());
    assert_ne!(check_page("term", false, &give), Verdict::Ok, "the host's");
    // The drawer's split (⌘\\): the host says which terminals it shows, at most two, and
    // names the one each output is for; ⌘\\ and ⌥⌘←/→ are the host's to say.
    let layout = |b: Value| Envelope::event("term.layout", Some(b));
    assert!(check_host(&layout(json!({"terms": ["t1", "t4"]}))).is_ok());
    assert!(check_host(&layout(json!({"terms": ["t1"]}))).is_ok(), "one");
    assert!(
        !check_host(&layout(json!({"terms": ["t1", "t4", "t5"]}))).is_ok(),
        "at most two side by side"
    );
    assert!(
        !check_host(&layout(json!({"terms": ["x".repeat(65)]}))).is_ok(),
        "an id no longer than the hub's"
    );
    let output = Envelope::event("term.output", Some(json!({"data": "eA==", "term": "t4"})));
    assert!(check_host(&output).is_ok(), "output for the second");
    for host in ["term.split", "term.other"] {
        let e = Envelope::event(host, Some(json!({})));
        assert!(check_host(&e).is_ok(), "{host}");
        assert_ne!(
            check_page("term", false, &e),
            Verdict::Ok,
            "{host} is the host's"
        );
    }
    assert_ne!(
        check_page("term", false, &layout(json!({"terms": ["t1"]}))),
        Verdict::Ok,
        "the host lays them out"
    );
    assert_ne!(
        check_page("term", false, &env("term.beside", json!({}))),
        Verdict::Ok,
        "the new one's size"
    );
    // The chat's page cannot type into a terminal.
    let typed = env("term.input", json!({"data": "rm -rf ~\r"}));
    assert_eq!(check_page("chat", false, &typed), Verdict::Denied);
}
