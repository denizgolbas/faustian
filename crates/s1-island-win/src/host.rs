//! The WebView2 island: a child window of the GPUI window, created with wry.

use std::{
    borrow::Cow,
    cell::{Cell, OnceCell},
    num::NonZeroIsize,
    path::PathBuf,
    rc::{Rc, Weak},
};

use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use s1_bridge::{
    assets::Asset,
    origin::{CSP, SCHEME},
    test_run::Action,
};
use s1_island_win::{PhysRect, Shared};
use wry::{
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
    http::{Request, Response, StatusCode, header},
};

/// The GPUI window's HWND, as wry wants it.
struct Parent(NonZeroIsize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the HWND belongs to the GPUI window this island lives in. The island is
        // created after that window opened and the process exits when it closes.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

/// The web view, for handlers that were built before it existed.
type Slot = Rc<OnceCell<Weak<WebView>>>;

pub struct Host {
    webview: Rc<WebView>,
    last: Cell<Option<PhysRect>>,
    data_dir: PathBuf,
}

impl Host {
    /// Creates the island as a child of `parent`. wry pumps the message loop until WebView2
    /// is up, so this must not run while GPUI's app state is borrowed: call it from an
    /// async task, between `update` calls.
    pub fn create(
        parent: NonZeroIsize,
        rect: PhysRect,
        shared: Rc<Shared>,
    ) -> Result<Self, String> {
        // WebView2 needs a writable user-data folder; the default is next to the exe.
        let data_dir =
            std::env::temp_dir().join(format!("faustian-s1-island-win-{}", std::process::id()));
        let mut context = WebContext::new(Some(data_dir.clone()));
        let slot: Slot = Rc::default();
        let serve_with = shared.server();
        let start = shared.start_url();
        let (on_message, on_navigation, on_window) = (shared.clone(), shared.clone(), shared);
        let (ipc_slot, nav_slot, window_slot) = (slot.clone(), slot.clone(), slot.clone());
        let webview = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(to_wry(rect))
            // InPrivate profile: nothing the island stores outlives it.
            .with_incognito(true)
            // Creating an island must not move keyboard focus.
            .with_focused(false)
            // Serve faustian-island://<kind>/ as https://faustian-island.<kind>/ (a secure
            // context). wry converts the start URL; the navigation and IPC handlers see the
            // https spelling, the scheme handler the canonical one (s1_bridge::origin).
            .with_https_scheme(true)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                serve(&request, serve_with)
            })
            .with_url(start)
            .with_ipc_handler(move |request| {
                let from = request.uri().to_string();
                let actions = on_message.on_page_message(&from, request.body());
                run(&ipc_slot, actions);
            })
            .with_navigation_handler(move |url| {
                let allowed = on_navigation.navigation_allowed(&url);
                if !allowed {
                    run(&nav_slot, on_navigation.on_navigation_denied(url));
                }
                allowed
            })
            .with_new_window_req_handler(move |url, _| {
                run(&window_slot, on_window.on_new_window_denied(url));
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .build_as_child(&Parent(parent))
            .map_err(|e| format!("WebView2 island could not be created: {e}"))?;
        let webview = Rc::new(webview);
        let _ = slot.set(Rc::downgrade(&webview));
        Ok(Self {
            webview,
            last: Cell::new(Some(rect)),
            data_dir,
        })
    }

    /// Moves the island. Returns false when it is already there, so a frame that changed
    /// nothing costs no call into the engine.
    pub fn set_bounds(&self, rect: PhysRect) -> bool {
        if self.last.get() == Some(rect) {
            return false;
        }
        self.last.set(Some(rect));
        // One SetBounds on the controller and one SetWindowPos on its child window.
        self.webview.set_bounds(to_wry(rect)).is_ok()
    }

    /// The rectangle last asked for.
    pub fn wanted(&self) -> Option<PhysRect> {
        self.last.get()
    }

    /// The child window's rectangle in the parent's client area, read back from Windows.
    pub fn actual(&self) -> Result<PhysRect, String> {
        let bounds = self.webview.bounds().map_err(|e| e.to_string())?;
        let position = bounds.position.to_physical::<i32>(1.0);
        let size = bounds.size.to_physical::<i32>(1.0);
        Ok(PhysRect {
            x: position.x,
            y: position.y,
            w: size.width,
            h: size.height,
        })
    }

    /// Hands the page one script (a bridge envelope, see s1_bridge::envelope).
    pub fn post(&self, script: &str) -> Result<(), String> {
        self.webview
            .evaluate_script(script)
            .map_err(|e| e.to_string())
    }

    pub fn run(&self, actions: Vec<Action>) {
        apply(&self.webview, actions);
    }
}

/// Runs what a handler returned. The handler has already let go of every borrow, so an
/// engine callback this triggers synchronously finds the shared state free.
fn run(slot: &Slot, actions: Vec<Action>) {
    if let Some(webview) = slot.get().and_then(Weak::upgrade) {
        apply(&webview, actions);
    }
}

fn apply(webview: &WebView, actions: Vec<Action>) {
    for action in actions {
        let result = match action {
            Action::Post(script) => webview.evaluate_script(&script),
            Action::Load(url) => webview.load_url(&url),
        };
        if let Err(e) = result {
            eprintln!("faustian-island-win: island call failed: {e}");
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // Best effort: the browser processes may still hold files for a moment.
        let _ = std::fs::remove_dir_all(&self.data_dir);
    }
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w.max(0) as u32, rect.h.max(0) as u32).into(),
    }
}

fn serve(
    request: &Request<Vec<u8>>,
    serve_with: fn(&str) -> Option<Asset>,
) -> Response<Cow<'static, [u8]>> {
    let mut response = Response::builder().header(header::CACHE_CONTROL, "no-store");
    let body: &'static [u8] = match serve_with(&request.uri().to_string()) {
        Some(asset) => {
            response = response
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, asset.content_type);
            if asset.csp_header {
                response = response.header(header::CONTENT_SECURITY_POLICY, CSP);
            }
            asset.body
        }
        None => {
            response = response
                .status(StatusCode::NOT_FOUND)
                .header(header::CONTENT_TYPE, "text/plain; charset=utf-8");
            b"not found"
        }
    };
    response
        .body(Cow::Borrowed(body))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])))
}
