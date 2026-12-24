//! macOS island host: a wry-built WKWebView handed to GPUI as a `NativeView`.
//!
//! wry gives the web view, the `faustian-island://` scheme handler (`WKURLSchemeHandler`),
//! page -> host IPC (`WKScriptMessageHandler`) and the navigation delegate. GPUI 0.3.0's
//! `NativeView` then owns the view's frame, visibility, stacking and first responder: wry
//! adds the view to GPUI's NSView, and we move it out so GPUI can put it in its container.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    ptr::NonNull,
    rc::Rc,
    time::Instant,
};

use gpui::{App, NativeView, Window};
use objc2::{msg_send, rc::Retained, runtime::AnyObject};
use objc2_core_foundation::CGSize;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_island::{
    bridge::Envelope,
    lag::Size,
    scheme::{self, CSP},
};
use wry::{
    NewWindowResponse, WebView, WebViewBuilder, WebViewExtMacOS, WryWebView,
    http::{Response, header},
};

/// Page -> host messages, stamped with the host time they arrived. AppKit delivers them on
/// the main thread between GPUI frames; the view drains this queue when it renders.
pub type Inbox = Rc<RefCell<Vec<(Instant, String)>>>;

pub struct Island {
    /// Keeps wry's delegates and scheme handler alive.
    webview: WebView,
    wk: Retained<WryWebView>,
    pub view: NativeView,
    /// Navigations the rule cancelled.
    pub navigations_denied: Rc<Cell<u32>>,
    /// IPC messages dropped because they didn't come from the island's own origin.
    pub foreign_messages: Rc<Cell<u32>>,
}

impl Island {
    pub fn create(inbox: Inbox, window: &mut Window, cx: &mut App) -> anyhow::Result<Self> {
        let navigations_denied = Rc::new(Cell::new(0));
        let foreign_messages = Rc::new(Cell::new(0));
        let denied = navigations_denied.clone();
        let foreign = foreign_messages.clone();
        let origin = scheme::origin();

        let webview = WebViewBuilder::new()
            // Never focused at creation: wry activates the whole app for a visible, focused
            // web view (`NSApplication::activate`), which would bring the test app to the front.
            // GPUI gives the view keyboard focus later through its FocusHandle.
            .with_focused(false)
            .with_visible(true)
            .with_incognito(true)
            .with_devtools(false)
            .with_custom_protocol(scheme::SCHEME.into(), |_id, request| {
                let served = scheme::serve(&request.uri().to_string());
                Response::builder()
                    .status(served.status)
                    .header(header::CONTENT_TYPE, served.content_type)
                    .header("Content-Security-Policy", CSP)
                    .header(header::CACHE_CONTROL, "no-store")
                    .body(Cow::Borrowed(served.body))
                    .expect("static headers are valid")
            })
            .with_navigation_handler(move |url| {
                let ok = scheme::navigation_allowed(&url);
                if !ok {
                    denied.set(denied.get() + 1);
                }
                ok
            })
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let at = Instant::now();
                let from = request.uri().to_string();
                if !scheme::navigation_allowed(&from) || !from.starts_with(&origin) {
                    foreign.set(foreign.get() + 1);
                    return;
                }
                inbox.borrow_mut().push((at, request.into_body()));
            })
            .with_url(scheme::entry_url())
            .build_as_child(&*window)?;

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
            foreign_messages,
        })
    }

    /// Sends one envelope to the page.
    pub fn post(&self, env: &Envelope) {
        if let Err(e) = self.webview.evaluate_script(&env.to_page_script()) {
            eprintln!("faustian-island: post failed: {e}");
        }
    }

    /// Asks the page to navigate away; the navigation rule must cancel it.
    pub fn try_navigate_away(&self) {
        let _ = self.webview.load_url("https://example.com/");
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
