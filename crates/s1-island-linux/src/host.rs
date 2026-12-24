//! The Linux island host: one WebKitGTK web view in an X11 child window of a GPUI window.
//!
//! GPUI's Linux backend has no GTK main loop, and WebKitGTK needs one. So the island lives on
//! its own thread that runs `gtk::main()` with its own X connection. X is a client-server
//! protocol, so a second connection may create a child inside the GPUI window given only the
//! parent's window id. Calls cross to that thread as queued closures; the web view itself
//! never leaves it.

use std::{
    borrow::Cow,
    cell::RefCell,
    sync::mpsc::{self, RecvTimeoutError},
    thread::{self, JoinHandle},
    time::Duration,
};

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

/// How long `close` waits for the island thread before giving up on it.
pub const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);

pub struct IslandHost {
    thread: Option<JoinHandle<()>>,
    /// Disconnects when the island thread ends, however it ends.
    exited: mpsc::Receiver<()>,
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
        let (exited_tx, exited) = mpsc::channel::<()>();
        let thread = thread::Builder::new()
            .name("island-gtk".into())
            .spawn(move || {
                let _exited_tx = exited_tx;
                match build(parent_xid, rect, on_message) {
                    Ok(view) => {
                        VIEW.with(|v| *v.borrow_mut() = Some(view));
                        let _ = ready_tx.send(Ok(()));
                        gtk::main();
                        VIEW.with(|v| v.borrow_mut().take());
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Self {
                thread: Some(thread),
                exited,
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

    /// Destroys the island and waits for its thread. Must run before the parent window is
    /// destroyed: GTK aborts the process on an X error for a window that vanished under it.
    ///
    /// Returns false if the island thread did not finish within [`CLOSE_TIMEOUT`]. The caller
    /// is the UI thread, so it must not wait forever; the thread is then left behind.
    pub fn close(mut self) -> bool {
        self.shut_down()
    }

    fn shut_down(&mut self) -> bool {
        let Some(thread) = self.thread.take() else {
            return true;
        };
        queue(|| {
            VIEW.with(|v| v.borrow_mut().take());
            gtk::main_quit();
        });
        match self.exited.recv_timeout(CLOSE_TIMEOUT) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.join();
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
        }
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
