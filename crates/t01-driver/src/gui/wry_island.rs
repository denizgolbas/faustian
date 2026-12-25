//! The island on macOS (WKWebView) and Windows (WebView2): a wry child web view of the GPUI
//! window, below the top bar. Every engine callback only puts a message on the app's channel;
//! nothing here touches GPUI state.

use raw_window_handle::RawWindowHandle;
use s1_bridge::{assets, origin::SCHEME};
use t01_driver::page;
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};

use super::{Msg, Parent, Sink, Slot};

pub struct Island {
    webview: WebView,
    #[cfg(windows)]
    data_dir: std::path::PathBuf,
}

impl Island {
    /// Call outside any GPUI update: WebView2 pumps window messages while it starts.
    pub fn create(raw: RawWindowHandle, slot: Slot, sink: Sink) -> Result<Self, String> {
        let parent = Parent(raw);
        let (nav, win, ipc) = (sink.clone(), sink.clone(), sink);
        #[cfg(windows)]
        let data_dir =
            std::env::temp_dir().join(format!("faustian-t01-webview-{}", std::process::id()));
        #[cfg(windows)]
        let mut context = wry::WebContext::new(Some(data_dir.clone()));
        #[cfg(windows)]
        let builder = {
            use wry::WebViewBuilderExtWindows as _;
            WebViewBuilder::new_with_web_context(&mut context).with_https_scheme(true)
        };
        #[cfg(not(windows))]
        let builder = WebViewBuilder::new();
        let webview = builder
            .with_bounds(to_wry(slot))
            // Never focused at creation: on macOS wry would activate the app for a focused view.
            .with_focused(false)
            .with_visible(true)
            .with_incognito(true)
            .with_devtools(false)
            .with_custom_protocol(SCHEME.into(), |_id, request| {
                assets::response(page::serve(&request.uri().to_string()))
            })
            .with_navigation_handler(move |url| {
                let ok = page::allow(&url);
                if !ok {
                    let _ = nav.unbounded_send(Msg::Denied(url));
                }
                ok
            })
            .with_new_window_req_handler(move |url, _| {
                let _ = win.unbounded_send(Msg::Denied(url));
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let from = request.uri().to_string();
                let raw = request.into_body();
                let _ = ipc.unbounded_send(Msg::Page { from, raw });
            })
            .with_url(page::start_url())
            .build_as_child(&parent)
            .map_err(|e| format!("island: {e}"))?;
        Ok(Self {
            webview,
            #[cfg(windows)]
            data_dir,
        })
    }

    pub fn post(&self, script: &str) {
        if let Err(e) = self.webview.evaluate_script(script) {
            eprintln!("faustian-t01: evaluate_script: {e}");
        }
    }

    pub fn set_bounds(&self, slot: Slot) {
        if let Err(e) = self.webview.set_bounds(to_wry(slot)) {
            eprintln!("faustian-t01: set_bounds: {e}");
        }
    }
}

#[cfg(windows)]
impl Drop for Island {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.data_dir);
    }
}

fn to_wry(s: Slot) -> Rect {
    Rect {
        position: LogicalPosition::new(s.x as f64, s.y as f64).into(),
        size: LogicalSize::new(s.w.max(1.0) as f64, s.h.max(1.0) as f64).into(),
    }
}
