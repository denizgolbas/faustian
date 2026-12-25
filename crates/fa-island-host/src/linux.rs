//! The Linux host: a WebKitGTK web view as an X11 child window of the GPUI window.
//!
//! From the S3 host (`s3-chats/src/host_linux.rs`) and S1's before it: GPUI's Linux backend
//! has no GTK main loop, so the islands live on one thread that runs `gtk::main()` with its
//! own X connection, and every call crosses to it as a queued closure. That thread is never
//! ended. The engine's reports come from that thread, which is why [`Reports`] can cross
//! threads.
//!
//! Every island after the first is put into the first one's web process (`related-view`,
//! plan/03 §4.8). wry's child web view is X11 only: under Wayland the GPUI window has to run
//! on XWayland.

use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use gpui::{AnyElement, AnyWindowHandle, AsyncApp, Window};
use gtk::glib;
use raw_window_handle::RawWindowHandle;
use s1_bridge::origin::SCHEME;
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle as WryRaw, WindowHandle, XlibWindowHandle,
    },
};

use crate::{
    PhysRect, Reports, Spec,
    child::{Change, Slot},
    message, navigation, new_window, respond,
};

thread_local! {
    /// The web views, on the GTK thread only.
    static VIEWS: RefCell<HashMap<usize, WebView>> = RefCell::new(HashMap::new());
}

/// Where a web view is while the layout has no place for it: far outside the window.
const OFF_SCREEN: PhysRect = PhysRect {
    x: -30000,
    y: -30000,
    w: 1,
    h: 1,
};

/// How long a call waits for the island thread.
const ANSWER: Duration = Duration::from_secs(30);

static NEXT: AtomicUsize = AtomicUsize::new(1);
static GTK: OnceLock<Result<(), String>> = OnceLock::new();

struct Parent(u32);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = WryRaw::Xlib(XlibWindowHandle::new(self.0.into()));
        // SAFETY: the id names the live GPUI window that owns the island; the island is
        // dropped before that window goes away.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn x_window(window: &Window) -> anyhow::Result<u32> {
    match raw_window_handle::HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xcb(h)) => Ok(h.window.get()),
        other => Err(anyhow::anyhow!("not an X11 window: {other:?}")),
    }
}

/// The GPUI window can be destroyed while its islands still exist (the app quits, the window
/// is closed): the X server then destroys the child windows with it, and the next request
/// this thread makes for one of them is answered with `BadWindow`. GDK ends the process on
/// an X error (`_exit(1)`), which would turn every clean quit into a failure. The islands are
/// gone with their window either way, so X errors on this thread's connection are trapped
/// for as long as it runs.
fn trap_x_errors() {
    #[allow(deprecated)]
    gtk::gdk::error_trap_push();
}

/// Starts the island thread once.
fn gtk_thread() -> Result<(), String> {
    GTK.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("island-gtk".into())
            .spawn(move || {
                // On a Wayland session GDK would pick Wayland; a Wayland client cannot be a
                // child of an X window.
                gtk::gdk::set_allowed_backends("x11");
                match gtk::init() {
                    Ok(()) => {
                        trap_x_errors();
                        let _ = tx.send(Ok(()));
                        gtk::main();
                    }
                    Err(e) => {
                        let _ = tx.send(Err(format!("gtk init: {e}")));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|_| "the island thread died while starting".to_string())?
    })
    .clone()
}

/// Queues `f` on the island thread's main loop. Always queued, never run inline.
fn queue(f: impl FnOnce() + Send + 'static) {
    let mut f = Some(f);
    glib::idle_add_full(glib::Priority::DEFAULT, move || {
        if let Some(f) = f.take() {
            f();
        }
        glib::ControlFlow::Break
    });
}

fn on_view(id: usize, f: impl FnOnce(&WebView) + Send + 'static) {
    queue(move || {
        VIEWS.with(|v| {
            if let Some(view) = v.borrow().get(&id) {
                f(view);
            }
        });
    });
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32).into(),
    }
}

