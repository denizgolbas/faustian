//! The Linux host: many WebKitGTK web views, each an X11 child window of the GPUI window.
//!
//! Built like the S1 Linux host (`s1-island-linux/src/host.rs`, one island): GPUI's Linux
//! backend has no GTK main loop, so the islands live on one thread that runs `gtk::main()`
//! with its own X connection, and calls cross to it as queued closures. That thread is never
//! ended (see the S1 host for why). The difference is the count: a map of web views, by
//! island id, instead of one.
//!
//! `shared` asks WebKitGTK to put every island after the first into the first one's web
//! process (`related-view`, plan/03 §4.8); without it each island gets its own.

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

use gtk::glib;
use s1_bridge::{origin::SCHEME, test_run::Action};
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle,
    },
};

use crate::{PhysRect, Serve, control::Controller};

thread_local! {
    /// The web views, on the GTK thread only.
    static VIEWS: RefCell<HashMap<usize, WebView>> = RefCell::new(HashMap::new());
}

/// How long a call waits for the island thread.
const ANSWER: Duration = Duration::from_secs(30);

struct Parent(u32);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Xlib(XlibWindowHandle::new(self.0.into()));
        // SAFETY: the id names the live GPUI window that owns the islands; they are all
        // closed before that window goes away (`Hosts::close_all`).
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

#[derive(Clone)]
pub struct Hosts {
    parent: u32,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    shared: bool,
}

static GTK: OnceLock<Result<(), String>> = OnceLock::new();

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

fn run(id: usize, actions: Vec<Action>) {
    for action in actions {
        on_view(id, move |view| {
            let result = match &action {
                Action::Post(script) => view.evaluate_script(script),
                Action::Load(url) => view.load_url(url),
            };
            if let Err(e) = result {
                eprintln!("s3-chats: island {id}: call failed: {e}");
            }
        });
    }
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32).into(),
    }
}

impl Hosts {
    /// `parent` is the GPUI window's X window id.
    pub fn new(parent: u32, ctl: Arc<Mutex<Controller>>, serve: Serve, shared: bool) -> Self {
        Self {
            parent,
            ctl,
            serve,
            shared,
        }
    }

    /// Creates island `id` at `rect` and loads `url`. Returns when the web view exists.
    /// Do not hold the controller's lock while calling this.
    pub fn create(&self, id: usize, url: String, rect: PhysRect) -> Result<(), String> {
        gtk_thread()?;
        let (tx, rx) = mpsc::channel();
        let this = self.clone();
        queue(move || {
            let _ = tx.send(this.build(id, url, rect));
        });
        rx.recv_timeout(ANSWER)
            .map_err(|_| "the island thread did not answer".to_string())?
    }

    /// On the island thread.
    fn build(&self, id: usize, url: String, rect: PhysRect) -> Result<(), String> {
        let serve = self.serve.clone();
        let (ipc, nav, window) = (self.ctl.clone(), self.ctl.clone(), self.ctl.clone());
        let mut builder = WebViewBuilder::new()
            .with_bounds(to_wry(rect))
            .with_incognito(true)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                serve(&request.uri().to_string())
            })
            .with_navigation_handler(move |url| {
                let mut ctl = nav.lock().unwrap();
                let allowed = ctl.navigation_allowed(id, &url);
                if !allowed {
                    ctl.navigation_denied(id, url);
                }
                allowed
            })
            .with_new_window_req_handler(move |url, _| {
                window.lock().unwrap().navigation_denied(id, url);
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let now = Instant::now();
                let from = request.uri().to_string();
                let actions = ipc
                    .lock()
                    .unwrap()
                    .on_message(id, &from, request.body(), now);
                run(id, actions);
            })
            .with_url(url);
        if self.shared {
            let related = VIEWS.with(|v| v.borrow().values().next().map(WebViewExtUnix::webview));
            if let Some(related) = related {
                builder = builder.with_related_view(related);
            }
        }
        let view = builder
            .build_as_child(&Parent(self.parent))
            .map_err(|e| format!("web view {id}: {e}"))?;
        VIEWS.with(|v| v.borrow_mut().insert(id, view));
        Ok(())
    }

    pub fn set_visible(&self, id: usize, visible: bool) {
        on_view(id, move |view| {
            if let Err(e) = view.set_visible(visible) {
                eprintln!("s3-chats: island {id}: set_visible failed: {e}");
            }
        });
    }

    /// WebKitGTK has no memory level for a web view (plan/03 §4.2): always false.
    pub fn set_memory_low(&self, _id: usize, _low: bool) -> bool {
        false
    }

    /// Host → page: evaluates one bridge envelope's script.
    pub fn post(&self, id: usize, script: String) {
        run(id, vec![Action::Post(script)]);
    }

    /// Destroys island `id` and waits until the X server has done it (see the S1 host's
    /// `close`). False if the island thread did not answer.
    pub fn destroy(&self, id: usize) -> bool {
        let (tx, rx) = mpsc::channel();
        queue(move || {
            VIEWS.with(|v| v.borrow_mut().remove(&id));
            if let Some(display) = gtk::gdk::Display::default() {
                display.sync();
            }
            let _ = tx.send(());
        });
        rx.recv_timeout(ANSWER).is_ok()
    }

    /// Destroys every island. Must run before the GPUI window is destroyed.
    pub fn close_all(&self) -> bool {
        if GTK.get().is_none() {
            return true;
        }
        let (tx, rx) = mpsc::channel();
        queue(move || {
            VIEWS.with(|v| v.borrow_mut().clear());
            if let Some(display) = gtk::gdk::Display::default() {
                display.sync();
            }
            let _ = tx.send(());
        });
        rx.recv_timeout(ANSWER).is_ok()
    }
}
