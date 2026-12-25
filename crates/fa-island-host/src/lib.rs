//! The web island host: one web view per island, served from the island's own origin and
//! talking to the app only through the bridge.
//!
//! This is the host of the S3 spike (`s3-chats`, psd1cs) and of the app's first window
//! (`faustian-app`), in one place so that the app, the chat scene and the test driver use
//! the same one. What a host does is the same on every engine:
//!
//! - it serves the island's files itself, from the `faustian-island` scheme handler, with
//!   the island CSP ([`respond`]); nothing is loaded from the network;
//! - it lets the page navigate only inside its own origin ([`navigation`]) and opens no new
//!   window ([`new_window`]);
//! - it hands every page → host message to the app with the sender's URL ([`message`]); the
//!   bridge session checks the origin, not the host.
//!
//! The engine's callbacks arrive on the main thread between GPUI updates, so they are queued
//! in an [`Inbox`] and the window takes them when it is ready ([`take`]).
//!
//! `mac` is the macOS host (WKWebView shown as a GPUI `NativeView`). The Windows (WebView2)
//! and Linux (WebKitGTK) hosts are still in `s3-chats` and move here next.

use std::{borrow::Cow, cell::RefCell, rc::Rc, time::Instant};

use s1_bridge::assets::{self, Asset};

#[cfg(target_os = "macos")]
pub mod mac;

/// What the engine reported about one island.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    /// A page → host message and its sender's URL (the bridge checks the origin).
    Message {
        at: Instant,
        from: String,
        raw: String,
    },
    /// The page tried to leave its origin; the navigation did not happen.
    NavigationDenied(String),
    /// The page tried to open a window; none was opened.
    NewWindowDenied(String),
}

/// The engine's reports for one island, oldest first. Main thread only.
pub type Inbox = Rc<RefCell<Vec<Incoming>>>;

/// The page an island shows: its start URL, its files, its navigation rule.
///
/// `start` comes from `s1_bridge::origin::start_url` (it is spelled per OS); `serve` gets
/// the request URL as the scheme handler sees it and `allow` a navigation's target.
#[derive(Clone)]
pub struct Spec {
    pub start: String,
    pub serve: fn(&str) -> Option<Asset>,
    pub allow: fn(&str) -> bool,
}

/// The scheme handler's answer: the file with the island CSP, or a plain 404.
pub fn respond(spec: &Spec, url: &str) -> http::Response<Cow<'static, [u8]>> {
    assets::response((spec.serve)(url))
}

/// The navigation rule: whether the page may go to `url`. A refusal is reported.
pub fn navigation(spec: &Spec, inbox: &Inbox, url: String) -> bool {
    let ok = (spec.allow)(&url);
    if !ok {
        inbox.borrow_mut().push(Incoming::NavigationDenied(url));
    }
    ok
}

/// A page asked for a new window: never, and it is reported.
pub fn new_window(inbox: &Inbox, url: String) {
    inbox.borrow_mut().push(Incoming::NewWindowDenied(url));
}

/// One page → host message, stamped now.
pub fn message(inbox: &Inbox, from: String, raw: String) {
    inbox.borrow_mut().push(Incoming::Message {
        at: Instant::now(),
        from,
        raw,
    });
}

/// Everything reported since the last call, oldest first.
pub fn take(inbox: &Inbox) -> Vec<Incoming> {
    std::mem::take(&mut *inbox.borrow_mut())
}

#[cfg(test)]
mod tests {
    use http::{StatusCode, header};
    use s1_bridge::origin::{self, Platform};

    use super::*;

    const KIND: &str = "probe";

    fn serve(url: &str) -> Option<Asset> {
        origin::request_path(url, KIND).and_then(assets::shared)
    }

    fn allow(url: &str) -> bool {
        origin::navigation_allowed(url, KIND, Platform::current())
    }

    fn spec() -> Spec {
        Spec {
            start: origin::start_url(KIND, "/bridge.js"),
            serve,
            allow,
        }
    }

    #[test]
    fn files_carry_the_island_csp_and_everything_else_is_a_plain_404() {
        let spec = spec();
        let hit = respond(&spec, &spec.start);
        assert_eq!(hit.status(), StatusCode::OK);
        assert_eq!(hit.body().as_ref(), assets::BRIDGE_JS);
        let miss = respond(&spec, &origin::start_url(KIND, "/nope.js"));
        assert_eq!(miss.status(), StatusCode::NOT_FOUND);
        // Another island's origin is not this island's files.
        let other = respond(&spec, &origin::start_url("chat", "/bridge.js"));
        assert_eq!(other.status(), StatusCode::NOT_FOUND);
        let csp = hit.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(csp.contains("connect-src 'none'"), "{csp}");
        for answer in [hit, miss, other] {
            assert!(!answer.headers().contains_key(header::SET_COOKIE));
        }
    }

    #[test]
    fn a_page_stays_on_its_origin_and_refusals_are_reported_in_order() {
        let spec = spec();
        let inbox = Inbox::default();
        let own = origin::url(KIND, "/index.html", Platform::current());
        assert!(navigation(&spec, &inbox, own));
        assert!(
            take(&inbox).is_empty(),
            "an allowed navigation is no report"
        );
        assert!(!navigation(&spec, &inbox, "https://example.com/".into()));
        let foreign = origin::url("chat", "/index.html", Platform::current());
        assert!(!navigation(&spec, &inbox, foreign.clone()));
        new_window(&inbox, "https://example.com/pop".into());
        message(&inbox, "from".into(), "{}".into());
        let got = take(&inbox);
        assert_eq!(got.len(), 4);
        assert_eq!(
            got[0],
            Incoming::NavigationDenied("https://example.com/".into())
        );
        assert_eq!(got[1], Incoming::NavigationDenied(foreign));
        assert_eq!(
            got[2],
            Incoming::NewWindowDenied("https://example.com/pop".into())
        );
        assert!(
            matches!(&got[3], Incoming::Message { from, raw, .. } if from == "from" && raw == "{}")
        );
        assert!(take(&inbox).is_empty(), "taken once");
    }
}