/// On the island thread.
fn build(id: usize, spec: Spec, inbox: Reports, parent: u32) -> Result<(), String> {
    let start = spec.start.clone();
    let (files, rule) = (spec.clone(), spec);
    let (nav, popups, messages) = (inbox.clone(), inbox.clone(), inbox);
    let mut builder = WebViewBuilder::new()
        // Out of sight until the layout places it, but not hidden: a WebKitGTK view that is
        // created hidden and shown later never gets an animation frame (its GDK frame clock
        // is missing), and a page that waits for one before it says it is ready waits for
        // ever.
        .with_bounds(to_wry(OFF_SCREEN))
        .with_incognito(true)
        .with_devtools(false)
        .with_custom_protocol(SCHEME.into(), move |_id, request| {
            respond(&files, &request.uri().to_string())
        })
        .with_navigation_handler(move |url| navigation(&rule, &nav, url))
        .with_new_window_req_handler(move |url, _| {
            new_window(&popups, url);
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|_, _| false)
        .with_ipc_handler(move |request| {
            let from = request.uri().to_string();
            message(&messages, from, request.into_body());
        })
        .with_url(start);
    let related = VIEWS.with(|v| v.borrow().values().next().map(WebViewExtUnix::webview));
    if let Some(related) = related {
        builder = builder.with_related_view(related);
    }
    let view = builder
        .build_as_child(&Parent(parent))
        .map_err(|e| format!("web view: {e}"))?;
    VIEWS.with(|v| v.borrow_mut().insert(id, view));
    Ok(())
}

/// One island: its web view lives on the island thread, this is its handle.
pub struct Web {
    id: usize,
    slot: Rc<Slot>,
}

impl Web {
    /// Creates the island in `window`, from a task (outside any window update). The same
    /// call on every OS. Returns when the web view exists.
    pub fn open(
        spec: Spec,
        inbox: Reports,
        window: AnyWindowHandle,
        cx: &mut AsyncApp,
    ) -> anyhow::Result<Self> {
        let parent = window.update(cx, |_, window, _| x_window(window))??;
        Self::create(spec, inbox, parent)
    }

    /// `parent` is the GPUI window's X window id.
    pub fn create(spec: Spec, inbox: Reports, parent: u32) -> anyhow::Result<Self> {
        gtk_thread().map_err(anyhow::Error::msg)?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        queue(move || {
            let _ = tx.send(build(id, spec, inbox, parent));
        });
        rx.recv_timeout(ANSWER)
            .map_err(|_| anyhow::anyhow!("the island thread did not answer"))?
            .map_err(anyhow::Error::msg)?;
        let slot = Slot::new(move |change| {
            on_view(id, move |view| {
                let done = match change {
                    Change::Bounds(rect) => view.set_bounds(to_wry(rect)),
                    Change::Visible(visible) => view.set_visible(visible),
                };
                if done.is_err() {
                    eprintln!("fa-island-host: the child window refused a change");
                }
            });
        });
        Ok(Self { id, slot })
    }

    /// The island as an element: the child window follows where this is laid out, and is
    /// hidden after a draw that leaves the element out.
    pub fn element(&self) -> AnyElement {
        self.slot.element()
    }

    /// Hides an island that is still in the layout, or lets it be shown again.
    pub fn set_visible(&self, visible: bool) {
        self.slot.set_visible(visible);
    }

    /// WebKitGTK has no memory level for a web view (plan/03 §4.2): always false.
    pub fn set_memory_low(&self, _low: bool) -> bool {
        false
    }

    /// Queues one script for the page (a bridge envelope's `to_page_script`). The call
    /// happens on the island thread, so this cannot tell whether the engine took it.
    pub fn try_post(&self, script: &str) -> bool {
        self.post(script);
        true
    }

    /// Hands the page one script; a refusal is written to stderr.
    pub fn post(&self, script: &str) {
        let script = script.to_string();
        on_view(self.id, move |view| {
            if view.evaluate_script(&script).is_err() {
                eprintln!("fa-island-host: island call failed");
            }
        });
    }

    /// Runs `js` in the page and hands its result, as JSON, to `done` (called on the island
    /// thread).
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        let js = js.to_string();
        on_view(self.id, move |view| {
            if view.evaluate_script_with_callback(&js, done).is_err() {
                eprintln!("fa-island-host: island read failed");
            }
        });
    }

    /// Loads another URL of the island's origin (the navigation rule still applies).
    pub fn load(&self, url: &str) -> bool {
        let url = url.to_string();
        on_view(self.id, move |view| {
            if view.load_url(&url).is_err() {
                eprintln!("fa-island-host: load failed");
            }
        });
        true
    }
}

impl Drop for Web {
    /// Destroys the web view and waits until the X server has done it (the GPUI window must
    /// outlive its child windows; see the S1 host's `close`).
    fn drop(&mut self) {
        let id = self.id;
        let (tx, rx) = mpsc::channel();
        queue(move || {
            VIEWS.with(|v| v.borrow_mut().remove(&id));
            if let Some(display) = gtk::gdk::Display::default() {
                display.sync();
            }
            let _ = tx.send(());
        });
        let _ = rx.recv_timeout(ANSWER);
    }
}
