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
//! On Windows and Linux the web view itself appears a moment after `create` returns; what is
//! posted or read before that is kept and handed over in order. `Island::open(spec, inbox,
//! window_handle, cx)` is the same from a task; on Linux the web view is there when it
//! returns, on Windows it is still being made on the island thread (`win`), which the
//! window's thread never waits for.
//!
//! An island whose view is left out of a draw is hidden (on macOS by GPUI, on the other
//! two by this crate after every draw), so a window swaps islands by laying out one or the
//! other. `island.set_visible(false)` hides one that is still in the layout.
//!
//! Dropping an [`Island`] destroys its web view.
//!
//! # Files dropped on an island
//!
//! A page only learns the name and the bytes of a file dropped on it, never where the file
//! is. An island made from a [`Spec`] with [`Spec::with_file_drops`] gets the paths instead:
//! when files are dropped on it, the drop is taken (the page gets no `drop` event) and a
//! [`FileDrop`] with the paths and the place is queued for the window, which takes it like
//! the inbox (`drops.take()`) and tells the page. Everything else stays the page's: a drag
//! of text or of an image from a web page is not touched, and while files are dragged over
//! the island the page still sees the drag come in and move. It sees neither the drop nor
//! the drag leave, so a page that marks where the file will land must take the mark off
//! when the window tells it about the drop.
//!
//! macOS and Linux only. On Windows wry's drag handler turns the page's own HTML drag and
//! drop off altogether (text included), so the host does not bind it there: a `Spec` with
//! file drops behaves like one without, the page gets the drop as before and the file
//! goes on as data. A `Spec` without file drops behaves as before on every OS.

use std::{
    borrow::Cow,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use http::{HeaderValue, header};
use s1_bridge::{
    assets::{self, Asset},
    origin,
};

/// `eprintln!`, but a closed stderr (whoever started the app gone) takes nothing and stops
/// nothing: `eprintln!` would panic, and in the system's callback the app would abort.
#[allow(unused_macros)]
macro_rules! errln {
    ($($t:tt)*) => {
        $crate::line_to(&mut std::io::stderr().lock(), format_args!($($t)*))
    };
}

/// One line written to `to`; a write that fails (a closed pipe) is let go.
#[allow(dead_code)]
fn line_to(to: &mut impl std::io::Write, line: std::fmt::Arguments) {
    let _ = writeln!(to, "{line}");
}

#[cfg(any(target_os = "linux", windows))]
mod child;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod os_focus;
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
        reported();
    }
}

/// What a window calls when an island reported something ([`on_report`]).
static ON_REPORT: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// `f` runs each time an island adds to its [`Reports`] or its [`FileDrops`], on the thread
/// that added (the engine's): a window that reads them on a timer wakes it with this. The
/// first one set stays.
pub fn on_report(f: fn()) {
    let _ = ON_REPORT.set(f);
}

fn reported() {
    if let Some(f) = ON_REPORT.get() {
        f();
    }
}

/// What a window holds: `Rc::default()` makes one, a clone is the same inbox.
pub type Inbox = Rc<Reports>;

/// Files dropped on an island from outside the app: where they are, and where on the page
/// they were dropped (CSS pixels from the page's top left corner).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDrop {
    pub paths: Vec<PathBuf>,
    pub x: i32,
    pub y: i32,
}

/// The file drops of one island, oldest first. Like [`Reports`], the engine may add to it
/// from its own thread, and a clone is the same list: the window keeps one and gives the
/// island's [`Spec`] the other ([`Spec::with_file_drops`]).
#[derive(Debug, Clone, Default)]
pub struct FileDrops(Arc<Mutex<Vec<FileDrop>>>);

impl FileDrops {
    /// Everything dropped since the last call, oldest first.
    pub fn take(&self) -> Vec<FileDrop> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    // (Windows binds no drag handler: nothing adds to the list there.)
    #[cfg_attr(windows, allow(dead_code))]
    fn push(&self, drop: FileDrop) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).push(drop);
        reported();
    }
}

