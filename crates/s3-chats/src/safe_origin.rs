//! The island origin on WebView2, as this crate relies on it: tests only.
//!
//! wry serves a custom protocol on WebView2 as `https://<scheme>.<host>/`, so bridge v0 used
//! to put the island kind where a top-level domain goes (`https://faustian-island.chat`), and
//! `chat`, `shell` and `web` are delegated TLDs. Until the decision of 25 Dec 2026 (plan/13)
//! this module spelled the origin with a reserved suffix itself, next to a bridge that did
//! not know it. The bridge now spells it (`s1_bridge::origin`,
//! `https://faustian-island.<kind>.localhost`) and the adapter is gone.
//!
//! What is left are the adapter's tests, moved onto this crate's own entry points
//! ([`Controller`], [`Pages`]): what the spike gives wry, what it accepts from a page and
//! what its scheme handler answers. They are the tests that fail when the suffix is applied
//! twice (`…chat.localhost.localhost`, which the bridge patch did while the adapter was
//! still here) or not at all.

use std::time::Instant;

use http::StatusCode;
use s1_bridge::origin::{self, Platform};
use serde_json::json;

use crate::{
    control::{Controller, Kind},
    pages::{Pages, Serving},
};

fn hello(kind: &str) -> String {
    json!({ "v": 1, "t": "sys.hello", "id": 1, "b": { "proto": 1, "kind": kind, "page": "t", "caps": [] } })
        .to_string()
}

/// Whether a page at `from` is taken for the chat island: its hello is answered, and
/// nothing is counted as coming from another origin.
fn accepted(platform: Platform, from: &str) -> bool {
    let mut c = Controller::new(platform);
    c.add(0, Kind::Chat, None, vec![], Instant::now());
    let answered = !c
        .on_message(0, from, &hello("chat"), Instant::now())
        .is_empty();
    let island = &c.islands[&0];
    assert_eq!(
        answered,
        island.foreign == 0,
        "{from}: the count and the session disagree"
    );
    assert_eq!(
        answered,
        island.session.counts.foreign_origin == 0,
        "{from}"
    );
    assert_eq!(answered, c.navigation_allowed(0, from), "{from}");
    answered
}

fn status(pages: &Pages, url: &str, platform: Platform) -> StatusCode {
    pages.respond(url, platform, Serving::Plan).status()
}

#[test]
fn spellings() {
    let win = Controller::new(Platform::Win);
    assert_eq!(
        win.origin(Kind::Chat),
        "https://faustian-island.chat.localhost"
    );
    assert_eq!(
        win.origin(Kind::Shell),
        "https://faustian-island.shell.localhost"
    );
    assert_eq!(
        win.start_url(Kind::Chat, "/index.html"),
        "faustian-island://chat.localhost/index.html"
    );
    for unix in [Platform::Linux, Platform::Mac] {
        let c = Controller::new(unix);
        assert_eq!(c.origin(Kind::Chat), "faustian-island://chat");
        assert_eq!(
            c.start_url(Kind::Chat, "/index.html"),
            "faustian-island://chat/index.html"
        );
    }
    // The suffix is there exactly once, and it is the bridge's.
    assert_eq!(origin::WIN_HOST_SUFFIX, ".localhost");
    for kind in [Kind::Chat, Kind::Shell] {
        assert_eq!(win.origin(kind).matches(".localhost").count(), 1);
        assert_eq!(win.start_url(kind, "/").matches(".localhost").count(), 1);
        assert_eq!(win.origin(kind), origin::origin(kind.name(), Platform::Win));
    }
    // What wry makes of the start URL (`<scheme>://<host>/…` → `https://<scheme>.<host>/…`)
    // is the origin the pages are checked against.
    let start = win.start_url(Kind::Chat, "/index.html");
    let host = start
        .strip_prefix("faustian-island://")
        .and_then(|rest| rest.split('/').next())
        .unwrap();
    assert_eq!(
        format!("https://faustian-island.{host}"),
        win.origin(Kind::Chat)
    );
}

#[test]
fn only_the_suffixed_origin_is_the_island() {
    let p = Platform::Win;
    for ok in [
        "https://faustian-island.chat.localhost",
        "https://faustian-island.chat.localhost/",
        "https://faustian-island.chat.localhost/index.html?x#y",
        "https://faustian-island.chat.localhost?x",
    ] {
        assert!(accepted(p, ok), "{ok}");
    }
    for bad in [
        // Bridge v0's spelling is another origin now, and so is every look-alike.
        "https://faustian-island.chat/",
        "https://faustian-island.chat.localhost.localhost/",
        "https://faustian-island.chat.localhost./",
        "https://faustian-island.chat.localhost.evil.example/",
        "https://faustian-island.chat.localhostx/",
        "https://faustian-island.chat.localhost:8443/",
        "https://faustian-island.chat.localhost@evil.example/",
        "http://faustian-island.chat.localhost/",
        "https://faustian-island.shell.localhost/",
        "https://evil.faustian-island.chat.localhost/",
        "faustian-island://chat/",
        "about:blank",
        "data:text/html,x",
    ] {
        assert!(!accepted(p, bad), "{bad}");
    }
    // Without host names nothing changes.
    assert!(accepted(Platform::Linux, "faustian-island://chat/x"));
    assert!(!accepted(
        Platform::Linux,
        "faustian-island://chat.localhost/x"
    ));
}

/// The adapter used to rewrite the engine's URL into the spelling the bridge session knew.
/// There is nothing to rewrite any more: the session takes the engine's URL as it is, and
/// the old spelling is a foreign origin to it.
#[test]
fn the_session_gets_the_spelling_it_knows() {
    let from = "https://faustian-island.chat.localhost/index.html?a=1";
    assert!(origin::same_origin(from, "chat", Platform::Win));
    assert!(accepted(Platform::Win, from));
    let old = "https://faustian-island.chat/index.html?a=1";
    assert!(!origin::same_origin(old, "chat", Platform::Win));
    assert!(!accepted(Platform::Win, old));
    assert!(origin::same_origin(
        "faustian-island://chat/",
        "chat",
        Platform::Linux
    ));
    assert!(accepted(Platform::Linux, "faustian-island://chat/"));
}

#[test]
fn scheme_handler_requests() {
    let pages = crate::pages::test_pages();
    let w = Platform::Win;
    for ok in [
        "faustian-island://chat.localhost/v2/chat.js?x=1#y",
        "faustian-island://chat.localhost/index.html",
        "faustian-island://shell.localhost",
        "faustian-island://shell.localhost?x",
    ] {
        assert_eq!(status(&pages, ok, w), StatusCode::OK, "{ok}");
    }
    assert_eq!(
        status(&pages, "faustian-island://chat/index.html", Platform::Linux),
        StatusCode::OK
    );
    for bad in [
        "faustian-island://chat/index.html",
        "faustian-island://chat.localhost.localhost/index.html",
        "faustian-island://chat.localhost.evil/index.html",
        "faustian-island://chat.invalid/index.html",
        "faustian-island://.localhost/index.html",
        "faustian-island://Chat.localhost/",
        "https://faustian-island.chat.localhost/",
    ] {
        assert_eq!(status(&pages, bad, w), StatusCode::NOT_FOUND, "{bad}");
    }
}
