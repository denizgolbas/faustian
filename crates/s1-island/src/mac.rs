//! macOS island host: a wry-built WKWebView handed to GPUI as a `NativeView`.
//!
//! wry gives the web view, the `faustian-island://` scheme handler (`WKURLSchemeHandler`),
//! page -> host IPC (`WKScriptMessageHandler`) and the navigation delegate. GPUI 0.3.0's
//! `NativeView` then owns the view's frame, visibility, stacking and first responder: wry
//! adds the view to GPUI's NSView, and we move it out so GPUI can put it in its container.

use std::{
    borrow::Cow,
    cell::{Cell, OnceCell, RefCell},
    ptr::NonNull,
    rc::{Rc, Weak},
    time::Instant,
};

use gpui::{App, NativeView, Window};
use objc2::{msg_send, rc::Retained, runtime::AnyObject};
use objc2_core_foundation::CGSize;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_bridge::{
    assets::Asset,
    origin::{self, CSP, Platform, SCHEME},
    test_run::Action,
};
use s1_island::lag::Size;
use wry::{
    NewWindowResponse, WebView, WebViewBuilder, WebViewExtMacOS, WryWebView,
    http::{Response, StatusCode, header},
};

/// What the engine reported. AppKit delivers it on the main thread, outside any GPUI update.
pub enum Incoming {
    /// A page → host message and the URL of the page that sent it. The bridge session
    /// checks the origin.
    Message {
        at: Instant,
        from: String,
        raw: String,
    },
    NavigationDenied(String),
    NewWindowDenied(String),
}

/// Queue for a handler that leaves the work to the view's timer.
pub type Inbox = Rc<RefCell<Vec<Incoming>>>;

/// Runs in the engine callback. What it returns is run on the web view right after, once
/// the handler has let go of its borrows.
pub type Handler = Rc<dyn Fn(Incoming) -> Vec<Action>>;

/// Which page the island shows: its kind (which is its origin), start URL and files.
pub struct Spec {
    pub kind: &'static str,
    pub start: String,
    pub serve: fn(&str) -> Option<Asset>,
}

pub struct Island {
    /// Keeps wry's delegates and scheme handler alive.
    webview: Rc<WebView>,
    wk: Retained<WryWebView>,
    pub view: NativeView,
    /// Navigations the rule cancelled.
    pub navigations_denied: Rc<Cell<u32>>,
}

