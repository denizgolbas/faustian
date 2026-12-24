//! The WebView2 island: a child window of the GPUI window, created with wry.

use std::{borrow::Cow, cell::Cell, num::NonZeroIsize, path::PathBuf, rc::Rc};

use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use s1_island_win::{
    ISLAND_CSP, ISLAND_SCHEME, ISLAND_URL, PhysRect, Shared, is_island_url, island_asset,
    ping_script,
};
use wry::{
    Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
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

pub struct Host {
    webview: WebView,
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
        let on_message = shared.clone();
        let on_navigation = shared;
        let webview = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(to_wry(rect))
            // InPrivate profile: nothing the island stores outlives it.
            .with_incognito(true)
            // Creating an island must not move keyboard focus.
            .with_focused(false)
            // Serve the custom scheme as https://island.localhost (a secure context).
            .with_https_scheme(true)
            .with_custom_protocol(ISLAND_SCHEME.into(), |_id, request| serve(&request))
            .with_url(ISLAND_URL)
            .with_ipc_handler(move |request| on_message.on_page_message(request.body()))
            .with_navigation_handler(move |url| {
                let allowed = is_island_url(&url);
                if !allowed {
                    let blocked = &on_navigation.blocked_navigations;
                    blocked.set(blocked.get() + 1);
                }
                allowed
            })
            .build_as_child(&Parent(parent))
            .map_err(|e| format!("WebView2 island could not be created: {e}"))?;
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

    pub fn ping(&self, seq: u32) -> Result<(), String> {
        self.webview
            .evaluate_script(&ping_script(seq))
            .map_err(|e| e.to_string())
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

fn serve(request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let (status, content_type, body): (_, _, &'static [u8]) =
        match island_asset(request.uri().path()) {
            Some((content_type, body)) => (StatusCode::OK, content_type, body),
            None => (
                StatusCode::NOT_FOUND,
                "text/plain; charset=utf-8",
                b"not found",
            ),
        };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_SECURITY_POLICY, ISLAND_CSP)
        .header(header::CACHE_CONTROL, "no-store")
        .body(Cow::Borrowed(body))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])))
}