/// Whether an island's page started, and what the host did when it did not.
///
/// A web view may never ask for its start page: on the arm64 macOS runner one WKWebView in
/// six now and then stayed blank white, with no request to the scheme handler, no page load
/// and no word that its web content process had ended (`s3-chats`, run 51902652591). Such
/// an island says nothing, so nothing else would notice. The host watches for the first
/// request instead ([`StartWatch::asked`]).
///
/// A page that asked for nothing in [`StartWatch::WAIT`] is given up
/// ([`StartWatch::gave_up`]) and the window makes its island anew. It is not loaded again:
/// that has not once brought such a web view back (eleven of eleven stayed silent, runs
/// 51910885776 and 51936098781), and a new web view started every time (five of five, about
/// 200 ms after it was made).
///
/// A page whose web content process ended is loaded again, up to
/// [`StartWatch::ENDED_TRIES`] times; never silently: every time is counted
/// ([`StartWatch::restarts`]) and said on stderr.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartWatch {
    asked: bool,
    restarts: u32,
    gave_up: bool,
}

impl StartWatch {
    /// How long a page may take to ask for its first file before it is given up. A page
    /// asked at most 2.1 s after its island was made on the slowest runner seen (half of
    /// them within 1.2 s).
    pub const WAIT: Duration = Duration::from_secs(3);
    /// How often a page is loaded again because its web content process ended.
    pub const ENDED_TRIES: u32 = 3;

    /// The page asked the scheme handler for a file: it started.
    pub fn asked(&mut self) {
        self.asked = true;
        self.gave_up = false;
    }

    /// [`StartWatch::WAIT`] has passed since the island was made. True: the page asked for
    /// nothing, and the host gives it up ([`StartWatch::gave_up`]). False: it started.
    pub fn waited(&mut self) -> bool {
        self.gave_up = !self.asked;
        self.gave_up
    }

    /// The web content process ended, and the page with it. True: load it again (this
    /// counts it); false after [`StartWatch::ENDED_TRIES`] of them.
    pub fn ended(&mut self) -> bool {
        self.asked = false;
        let again = self.restarts < Self::ENDED_TRIES;
        self.restarts += u32::from(again);
        again
    }

    /// Whether the page asked for a file since it was last loaded.
    pub fn started(&self) -> bool {
        self.asked
    }

    /// How often the page was loaded again (its web content process had ended).
    pub fn restarts(&self) -> u32 {
        self.restarts
    }

    /// The page asked for nothing in [`StartWatch::WAIT`]: the host leaves it, and its pane
    /// is empty. A window should make the island anew, and say so to its user when that one
    /// is given up too.
    pub fn gave_up(&self) -> bool {
        self.gave_up
    }
}

/// What the host does with a drag over an island that takes file drops (wry's drag handler:
/// true takes the event from the page). Only a drop that carries files is taken, and queued;
/// the drag coming in, moving and leaving, and a drop of anything else (text, an image of a
/// web page: wry lists no path for them) are the page's.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn dragged(drops: &FileDrops, event: wry::DragDropEvent) -> bool {
    match event {
        wry::DragDropEvent::Drop { paths, position } if !paths.is_empty() => {
            drops.push(FileDrop {
                paths,
                x: position.0,
                y: position.1,
            });
            true
        }
        _ => false,
    }
}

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
    /// Where the files dropped on this island go, if the window wants their paths
    /// ([`Spec::with_file_drops`]; macOS and Linux). None: a drop is the page's, as ever.
    pub drops: Option<FileDrops>,
}

impl Spec {
    /// A page under the plan's island CSP.
    pub fn new(start: String, serve: fn(&str) -> Option<Asset>, allow: fn(&str) -> bool) -> Self {
        Self {
            start,
            serve,
            allow,
            csp: origin::CSP,
            drops: None,
        }
    }

