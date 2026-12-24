//! The Linux island host: one WebKitGTK web view in an X11 child window of a GPUI window.
//!
//! GPUI's Linux backend has no GTK main loop, and WebKitGTK needs one. So the island lives on
//! its own thread that runs `gtk::main()` with its own X connection. That thread is never
//! ended: closing an island destroys its web view and leaves the loop running. WebKitGTK's
//! thread-exit cleanup (`WTF::RunLoop::threadWillExit`) was seen to block forever when the
//! thread that ran its main loop exits while the process lives (spikes/a155pd/RAPOR.md). X is a client-server
//! protocol, so a second connection may create a child inside the GPUI window given only the
//! parent's window id. Calls cross to that thread as queued closures; the web view itself
//! never leaves it.
//!
//! The bridge (s1-bridge) is the same on every OS. This host only feeds it: every IPC message
//! with the URL of the page that sent it, and every navigation or new window it refused.

use std::{
    borrow::Cow,
    cell::RefCell,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

use gtk::glib;
use s1_bridge::{
    assets::Asset,
    origin::{self, CSP, Platform},
};
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder,
    dpi::{PhysicalPosition, PhysicalSize},
    http::{Response, StatusCode, header},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle,
    },
};

use crate::geometry::PhysRect;

/// Which pages the island shows.
#[derive(Clone, Copy)]
pub struct IslandSpec {
    /// The island kind, which is also its origin (`faustian-island://<kind>/`).
    pub kind: &'static str,
    /// Path of the start page on that origin.
    pub start: &'static str,
    /// The files of that origin.
    pub serve: fn(&str) -> Option<Asset>,
}

/// What the engine reported. Runs on the island thread.
#[derive(Debug, Clone)]
pub enum HostEvent {
    /// A page → host message, with the URL of the page that sent it.
    Message {
        from: String,
        body: String,
    },
    NavigationDenied(String),
    NewWindowDenied(String),
}

/// What the island thread should do in answer to an event.
#[derive(Debug, Clone)]
pub enum HostAction {
    /// Evaluate this script in the page (a host → page envelope).
    Script(String),
    Load(String),
}

type OnEvent = Arc<dyn Fn(HostEvent) -> Vec<HostAction> + Send + Sync>;

thread_local! {
    /// The web view, on the GTK thread only. Any other thread sees `None`.
    static VIEW: RefCell<Option<WebView>> = const { RefCell::new(None) };
}

/// wry's child constructor only takes an Xlib handle; GPUI hands out an XCB one. Both carry
/// the same X window id.
struct Parent(u32);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Xlib(XlibWindowHandle::new(self.0.into()));
        // SAFETY: the id names the live GPUI window that owns this island; the island is
        // closed before that window goes away (`IslandHost::close`).
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

/// How long `close` waits for the island thread to destroy the web view.
pub const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

pub struct IslandHost {
    closed: bool,
    #[cfg(feature = "test-hooks")]
    close_stall: Option<Duration>,
}

impl IslandHost {
    /// Creates the island inside the X window `parent_xid` and loads `spec`'s start page.
    /// `on_event` runs on the island's thread for every message and refusal; the actions it
    /// returns run there too, in order.
    pub fn spawn(
        parent_xid: u32,
        rect: PhysRect,
        spec: IslandSpec,
        on_event: impl Fn(HostEvent) -> Vec<HostAction> + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let on_event: OnEvent = Arc::new(on_event);
        // Detached on purpose: see the module comment.
        thread::Builder::new()
            .name("island-gtk".into())
            .spawn(move || match build(parent_xid, rect, spec, on_event) {
                Ok(view) => {
                    VIEW.with(|v| *v.borrow_mut() = Some(view));
                    let _ = ready_tx.send(Ok(()));
                    gtk::main();
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            })
            .map_err(|e| e.to_string())?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                closed: false,
                #[cfg(feature = "test-hooks")]
                close_stall: None,
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("the island thread died while starting".into()),
        }
    }

    pub fn set_bounds(&self, rect: PhysRect) {
        on_island_thread(move |view| {
            if let Err(e) = view.set_bounds(to_wry(rect)) {
                eprintln!("island: set_bounds failed: {e}");
            }
        });
    }

    pub fn set_visible(&self, visible: bool) {
        on_island_thread(move |view| {
            if let Err(e) = view.set_visible(visible) {
                eprintln!("island: set_visible failed: {e}");
            }
        });
    }

    /// Host → page: evaluates `script`, which is an envelope's `to_page_script()`.
    pub fn post(&self, script: String) {
        on_island_thread(move |view| run(view, HostAction::Script(script)));
    }

    pub fn load_url(&self, url: String) {
        on_island_thread(move |view| run(view, HostAction::Load(url)));
    }

    /// Test only (cargo feature `test-hooks`): after acknowledging `close`, the island thread
    /// sleeps this long before it goes back to its loop. That holds the island thread back
    /// while the caller goes on to destroy the parent window, which is the order that once
    /// made quit fail (see `close`).
    #[cfg(feature = "test-hooks")]
    pub fn set_close_stall(&mut self, stall: Option<Duration>) {
        self.close_stall = stall;
    }

