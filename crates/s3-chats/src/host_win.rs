//! The Windows host: many WebView2 web views, each a child window of the GPUI window.
//!
//! Built like the S1 Windows host (`s1-island-win/src/host.rs`, one island), with a map of
//! web views by island id. Everything runs on the main thread. wry pumps the message loop
//! while WebView2 starts, so `create` must not run while GPUI's app state is borrowed (call
//! it from an async task, between updates) nor while the controller's lock is held.
//!
//! `shared` gives every island the first island's `CoreWebView2Environment` (one browser
//! process, one user-data folder); without it each island gets its own folder and with it
//! its own browser process.
//!
//! The start URL is the bridge's (`s1_bridge::origin::start_url`,
//! `faustian-island://<kind>.localhost/…`), so wry's workaround serves the island at
//! `https://faustian-island.<kind>.localhost/`.

use std::{
    cell::{OnceCell, RefCell},
    collections::HashMap,
    num::NonZeroIsize,
    path::PathBuf,
    rc::{Rc, Weak},
    sync::{Arc, Mutex},
    time::Instant,
};

use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use s1_bridge::{origin::SCHEME, test_run::Action};
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

use crate::{PhysRect, Serve, control::Controller};

struct Parent(NonZeroIsize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the HWND belongs to the GPUI window the islands live in. They are created
        // after that window opened and the process exits when it closes.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

type Slot = Rc<OnceCell<Weak<WebView>>>;

pub struct Hosts {
    parent: NonZeroIsize,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    shared: bool,
    views: RefCell<HashMap<usize, Rc<WebView>>>,
    data_dirs: RefCell<Vec<PathBuf>>,
}

fn apply(webview: &WebView, id: usize, actions: Vec<Action>) {
    for action in actions {
        let result = match action {
            Action::Post(script) => webview.evaluate_script(&script),
            Action::Load(url) => webview.load_url(&url),
        };
        if let Err(e) = result {
            eprintln!("s3-chats: island {id}: call failed: {e}");
        }
    }
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32).into(),
    }
}

impl Hosts {
    /// `parent` is the GPUI window's HWND.
    pub fn new(
        parent: NonZeroIsize,
        ctl: Arc<Mutex<Controller>>,
        serve: Serve,
        shared: bool,
    ) -> Self {
        Self {
            parent,
            ctl,
            serve,
            shared,
            views: RefCell::default(),
            data_dirs: RefCell::default(),
        }
    }

    fn data_dir(&self, id: usize) -> PathBuf {
        let name = if self.shared {
            format!("faustian-s3-chats-{}", std::process::id())
        } else {
            format!("faustian-s3-chats-{}-{id}", std::process::id())
        };
        let dir = std::env::temp_dir().join(name);
        let mut dirs = self.data_dirs.borrow_mut();
        if !dirs.contains(&dir) {
            dirs.push(dir.clone());
        }
        dir
    }

    /// Creates island `id` at `rect` and loads `url`. Returns when the web view exists.
    pub fn create(&self, id: usize, url: String, rect: PhysRect) -> Result<(), String> {
        let mut context = WebContext::new(Some(self.data_dir(id)));
        let slot: Slot = Rc::default();
        let serve = self.serve.clone();
        let (ipc, nav, window) = (self.ctl.clone(), self.ctl.clone(), self.ctl.clone());
        let ipc_slot = slot.clone();
        let mut builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(to_wry(rect))
            // InPrivate profile: nothing the island stores outlives it.
            .with_incognito(true)
            // Creating an island must not move keyboard focus.
            .with_focused(false)
            .with_https_scheme(true)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                serve(&request.uri().to_string())
            })
            .with_url(url)
            .with_ipc_handler(move |request| {
                let now = Instant::now();
                let from = request.uri().to_string();
                // The lock is let go before the engine is called back.
                let actions = ipc
                    .lock()
                    .unwrap()
                    .on_message(id, &from, request.body(), now);
                if let Some(webview) = ipc_slot.get().and_then(Weak::upgrade) {
                    apply(&webview, id, actions);
                }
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
            .with_download_started_handler(|_, _| false);
        if self.shared {
            let first = self.views.borrow().values().next().map(|v| v.environment());
            if let Some(environment) = first {
                builder = builder.with_environment(environment);
            }
        }
        let webview = builder
            .build_as_child(&Parent(self.parent))
            .map_err(|e| format!("WebView2 island {id} could not be created: {e}"))?;
        let webview = Rc::new(webview);
        let _ = slot.set(Rc::downgrade(&webview));
        self.views.borrow_mut().insert(id, webview);
        Ok(())
    }

    pub fn set_visible(&self, id: usize, visible: bool) {
        if let Some(view) = self.views.borrow().get(&id)
            && let Err(e) = view.set_visible(visible)
        {
            eprintln!("s3-chats: island {id}: set_visible failed: {e}");
        }
    }

    /// The warm state of plan/03 §4.8: WebView2's `MemoryUsageTargetLevel`, `Low` while the
    /// island is hidden. True: the engine has such a level and took it.
    pub fn set_memory_low(&self, id: usize, low: bool) -> bool {
        let level = if low {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        };
        self.views
            .borrow()
            .get(&id)
            .is_some_and(|view| view.set_memory_usage_level(level).is_ok())
    }

    /// Host → page: evaluates one bridge envelope's script.
    pub fn post(&self, id: usize, script: String) {
        let view = self.views.borrow().get(&id).cloned();
        if let Some(view) = view {
            apply(&view, id, vec![Action::Post(script)]);
        }
    }

    pub fn destroy(&self, id: usize) -> bool {
        let view = self.views.borrow_mut().remove(&id);
        drop(view);
        true
    }

    pub fn close_all(&self) -> bool {
        let views: Vec<_> = self.views.borrow_mut().drain().collect();
        drop(views);
        // Best effort: the browser processes may still hold files for a moment.
        for dir in self.data_dirs.borrow().iter() {
            let _ = std::fs::remove_dir_all(dir);
        }
        true
    }
}
