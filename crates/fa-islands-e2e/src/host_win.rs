//! The Windows host: WebView2 web views as child windows of the GPUI window, as S3's host
//! (`s3-chats/src/host_win.rs`) with one browser process for all islands. Everything runs on
//! the UI thread, so the watchdog counts what WebView2 does there: the creation (wry waits for
//! WebView2 while pumping the message loop; GPUI may draw meanwhile, see `fa_islands::watchdog`)
//! and the IPC handler, which WebView2 calls on the UI thread.
//!
//! `create` must not run while GPUI's app state is borrowed (call it from an async task,
//! between updates) nor while the controller's lock is held.

use std::{
    cell::{OnceCell, RefCell},
    collections::{BTreeMap, HashMap},
    num::NonZeroIsize,
    path::PathBuf,
    rc::{Rc, Weak},
    sync::{Arc, Mutex},
    time::Instant,
};

use fa_islands::watchdog::Watchdog;
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use s1_bridge::{origin::SCHEME, test_run::Action};
use s3_chats::{PhysRect, Serve, control::Controller};
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

struct Parent(NonZeroIsize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the HWND belongs to the GPUI window the islands live in; they are closed
        // before it goes (`Hosts::close_all`).
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

type Slot = Rc<OnceCell<Weak<WebView>>>;

struct Held {
    view: Rc<WebView>,
    visible: bool,
}

pub struct Hosts {
    parent: NonZeroIsize,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    wd: Rc<RefCell<Watchdog>>,
    views: RefCell<HashMap<usize, Held>>,
    data_dir: PathBuf,
    pub errors: RefCell<Vec<String>>,
}

fn apply(webview: &WebView, id: usize, actions: Vec<Action>) {
    for action in actions {
        let result = match action {
            Action::Post(script) => webview.evaluate_script(&script),
            Action::Load(url) => webview.load_url(&url),
        };
        if let Err(e) = result {
            eprintln!("islands-e2e: island {id}: call failed: {e}");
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
        wd: Rc<RefCell<Watchdog>>,
    ) -> Result<Self, String> {
        let data_dir =
            std::env::temp_dir().join(format!("faustian-islands-e2e-{}", std::process::id()));
        Ok(Self {
            parent,
            ctl,
            serve,
            wd,
            views: RefCell::default(),
            data_dir,
            errors: RefCell::default(),
        })
    }

    pub fn create(&self, id: usize, url: String, rect: PhysRect) {
        if let Err(e) = self.build(id, url, rect) {
            self.errors.borrow_mut().push(e);
        }
    }

    fn build(&self, id: usize, url: String, rect: PhysRect) -> Result<(), String> {
        let mut context = WebContext::new(Some(self.data_dir.clone()));
        let slot: Slot = Rc::default();
        let serve = self.serve.clone();
        let (ipc, nav, window) = (self.ctl.clone(), self.ctl.clone(), self.ctl.clone());
        let ipc_slot = slot.clone();
        let wd = self.wd.clone();
        let mut builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(to_wry(rect))
            .with_incognito(true)
            .with_focused(false)
            .with_https_scheme(true)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                serve(&request.uri().to_string())
            })
            .with_url(url)
            .with_ipc_handler(move |request| {
                let now = Instant::now();
                // Not held across the work: a frame may be drawn from inside it.
                wd.borrow_mut().begin("ipc", now);
                let from = request.uri().to_string();
                let actions = ipc
                    .lock()
                    .unwrap()
                    .on_message(id, &from, request.body(), now);
                if let Some(webview) = ipc_slot.get().and_then(Weak::upgrade) {
                    apply(&webview, id, actions);
                }
                wd.borrow_mut().end(Instant::now());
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
        let environment = self
            .views
            .borrow()
            .iter()
            .find(|(k, _)| **k != id)
            .map(|(_, h)| h.view.environment());
        if let Some(environment) = environment {
            builder = builder.with_environment(environment);
        }
        let webview = builder
            .build_as_child(&Parent(self.parent))
            .map_err(|e| format!("WebView2 island {id} could not be created: {e}"))?;
        let webview = Rc::new(webview);
        let _ = slot.set(Rc::downgrade(&webview));
        // Under the no-freeze fault an island may be created again while its old view is kept.
        let old = self.views.borrow_mut().insert(
            id,
            Held {
                view: webview,
                visible: true,
            },
        );
        drop(old);
        Ok(())
    }

    /// Creations that failed so far.
    pub fn errors_now(&self) -> Vec<String> {
        self.errors.borrow().clone()
    }

    pub fn set_visible(&self, id: usize, visible: bool) {
        let view = self.views.borrow().get(&id).map(|h| h.view.clone());
        if let Some(view) = view {
            match view.set_visible(visible) {
                Ok(()) => {
                    if let Some(h) = self.views.borrow_mut().get_mut(&id) {
                        h.visible = visible;
                    }
                }
                Err(e) => eprintln!("islands-e2e: island {id}: set_visible failed: {e}"),
            }
        }
    }

    /// WebView2's `MemoryUsageTargetLevel`. True: the engine took it.
    pub fn set_memory_low(&self, id: usize, low: bool) -> bool {
        let level = if low {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        };
        let view = self.views.borrow().get(&id).map(|h| h.view.clone());
        view.is_some_and(|v| v.set_memory_usage_level(level).is_ok())
    }

    pub fn post(&self, id: usize, script: String) {
        let view = self.views.borrow().get(&id).map(|h| h.view.clone());
        if let Some(view) = view {
            apply(&view, id, vec![Action::Post(script)]);
        }
    }

    pub fn destroy(&self, id: usize) {
        let held = self.views.borrow_mut().remove(&id);
        drop(held);
    }

    /// The web views that exist and the visibility this host last set on each.
    pub fn views(&self) -> Result<BTreeMap<usize, bool>, String> {
        Ok(self
            .views
            .borrow()
            .iter()
            .map(|(id, h)| (*id, h.visible))
            .collect())
    }

    pub fn close_all(&self) -> bool {
        let views: Vec<_> = self.views.borrow_mut().drain().collect();
        drop(views);
        // Best effort: the browser process may still hold files for a moment.
        let _ = std::fs::remove_dir_all(&self.data_dir);
        true
    }
}
