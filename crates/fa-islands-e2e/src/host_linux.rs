//! The Linux host: WebKitGTK web views as X11 children of the GPUI window, on one GTK thread
//! (as S3's host, `s3-chats/src/host_linux.rs`, and S1's before it: GPUI's Linux backend has
//! no GTK main loop). The difference: nothing here waits for the GTK thread on the UI thread
//! except [`Hosts::views`] (the checks, outside the watchdog) and [`Hosts::close_all`]. S3's
//! `create` waited until the web view existed, which put the whole creation on the UI thread's
//! clock; here the UI thread only queues it.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex, OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

use gtk::{glib, prelude::WidgetExt};
use s1_bridge::{origin::SCHEME, test_run::Action};
use s3_chats::{PhysRect, Serve, control::Controller};
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle,
    },
};

thread_local! {
    /// The web views, on the GTK thread only.
    static VIEWS: RefCell<HashMap<usize, WebView>> = RefCell::new(HashMap::new());
}

/// How long a blocking question to the GTK thread may take.
const ANSWER: Duration = Duration::from_secs(30);

struct Parent(u32);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Xlib(XlibWindowHandle::new(self.0.into()));
        // SAFETY: the id names the live GPUI window that owns the islands; they are all closed
        // before that window goes away (`Hosts::close_all`).
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

#[derive(Clone)]
pub struct Hosts {
    parent: u32,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    /// Creations that failed on the GTK thread.
    pub errors: Arc<Mutex<Vec<String>>>,
}

static GTK: OnceLock<Result<(), String>> = OnceLock::new();

fn gtk_thread() -> Result<(), String> {
    GTK.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("island-gtk".into())
            .spawn(move || {
                // A Wayland client cannot be a child of an X window.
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

/// Queues `f` on the GTK thread's main loop.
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
                eprintln!("islands-e2e: island {id}: call failed: {e}");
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
    /// `parent` is the GPUI window's X window id. Starts the GTK thread (once, here, so that
    /// the first creation does not wait for it).
    pub fn new(parent: u32, ctl: Arc<Mutex<Controller>>, serve: Serve) -> Result<Self, String> {
        gtk_thread()?;
        Ok(Self {
            parent,
            ctl,
            serve,
            errors: Arc::default(),
        })
    }

    /// Queues the creation of island `id`; returns at once. One web process for all islands
    /// (`related-view`), as S3 measured the app should on Linux.
    pub fn create(&self, id: usize, url: String, rect: PhysRect) {
        let this = self.clone();
        queue(move || {
            if let Err(e) = this.build(id, url, rect) {
                this.errors.lock().unwrap().push(e);
            }
        });
    }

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
        let related = VIEWS.with(|v| {
            v.borrow()
                .iter()
                .find(|(k, _)| **k != id)
                .map(|(_, view)| view.webview())
        });
        if let Some(related) = related {
            builder = builder.with_related_view(related);
        }
        let view = builder
            .build_as_child(&Parent(self.parent))
            .map_err(|e| format!("web view {id}: {e}"))?;
        // Under the no-freeze fault an island may be created again while its old view is
        // kept; the old one goes here.
        VIEWS.with(|v| v.borrow_mut().insert(id, view));
        Ok(())
    }

    /// Creations that failed so far.
    pub fn errors_now(&self) -> Vec<String> {
        self.errors.lock().unwrap().clone()
    }

    pub fn set_visible(&self, id: usize, visible: bool) {
        on_view(id, move |view| {
            if let Err(e) = view.set_visible(visible) {
                eprintln!("islands-e2e: island {id}: set_visible failed: {e}");
            }
        });
    }

    /// WebKitGTK has no memory level for a web view (plan/03 §4.2).
    pub fn set_memory_low(&self, _id: usize, _low: bool) -> bool {
        false
    }

    pub fn post(&self, id: usize, script: String) {
        run(id, vec![Action::Post(script)]);
    }

    pub fn destroy(&self, id: usize) {
        queue(move || {
            VIEWS.with(|v| v.borrow_mut().remove(&id));
        });
    }

    /// The web views that exist and whether each is visible, asked from the GTK thread after
    /// everything queued before. Blocks; for the checks only.
    pub fn views(&self) -> Result<BTreeMap<usize, bool>, String> {
        let (tx, rx) = mpsc::channel();
        queue(move || {
            let seen = VIEWS.with(|v| {
                v.borrow()
                    .iter()
                    .map(|(id, view)| (*id, view.webview().is_visible()))
                    .collect()
            });
            let _ = tx.send(seen);
        });
        rx.recv_timeout(ANSWER)
            .map_err(|_| "the island thread did not answer".into())
    }

    /// Destroys every island and waits until the X server has. Before the window goes.
    pub fn close_all(&self) -> bool {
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
