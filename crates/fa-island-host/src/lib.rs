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
//! The engine's callbacks do not arrive inside a GPUI update (on Linux not even on the same
//! thread), so they are queued in an [`Inbox`] and the window takes them when it is ready.
//!
//! # One interface, three engines
//!
//! [`Island`] is the host of this OS: WKWebView shown as a GPUI `NativeView` ([`mac`]),
//! WebView2 as a child window (`win`), WebKitGTK as an X11 child window on its own GTK
//! thread (`linux`). The same calls work on all three:
//!
//! ```ignore
//! let inbox: Inbox = Rc::default();
//! // Inside a window update, as a window creates its islands:
//! let island = Island::create(spec, inbox.clone(), window, cx)?;
//! // In `render`: the island is where its view is laid out.
//! div().flex_1().relative().child(island.view.clone())
//! // From a timer: what the page said, and the answers.
//! for incoming in inbox.take() { … island.post(&envelope.to_page_script()); }
//! // What the page drew, for a check:
//! island.read("document.title", |json| …);
//! ```
//!
//! On Windows and Linux the web view itself appears a moment after `create` returns (WebView2
//! must not start inside a GPUI update); what is posted or read before that is kept and
//! handed over in order. `Island::open(spec, inbox, window_handle, cx)` is the same from a
//! task, with the web view there when it returns.
//!
//! An island whose view is left out of a draw is hidden (on macOS by GPUI, on the other
//! two by this crate after every draw), so a window swaps islands by laying out one or the
//! other. `island.set_visible(false)` hides one that is still in the layout.
//!
//! Dropping an [`Island`] destroys its web view.

use std::{
    borrow::Cow,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard},
    time::Instant,
};

use http::{HeaderValue, header};
use s1_bridge::{
    assets::{self, Asset},
    origin,
};

#[cfg(any(target_os = "linux", windows))]
mod child;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(windows)]
pub mod win;

#[cfg(any(target_os = "linux", windows))]
pub use child::{Island, View};
#[cfg(target_os = "macos")]
pub use mac::Island;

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

/// The engine's reports for one island, oldest first. The engine may add to it from its own
/// thread (WebKitGTK does); a clone is the same list.
#[derive(Debug, Clone, Default)]
pub struct Reports(Arc<Mutex<Vec<Incoming>>>);

impl Reports {
    /// Everything reported since the last call, oldest first.
    pub fn take(&self) -> Vec<Incoming> {
        std::mem::take(&mut *self.borrow_mut())
    }

    /// The list itself, as `RefCell::borrow_mut` gives it: a window that kept its reports in
    /// an `Rc<RefCell<Vec<Incoming>>>` reads this inbox with the same line.
    pub fn borrow_mut(&self) -> MutexGuard<'_, Vec<Incoming>> {
        // A panic while the lock was held leaves a list that is still a list.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn push(&self, incoming: Incoming) {
        self.borrow_mut().push(incoming);
    }
}

/// What a window holds: `Rc::default()` makes one, a clone is the same inbox.
pub type Inbox = Rc<Reports>;

/// The page an island shows: its start URL, its files, its navigation rule, its CSP.
///
/// `start` comes from `s1_bridge::origin::start_url` (it is spelled per OS); `serve` gets
/// the request URL as the scheme handler sees it and `allow` a navigation's target.
#[derive(Clone)]
pub struct Spec {
    pub start: String,
    pub serve: fn(&str) -> Option<Asset>,
    pub allow: fn(&str) -> bool,
    /// The CSP header of this island's files: the plan's island CSP (`origin::CSP`), or a
    /// page's own variant of it (v2's pages set `style="…"` attributes). Whatever it is, it
    /// must keep `default-src 'none'` and `connect-src 'none'` ([`csp_of`]).
    pub csp: &'static str,
}

impl Spec {
    /// A page under the plan's island CSP.
    pub fn new(start: String, serve: fn(&str) -> Option<Asset>, allow: fn(&str) -> bool) -> Self {
        Self {
            start,
            serve,
            allow,
            csp: origin::CSP,
        }
    }
}

/// The CSP an island's files are sent with: `spec.csp`, unless it lets the page connect
/// somewhere. An island's host name resolves to this machine (`*.localhost` on WebView2,
/// plan/13), so a request the host cannot answer, a WebSocket, would go to 127.0.0.1: no
/// island may have a CSP without `connect-src 'none'`. Such a `Spec` gets the plan's CSP.
pub fn csp_of(spec: &Spec) -> &'static str {
    let keeps = |directive: &str| spec.csp.split(';').any(|d| d.trim() == directive);
    if keeps("default-src 'none'") && keeps("connect-src 'none'") {
        spec.csp
    } else {
        origin::CSP
    }
}