    /// The same page, with files dropped on it taken by the host and queued in `drops` with
    /// their paths (see the crate's "Files dropped on an island"; not on Windows).
    pub fn with_file_drops(mut self, drops: &FileDrops) -> Self {
        self.drops = Some(drops.clone());
        self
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

/// What a refused `clip.readFiles` says (its error's message): no paste key of the user's let the
/// clipboard be read ([`PasteKey`]).
pub const NO_PASTE_KEY: &str = "clip_no_paste_key";

/// The page's `clip.readFiles` where the host reads no clipboard for it (macOS, Windows: the
/// engine gives the page the pasted picture itself): refused at once, as on Linux with no paste
/// key ([`NO_PASTE_KEY`]), so the request is answered, not left to the page's timeout.
#[cfg(any(target_os = "macos", windows, test))]
pub(crate) fn no_clipboard_read(done: impl FnOnce(Result<Option<Vec<u8>>, &'static str>)) {
    done(Err(NO_PASTE_KEY));
}

/// How long after the user's paste key the page may have the clipboard read: the page's paste
/// event and its `clip.readFiles` come back through the bridge, a slow machine takes a while.
#[cfg(any(target_os = "linux", test))]
pub(crate) const PASTE_LEAVE: Duration = Duration::from_secs(5);

/// The user's last paste key (Ctrl+V, Shift+Insert) in one island: it lets the page have the
/// clipboard's picture read once (`clip.readFiles`, plan/03 §4.6), and nothing else does. The
/// first read uses it up, a second read with the same key is refused; so is one more than
/// [`PASTE_LEAVE`] after it. Linux only: WebKitGTK gives the page no picture, the host reads it.
#[cfg(any(target_os = "linux", test))]
#[derive(Debug, Default)]
pub(crate) struct PasteKey(Option<Instant>);

#[cfg(any(target_os = "linux", test))]
impl PasteKey {
    /// The key was pressed `at`.
    pub(crate) fn pressed(&mut self, at: Instant) {
        self.0 = Some(at);
    }

    /// Whether the clipboard may be read `now`; the key is used up either way.
    pub(crate) fn take(&mut self, now: Instant) -> bool {
        self.0
            .take()
            .is_some_and(|at| now.saturating_duration_since(at) <= PASTE_LEAVE)
    }
}

/// imm.h's `IMC_*` for `WM_IME_CONTROL`, not in the windows crate but `IMC_SETOPENSTATUS`.
#[cfg(any(windows, test))]
mod imc {
    pub const GET_MODE: usize = 0x0001;
    pub const SET_MODE: usize = 0x0002;
    pub const GET_OPEN: usize = 0x0005;
    pub const SET_OPEN: usize = 0x0006;
}

/// An input method's open reading cancelled through `control` (`WM_IME_CONTROL` to its default
/// window, `win.rs`'s `cancel_reading`, jncu5t: `control(what, value)` is its answer, none when
/// it did not answer): closed and opened again, its conversion mode put back if that changed.
/// Nothing but the question of its open status when it is not open, or does not say (`None`);
/// else whether it took both the close and the open.
#[cfg(any(windows, test))]
pub(crate) fn cancel_reading_with(
    control: &mut dyn FnMut(usize, isize) -> Option<usize>,
) -> Option<bool> {
    if control(imc::GET_OPEN, 0).is_none_or(|open| open == 0) {
        return None;
    }
    let mode = control(imc::GET_MODE, 0);
    let closed = control(imc::SET_OPEN, 0).is_some();
    let opened = control(imc::SET_OPEN, 1).is_some();
    if let Some(mode) = mode
        && control(imc::GET_MODE, 0) != Some(mode)
    {
        let _ = control(imc::SET_MODE, mode as isize);
    }
    Some(closed && opened)
}

#[cfg(test)]
mod tests {
    use http::StatusCode;
    use s1_bridge::origin::Platform;

    use super::*;

    /// An input method as `cancel_reading_with` sees it: its open status and conversion mode,
    /// the messages it was sent, and a mode its opening sets (as an input method may).
    struct Ime {
        open: usize,
        mode: usize,
        mode_on_open: Option<usize>,
        sent: Vec<(usize, isize)>,
    }

    impl Ime {
        fn control(&mut self, what: usize, value: isize) -> Option<usize> {
            self.sent.push((what, value));
            match what {
                imc::GET_OPEN => Some(self.open),
                imc::GET_MODE => Some(self.mode),
                imc::SET_OPEN => {
                    self.open = value as usize;
                    if value == 1 {
                        self.mode = self.mode_on_open.unwrap_or(self.mode);
                    }
                    Some(0)
                }
                imc::SET_MODE => {
                    self.mode = value as usize;
                    Some(0)
                }
                _ => None,
            }
        }
    }

    /// jncu5t: an input method that is not open is asked whether it is and sent nothing; its
    /// open status and mode stay as they were.
    #[test]
    fn a_reading_cancel_sends_nothing_to_an_input_method_that_is_not_open() {
        let mut ime = Ime {
            open: 0,
            mode: 0x19,
            mode_on_open: None,
            sent: Vec::new(),
        };
        assert_eq!(cancel_reading_with(&mut |w, v| ime.control(w, v)), None);
        assert_eq!(ime.sent, [(imc::GET_OPEN, 0)]);
        assert_eq!((ime.open, ime.mode), (0, 0x19));
    }

    /// jncu5t: one that does not answer is sent nothing either.
    #[test]
    fn a_reading_cancel_sends_nothing_to_an_input_method_that_does_not_answer() {
        let mut sent = Vec::new();
        let got = cancel_reading_with(&mut |w, v| {
            sent.push((w, v));
            None
        });
        assert_eq!(got, None);
        assert_eq!(sent, [(imc::GET_OPEN, 0)]);
    }

    /// jncu5t: an open one is closed and opened, and left as it was: open, its mode the same,
    /// put back when its opening changed it.
    #[test]
    fn a_reading_cancel_closes_and_opens_the_input_method_and_keeps_its_mode() {
        for mode_on_open in [None, Some(0x09)] {
            let mut ime = Ime {
                open: 1,
                mode: 0x19,
                mode_on_open,
                sent: Vec::new(),
            };
            assert_eq!(
                cancel_reading_with(&mut |w, v| ime.control(w, v)),
                Some(true)
            );
            assert_eq!((ime.open, ime.mode), (1, 0x19), "{mode_on_open:?}");
            let opens: Vec<_> = ime
                .sent
                .iter()
                .filter(|(w, _)| *w == imc::SET_OPEN)
                .collect();
            assert_eq!(opens, [&(imc::SET_OPEN, 0), &(imc::SET_OPEN, 1)]);
            let put_back = ime.sent.contains(&(imc::SET_MODE, 0x19));
            assert_eq!(put_back, mode_on_open.is_some());
        }
    }

    /// Each report and each file drop an island adds runs what [`on_report`] was given (a window
    /// wakes its tick with it), after the list has it.
    #[test]
    fn a_report_or_a_drop_runs_what_on_report_was_given() {
        // Counted on this thread only: the other tests here add reports on theirs.
        thread_local!(static RAN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
        fn ran() {
            RAN.with(|n| n.set(n.get() + 1));
        }
        on_report(ran);
        let (reports, drops) = (Reports::default(), FileDrops::default());
        reports.push(Incoming::NewWindowDenied("https://example.com/".into()));
        assert_eq!(RAN.with(|n| n.get()), 1);
        drops.push(FileDrop {
            paths: vec![PathBuf::from("a.txt")],
            x: 1,
            y: 2,
        });
        assert_eq!(RAN.with(|n| n.get()), 2);
        assert_eq!(reports.take().len(), 1);
        assert_eq!(drops.take().len(), 1);
    }

    /// A line said to a closed pipe goes nowhere and stops nothing; to an open one it is there.
    #[test]
    fn a_line_to_a_closed_pipe_is_let_go() {
        struct Closed;
        impl std::io::Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
        }
        line_to(
            &mut Closed,
            format_args!("fa-island-host: island call failed"),
        );
        let mut open = Vec::new();
        line_to(&mut open, format_args!("island {} failed", 3));
        assert_eq!(open, b"island 3 failed\n");
    }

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

    /// The clipboard is read only after the user's paste key, once for each key, and not after
    /// [`PASTE_LEAVE`]: a page's `clip.readFiles` with no key, or a second one with the same
    /// key, is refused.
    #[test]
    fn the_clipboard_is_read_once_per_paste_key_and_never_without_one() {
        let at = Instant::now();
        let mut key = PasteKey::default();
        assert!(!key.take(at), "no key pressed: refused");
        key.pressed(at);
        assert!(
            key.take(at + Duration::from_secs(1)),
            "pressed a second ago"
        );
        assert!(
            !key.take(at + Duration::from_secs(1)),
            "the same key, again: refused"
        );
        key.pressed(at);
        assert!(key.take(at + PASTE_LEAVE), "at the end of its leave");
        key.pressed(at);
        assert!(
            !key.take(at + PASTE_LEAVE + Duration::from_millis(1)),
            "too late"
        );
        assert!(!key.take(at), "and used up by the late read");
        // Read before the key's time (an earlier clock): still that key's one read.
        key.pressed(at + Duration::from_secs(1));
        assert!(key.take(at));
    }

    /// Where the host reads no clipboard (macOS, Windows), the page's `clip.readFiles` is
    /// refused before the call returns, with Linux's code for a read no paste key allowed.
    #[test]
    fn a_clipboard_read_where_the_host_reads_none_is_refused_at_once() {
        let mut got = None;
        no_clipboard_read(|r| got = Some(r));
        assert_eq!(got, Some(Err(NO_PASTE_KEY)));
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

    /// Files dropped on an island that takes them: the drop is the host's and is queued with
    /// its paths and its place; the queue is shared with the window's clone and is emptied
    /// by taking.
    #[test]
    fn a_drop_of_files_is_taken_and_queued_with_its_paths_and_place() {
        use wry::DragDropEvent as Drag;
        let window = FileDrops::default();
        let spec = spec().with_file_drops(&window);
        let drops = spec.drops.as_ref().expect("the spec takes file drops");
        let files = vec![PathBuf::from("/tmp/a b.txt"), PathBuf::from("/tmp/ç.png")];
        assert!(dragged(
            drops,
            Drag::Drop {
                paths: files.clone(),
                position: (40, 300)
            }
        ));
        assert!(dragged(
            drops,
            Drag::Drop {
                paths: vec![PathBuf::from("/tmp/c")],
                position: (1, 2)
            }
        ));
        assert_eq!(
            window.take(),
            [
                FileDrop {
                    paths: files,
                    x: 40,
                    y: 300
                },
                FileDrop {
                    paths: vec![PathBuf::from("/tmp/c")],
                    x: 1,
                    y: 2
                }
            ]
        );
        assert!(window.take().is_empty());
    }

    /// What is not a drop of files stays the page's: the drag coming in (files or not),
    /// moving and leaving, and a drop that carries no file (text, an image of a web page).
    #[test]
    fn everything_but_a_drop_of_files_is_left_to_the_page() {
        use wry::DragDropEvent as Drag;
        let drops = FileDrops::default();
        let file = vec![PathBuf::from("/tmp/a.txt")];
        for event in [
            Drag::Enter {
                paths: file,
                position: (5, 5),
            },
            Drag::Enter {
                paths: vec![],
                position: (5, 5),
            },
            Drag::Over { position: (6, 7) },
            Drag::Leave,
            Drag::Drop {
                paths: vec![],
                position: (6, 7),
            },
        ] {
            assert!(!dragged(&drops, event.clone()), "{event:?}");
        }
        assert!(drops.take().is_empty());
    }

    /// A page that asks for its first file in time is left alone; one that does not is given
    /// up when its time is over, and never loaded again (that was "a few times" until loading
    /// again was seen never to help; the test keeps its name).
    #[test]
    fn a_page_that_does_not_start_is_loaded_again_a_few_times() {
        let mut started = StartWatch::default();
        started.asked();
        assert!(!started.waited(), "a page that started is not given up");
        assert_eq!((started.started(), started.restarts()), (true, 0));
        assert!(!started.gave_up());

        let mut silent = StartWatch::default();
        assert!(!silent.gave_up(), "not before its time is over");
        assert!(silent.waited(), "a page that asked for nothing is given up");
        assert!(silent.gave_up());
        assert_eq!(silent.restarts(), 0, "and it was not loaded again");
        // A page that comes up after all is not given up any more.
        silent.asked();
        assert!(!silent.gave_up());
        assert!(!silent.waited());
    }

    /// A web content process that ends takes the page with it, even one that had started:
    /// it is loaded again and counted, a few times.
    #[test]
    fn a_page_whose_process_ended_is_loaded_again() {
        let mut watch = StartWatch::default();
        watch.asked();
        assert!(watch.ended());
        assert_eq!((watch.started(), watch.restarts()), (false, 1));
        assert!(
            !watch.gave_up(),
            "a process that ended is not a page given up"
        );
        for n in 2..=StartWatch::ENDED_TRIES {
            assert!(watch.ended(), "process end {n}");
        }
        assert!(!watch.ended(), "three times is enough");
        assert_eq!(watch.restarts(), StartWatch::ENDED_TRIES);
    }

    /// A page that did not ask for file drops has no queue: the host binds no drag handler.
    #[test]
    fn a_spec_takes_no_file_drops_unless_asked() {
        assert!(spec().drops.is_none());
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
