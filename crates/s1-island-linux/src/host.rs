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

use std::{borrow::Cow, cell::RefCell, sync::mpsc, thread, time::Duration};

use gtk::glib;
use wry::{
    Rect, WebView, WebViewBuilder,
    dpi::{PhysicalPosition, PhysicalSize},
    http::{Response, header},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle,
    },
};

use crate::{geometry::PhysRect, page};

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
    close_stall: Option<Duration>,
}

impl IslandHost {
    /// Creates the island inside the X window `parent_xid` and loads the probe page.
    /// `on_message` runs on the island's thread for every message the page posts.
    pub fn spawn(
        parent_xid: u32,
        rect: PhysRect,
        on_message: impl Fn(String) + Send + 'static,
    ) -> Result<Self, String> {
        let (ready_tx, ready_rx) = mpsc::channel();
        // Detached on purpose: see the module comment.
        thread::Builder::new()
            .name("island-gtk".into())
            .spawn(move || match build(parent_xid, rect, on_message) {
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

    /// Host → page: calls `window.__fromHost(<json>)`. `json` must be a JSON value.
    pub fn post(&self, json: String) {
        on_island_thread(move |view| {
            if let Err(e) = view.evaluate_script(&format!("window.__fromHost({json})")) {
                eprintln!("island: post failed: {e}");
            }
        });
    }

    /// Test only: after acknowledging `close`, the island thread sleeps this long before it
    /// goes back to its loop. That holds the island thread back while the caller goes on to
    /// destroy the parent window, which is the order that once made quit fail (see `close`).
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
        let stall = self.close_stall;
        queue(move || {
            VIEW.with(|v| v.borrow_mut().take());
            if let Some(display) = gtk::gdk::Display::default() {
                display.sync();
            }
            let _ = done_tx.send(());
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

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w, rect.h).into(),
    }
}

fn build(
    parent_xid: u32,
    rect: PhysRect,
    on_message: impl Fn(String) + 'static,
) -> Result<WebView, String> {
    // On a Wayland session GDK would pick Wayland, and a Wayland client cannot be a child of
    // an X window. The island is always an X11 client (of XWayland there).
    gtk::gdk::set_allowed_backends("x11");
    gtk::init().map_err(|e| format!("gtk init: {e}"))?;

    WebViewBuilder::new()
        .with_bounds(to_wry(rect))
        .with_custom_protocol(page::SCHEME.into(), |_id, request| {
            let (status, mime, body) = match page::asset(request.uri().path()) {
                Some((mime, body)) => (200, mime, body),
                None => (404, "text/plain; charset=utf-8", &b"not found"[..]),
            };
            Response::builder()
                .status(status)
                .header(header::CONTENT_TYPE, mime)
                .header(header::CONTENT_SECURITY_POLICY, page::CSP)
                .body(Cow::Borrowed(body))
                .expect("static response")
        })
        .with_navigation_handler(|url| page::navigation_allowed(&url))
        .with_ipc_handler(move |request| on_message(request.into_body()))
        .with_url(page::ENTRY_URL)
        .build_as_child(&Parent(parent_xid))
        .map_err(|e| format!("web view: {e}"))
}