impl Island {
    pub fn create(
        spec: Spec,
        handler: Handler,
        window: &mut Window,
        cx: &mut App,
    ) -> anyhow::Result<Self> {
        let navigations_denied = Rc::new(Cell::new(0));
        let denied = navigations_denied.clone();
        let Spec { kind, start, serve } = spec;
        let slot: Rc<OnceCell<Weak<WebView>>> = Rc::default();
        let (nav_slot, window_slot, ipc_slot) = (slot.clone(), slot.clone(), slot.clone());
        let (nav_handler, window_handler) = (handler.clone(), handler.clone());

        let webview = WebViewBuilder::new()
            // Never focused at creation: wry activates the whole app for a visible, focused
            // web view (`NSApplication::activate`), which would bring the test app to the front.
            // GPUI gives the view keyboard focus later through its FocusHandle.
            .with_focused(false)
            .with_visible(true)
            .with_incognito(true)
            .with_devtools(false)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                let mut response = Response::builder().header(header::CACHE_CONTROL, "no-store");
                let body: &'static [u8] = match serve(&request.uri().to_string()) {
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
                        b""
                    }
                };
                response
                    .body(Cow::Borrowed(body))
                    .expect("static headers are valid")
            })
            .with_navigation_handler(move |url| {
                let ok = origin::navigation_allowed(&url, kind, Platform::Mac);
                if !ok {
                    denied.set(denied.get() + 1);
                    run(&nav_slot, nav_handler(Incoming::NavigationDenied(url)));
                }
                ok
            })
            .with_new_window_req_handler(move |url, _| {
                run(&window_slot, window_handler(Incoming::NewWindowDenied(url)));
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let at = Instant::now();
                let from = request.uri().to_string();
                let raw = request.into_body();
                run(&ipc_slot, handler(Incoming::Message { at, from, raw }));
            })
            .with_url(start)
            .build_as_child(&*window)?;
        let webview = Rc::new(webview);
        let _ = slot.set(Rc::downgrade(&webview));

        let wk = webview.webview();
        // wry put the view inside GPUI's own NSView; NativeView wants one outside any
        // hierarchy, and places it in a container beneath GPUI's view.
        wk.removeFromSuperview();
        let ptr = NonNull::new(Retained::as_ptr(&wk).cast_mut().cast())
            .ok_or_else(|| anyhow::anyhow!("null WKWebView"))?;
        // SAFETY: `ptr` is a live NSView (we hold `wk`), just removed from its superview, and
        // this runs on the main thread inside a window update.
        let view = unsafe { NativeView::new(ptr, window, cx)? };
        Ok(Self {
            webview,
            wk,
            view,
            navigations_denied,
        })
    }

    /// Hands the page one script (a bridge envelope, see s1_bridge::envelope).
    pub fn post(&self, script: &str) {
        apply(&self.webview, vec![Action::Post(script.into())]);
    }

    /// Asks the engine to load `url`; the navigation rule decides.
    pub fn load_url(&self, url: &str) {
        apply(&self.webview, vec![Action::Load(url.into())]);
    }

    pub fn apply(&self, actions: Vec<Action>) {
        apply(&self.webview, actions);
    }

    /// The web view's current frame size, logical px, as GPUI last applied it.
    pub fn native_size(&self) -> Option<Size> {
        self.wk.window()?;
        let frame = self.wk.frame();
        Some((frame.size.width as f32, frame.size.height as f32))
    }

    /// The web view's frame in window coordinates with a top-left origin, logical px:
    /// (x, y, width, height). Shows where the island sits relative to the native top bar.
    pub fn frame_in_window(&self) -> Option<[f64; 4]> {
        let content = self.wk.window()?.contentView()?;
        let r = self.wk.convertRect_toView(self.wk.bounds(), Some(&content));
        let y = if content.isFlipped() {
            r.origin.y
        } else {
            content.frame().size.height - r.origin.y - r.size.height
        };
        Some([r.origin.x, y, r.size.width, r.size.height])
    }
}

fn run(slot: &OnceCell<Weak<WebView>>, actions: Vec<Action>) {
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
            eprintln!("faustian-island: island call failed: {e}");
        }
    }
}

/// Drives GPUI frames for a window that is never shown.
///
/// A hidden window gets no display-link frames (S1.1's hidden mode only ever drew one), so the
/// sweep does by hand what AppKit does during a live resize: set the content size
/// synchronously (GPUI's `setFrameSize:` override runs its resize callback), then ask the
/// layer to display, which runs GPUI's `displayLayer:` frame (`presentsWithTransaction`) at
/// once, native view placement included. Call it outside any GPUI update.
pub struct FramePump {
    view: Retained<AnyObject>,
}

impl FramePump {
    pub fn new(window: &Window) -> Option<Self> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        // SAFETY: the handle's view is GPUI's live NSView; retaining it keeps it alive.
        let view = unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<AnyObject>()) }?;
        Some(Self { view })
    }

    pub fn set_content_size(&self, (w, h): Size) {
        // SAFETY: main thread; `window` is nil-checked; setContentSize: takes an NSSize.
        unsafe {
            let window: *mut AnyObject = msg_send![&*self.view, window];
            if !window.is_null() {
                let _: () = msg_send![window, setContentSize: CGSize::new(w as f64, h as f64)];
            }
        }
    }

    pub fn display(&self) {
        // SAFETY: main thread; the layer is nil-checked.
        unsafe {
            let layer: *mut AnyObject = msg_send![&*self.view, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setNeedsDisplay];
                let _: () = msg_send![layer, displayIfNeeded];
            }
        }
    }
}
