//! macOS island host: a wry-built WKWebView handed to GPUI as a `NativeView` (as S1.2's
//! `s1-island`): wry gives the web view, the `faustian-island://` scheme handler, page → host
//! messages and the navigation rule; GPUI's `NativeView` owns its frame, visibility and
//! stacking.

use std::{cell::RefCell, ptr::NonNull, rc::Rc, time::Instant};

use gpui::{App, NativeView, Window};
use objc2::rc::Retained;
use s1_bridge::{
    assets::{self, Asset},
    origin::SCHEME,
};
use wry::{NewWindowResponse, WebView, WebViewBuilder, WebViewExtMacOS, WryWebView};

/// What the engine reported; AppKit delivers it on the main thread, outside any GPUI update,
/// so it is queued and the window's timer takes it.
pub enum Incoming {
    /// A page → host message and its sender's URL (the bridge checks the origin).
    Message {
        at: Instant,
        from: String,
        raw: String,
    },
    NavigationDenied(String),
    NewWindowDenied(String),
}

pub type Inbox = Rc<RefCell<Vec<Incoming>>>;

/// The page an island shows: its start URL, its files, its navigation rule.
pub struct Spec {
    pub start: String,
    pub serve: fn(&str) -> Option<Asset>,
    pub allow: fn(&str) -> bool,
}

pub struct Island {
    /// Keeps wry's delegates and scheme handler alive.
    webview: WebView,
    _wk: Retained<WryWebView>,
    pub view: NativeView,
}

impl Island {
    pub fn create(
        spec: Spec,
        inbox: Inbox,
        window: &mut Window,
        cx: &mut App,
    ) -> anyhow::Result<Self> {
        let Spec {
            start,
            serve,
            allow,
        } = spec;
        let (nav, new_window) = (inbox.clone(), inbox.clone());
        let webview = WebViewBuilder::new()
            // Never focused at creation: wry would activate the app (bring it to the front).
            .with_focused(false)
            .with_visible(true)
            .with_incognito(true)
            .with_devtools(false)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                assets::response(serve(&request.uri().to_string()))
            })
            .with_navigation_handler(move |url| {
                let ok = allow(&url);
                if !ok {
                    nav.borrow_mut().push(Incoming::NavigationDenied(url));
                }
                ok
            })
            .with_new_window_req_handler(move |url, _| {
                new_window.borrow_mut().push(Incoming::NewWindowDenied(url));
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let at = Instant::now();
                let from = request.uri().to_string();
                let raw = request.into_body();
                inbox.borrow_mut().push(Incoming::Message { at, from, raw });
            })
            .with_url(start)
            .build_as_child(&*window)?;
        let wk = webview.webview();
        // wry put the view inside GPUI's NSView; NativeView wants it outside any hierarchy.
        wk.removeFromSuperview();
        let ptr = NonNull::new(Retained::as_ptr(&wk).cast_mut().cast())
            .ok_or_else(|| anyhow::anyhow!("null WKWebView"))?;
        // SAFETY: `ptr` is a live NSView (held by `wk`), just removed from its superview; this
        // runs on the main thread inside a window update.
        let view = unsafe { NativeView::new(ptr, window, cx)? };
        Ok(Self {
            webview,
            _wk: wk,
            view,
        })
    }

    /// Runs `js` in the page and hands its JSON result to `done` (the smoke checks read what
    /// the page drew).
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        if let Err(e) = self.webview.evaluate_script_with_callback(js, done) {
            eprintln!("faustian-app: island read failed: {e}");
        }
    }

    /// Hands the page one script (a bridge envelope's `to_page_script`).
    pub fn post(&self, script: &str) {
        if let Err(e) = self.webview.evaluate_script(script) {
            eprintln!("faustian-app: island call failed: {e}");
        }
    }
}