/// A rectangle in the window's client area, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhysRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl PhysRect {
    /// The physical rectangle of a logical one at `scale`, never empty.
    pub fn of(x: f32, y: f32, w: f32, h: f32, scale: f32) -> Self {
        let px = |v: f32| (v * scale).round() as i32;
        Self {
            x: px(x),
            y: px(y),
            w: px(w).max(1),
            h: px(h).max(1),
        }
    }
}

/// The scheme handler's answer: the file with the island's CSP ([`csp_of`]), or a plain 404.
pub fn respond(spec: &Spec, url: &str) -> http::Response<Cow<'static, [u8]>> {
    let mut answer = assets::response((spec.serve)(url));
    let csp = csp_of(spec);
    // A file that is sent without the header (the bridge's meta-CSP test page) stays so.
    if csp != origin::CSP
        && answer
            .headers()
            .contains_key(header::CONTENT_SECURITY_POLICY)
    {
        answer.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(csp),
        );
    }
    answer
}

/// The navigation rule: whether the page may go to `url`. A refusal is reported.
pub fn navigation(spec: &Spec, inbox: &Reports, url: String) -> bool {
    let ok = (spec.allow)(&url);
    if !ok {
        inbox.push(Incoming::NavigationDenied(url));
    }
    ok
}

/// A page asked for a new window: never, and it is reported.
pub fn new_window(inbox: &Reports, url: String) {
    inbox.push(Incoming::NewWindowDenied(url));
}

/// One page → host message, stamped now.
pub fn message(inbox: &Reports, from: String, raw: String) {
    inbox.push(Incoming::Message {
        at: Instant::now(),
        from,
        raw,
    });
}

/// Everything reported since the last call, oldest first ([`Reports::take`]).
pub fn take(inbox: &Reports) -> Vec<Incoming> {
    inbox.take()
}

#[cfg(test)]
mod tests {
    use http::StatusCode;
    use s1_bridge::origin::Platform;

    use super::*;

    const KIND: &str = "probe";

    fn serve(url: &str) -> Option<Asset> {
        origin::request_path(url, KIND).and_then(assets::shared)
    }

    fn allow(url: &str) -> bool {
        origin::navigation_allowed(url, KIND, Platform::current())
    }

    fn spec() -> Spec {
        Spec::new(origin::start_url(KIND, "/bridge.js"), serve, allow)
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

    #[test]
    fn an_inbox_is_shared_by_its_clones_and_across_threads() {
        let inbox: Inbox = Rc::default();
        // The Linux host's engine reports from its own thread: it gets the list, not the Rc.
        let other: Reports = (*inbox).clone();
        std::thread::spawn(move || message(&other, "a".into(), "1".into()))
            .join()
            .unwrap();
        message(&inbox, "b".into(), "2".into());
        // Read as a window that kept an `Rc<RefCell<Vec<_>>>` reads it.
        let froms: Vec<String> = std::mem::take(&mut *inbox.borrow_mut())
            .into_iter()
            .map(|i| match i {
                Incoming::Message { from, .. } => from,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(froms, ["a", "b"]);
    }

    const V2_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
style-src-attr 'unsafe-inline'; img-src 'self' data:; connect-src 'none'";

    #[test]
    fn a_page_may_have_its_own_csp_but_never_one_that_connects() {
        let mut spec = spec();
        assert_eq!(csp_of(&spec), origin::CSP);
        spec.csp = V2_CSP;
        assert_eq!(csp_of(&spec), V2_CSP);
        let hit = respond(&spec, &spec.start);
        assert_eq!(hit.headers()[header::CONTENT_SECURITY_POLICY], V2_CSP);
        // A miss has no CSP header and gets none.
        let miss = respond(&spec, &origin::start_url(KIND, "/nope.js"));
        assert!(!miss.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        for open in [
            "default-src 'none'; script-src 'self'; connect-src 'self'",
            "default-src 'none'; script-src 'self'",
            "script-src 'self'; connect-src 'none'",
            "default-src 'none'; script-src 'self'; connect-src 'none' https:",
            "",
        ] {
            spec.csp = open;
            assert_eq!(csp_of(&spec), origin::CSP, "{open}");
            let hit = respond(&spec, &spec.start);
            assert_eq!(hit.headers()[header::CONTENT_SECURITY_POLICY], origin::CSP);
        }
    }

    #[test]
    fn physical_rectangles_follow_the_scale_and_are_never_empty() {
        assert_eq!(
            PhysRect::of(10.0, 36.0, 300.5, 200.0, 2.0),
            PhysRect {
                x: 20,
                y: 72,
                w: 601,
                h: 400
            }
        );
        assert_eq!(
            PhysRect::of(0.0, 0.0, 0.0, 0.2, 1.0),
            PhysRect {
                x: 0,
                y: 0,
                w: 1,
                h: 1
            }
        );
    }
}