    /// Destroys the island's web view and X window, and waits until the X server has done
    /// it. Must run before the parent window is destroyed: GTK ends the process (`_exit(1)`)
    /// on an X error for a window that vanished under it.
    ///
    /// "Done" means processed by the server, not just queued. Destroying the web view only
    /// queues its X requests (unmap, destroy) in the island connection's output buffer. When
    /// the caller then destroyed the GPUI window before the island thread's loop flushed that
    /// buffer, the server had already removed the island's windows along with their parent,
    /// and the queued unmap failed with `BadWindow`. Seen once on the arm64 runner under
    /// kwin_wayland; forced every time by stalling the island thread 2 to 30 ms after the
    /// acknowledgement (spikes/a155pd/RAPOR.md). So the display is synced first.
    ///
    /// Returns false if the island thread did not answer within [`CLOSE_TIMEOUT`]. The caller
    /// is the UI thread, so it must not wait forever.
    pub fn close(mut self) -> bool {
        self.shut_down()
    }

    fn shut_down(&mut self) -> bool {
        if self.closed {
            return true;
        }
        self.closed = true;
        let (done_tx, done_rx) = mpsc::channel();
        #[cfg(feature = "test-hooks")]
        let stall = self.close_stall;
        queue(move || {
            VIEW.with(|v| v.borrow_mut().take());
            if let Some(display) = gtk::gdk::Display::default() {
                display.sync();
            }
            let _ = done_tx.send(());
            #[cfg(feature = "test-hooks")]
            if let Some(stall) = stall {
                thread::sleep(stall);
            }
        });
        done_rx.recv_timeout(CLOSE_TIMEOUT).is_ok()
    }
}

impl Drop for IslandHost {
    fn drop(&mut self) {
        self.shut_down();
    }
}

/// Queues `f` on the island thread's main loop, ahead of redraws. Always queued, never run
/// inline: `MainContext::invoke` may run on the caller when the loop is not running yet.
fn queue(f: impl FnOnce() + Send + 'static) {
    let mut f = Some(f);
    glib::idle_add_full(glib::Priority::DEFAULT, move || {
        if let Some(f) = f.take() {
            f();
        }
        glib::ControlFlow::Break
    });
}

fn on_island_thread(f: impl FnOnce(&WebView) + Send + 'static) {
    queue(move || {
        VIEW.with(|v| {
            if let Some(view) = v.borrow().as_ref() {
                f(view);
            }
        });
    });
}

fn run(view: &WebView, action: HostAction) {
    let result = match &action {
        HostAction::Script(script) => view.evaluate_script(script),
        HostAction::Load(url) => view.load_url(url),
    };
    if let Err(e) = result {
        eprintln!("island: {action:?} failed: {e}");
    }
}

/// Runs `on_event` and its actions on the island thread. The actions are queued rather than
/// run inline: the engine is inside a signal handler when it reports an event.
fn dispatch(on_event: &OnEvent, event: HostEvent) {
    for action in on_event(event) {
        on_island_thread(move |view| run(view, action));
    }
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w, rect.h).into(),
    }
}

fn build(
    parent_xid: u32,
    rect: PhysRect,
    spec: IslandSpec,
    on_event: OnEvent,
) -> Result<WebView, String> {
    // On a Wayland session GDK would pick Wayland, and a Wayland client cannot be a child of
    // an X window. The island is always an X11 client (of XWayland there).
    gtk::gdk::set_allowed_backends("x11");
    gtk::init().map_err(|e| format!("gtk init: {e}"))?;

    let kind = spec.kind;
    let (on_ipc, on_nav, on_window) = (on_event.clone(), on_event.clone(), on_event);
    WebViewBuilder::new()
        .with_bounds(to_wry(rect))
        .with_incognito(true)
        .with_custom_protocol(origin::SCHEME.into(), move |_id, request| {
            let uri = request.uri().to_string();
            let asset = origin::request_path(&uri, kind).and_then(spec.serve);
            let mut response = Response::builder().header(header::CACHE_CONTROL, "no-store");
            let body: &'static [u8] = match asset {
                Some(a) => {
                    response = response
                        .status(StatusCode::OK)
                        .header(header::CONTENT_TYPE, a.content_type);
                    if a.csp_header {
                        response = response.header(header::CONTENT_SECURITY_POLICY, CSP);
                    }
                    a.body
                }
                None => {
                    response = response
                        .status(StatusCode::NOT_FOUND)
                        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8");
                    b"not found"
                }
            };
            response.body(Cow::Borrowed(body)).expect("static response")
        })
        .with_navigation_handler(move |url| {
            let allowed = origin::navigation_allowed(&url, kind, Platform::Linux);
            if !allowed {
                dispatch(&on_nav, HostEvent::NavigationDenied(url));
            }
            allowed
        })
        .with_new_window_req_handler(move |url, _| {
            dispatch(&on_window, HostEvent::NewWindowDenied(url));
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|_, _| false)
        .with_ipc_handler(move |request| {
            let from = request.uri().to_string();
            dispatch(
                &on_ipc,
                HostEvent::Message {
                    from,
                    body: request.into_body(),
                },
            );
        })
        .with_url(origin::start_url(kind, spec.start))
        .build_as_child(&Parent(parent_xid))
        .map_err(|e| format!("web view: {e}"))
}
