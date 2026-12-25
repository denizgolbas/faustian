//! The Windows host: a WebView2 web view as a child window of the GPUI window.
//!
//! From the S3 host (`s3-chats/src/host_win.rs`) and S1's before it. Everything runs on the
//! main thread. wry pumps the message loop while WebView2 starts, so [`Island::open`] must
//! not run while GPUI's app state is borrowed: call it from a task, between updates.
//!
//! The start URL is the bridge's (`faustian-island://<kind>.localhost/…`), so wry's
//! workaround serves the island at `https://faustian-island.<kind>.localhost/`.
//!
//! All islands of the process share one user-data folder under the temp directory and the
//! first island's `CoreWebView2Environment` (one browser process); each still gets its own
//! renderer process. The profile is InPrivate: nothing an island stores outlives it.

use std::{
    cell::{Cell, RefCell},
    num::NonZeroIsize,
    path::PathBuf,
    rc::{Rc, Weak},
};

use gpui::{AnyElement, AnyWindowHandle, AsyncApp, IntoElement, Styled, Window, canvas};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use s1_bridge::origin::SCHEME;
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

use crate::{Inbox, PhysRect, Spec, message, navigation, new_window, respond};

thread_local! {
    /// The live islands of this process, for the shared environment.
    static LIVE: RefCell<Vec<Weak<WebView>>> = const { RefCell::new(Vec::new()) };
}

struct Parent(NonZeroIsize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the HWND belongs to the GPUI window the island lives in; the island is
        // created after that window opened and dropped before it closes.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn hwnd(window: &Window) -> anyhow::Result<NonZeroIsize> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => Ok(h.hwnd),
        other => Err(anyhow::anyhow!("not a Win32 window: {other:?}")),
    }
}

fn data_dir() -> PathBuf {
    std::env::temp_dir().join(format!("faustian-islands-{}", std::process::id()))
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32).into(),
    }
}

/// One island: its web view, a child window that follows [`Island::element`].
pub struct Island {
    webview: Rc<WebView>,
    placed: Rc<Cell<Option<PhysRect>>>,
}

impl Island {
    /// Creates the island in `window`, from a task (outside any window update). The same
    /// call on every OS.
    pub fn open(
        spec: Spec,
        inbox: Inbox,
        window: AnyWindowHandle,
        cx: &mut AsyncApp,
    ) -> anyhow::Result<Self> {
        let parent = window.update(cx, |_, window, _| hwnd(window))??;
        Self::create(spec, inbox, parent)
    }

    /// `parent` is the GPUI window's HWND. Not inside a GPUI update.
    pub fn create(spec: Spec, inbox: Inbox, parent: NonZeroIsize) -> anyhow::Result<Self> {
        let start = spec.start.clone();
        let (files, rule) = (spec.clone(), spec);
        let (nav, popups, messages) = (inbox.clone(), inbox.clone(), inbox);
        let mut context = WebContext::new(Some(data_dir()));
        let mut builder = WebViewBuilder::new_with_web_context(&mut context)
            // Out of sight until the layout places it.
            .with_bounds(to_wry(PhysRect {
                x: 0,
                y: 0,
                w: 1,
                h: 1,
            }))
            .with_visible(false)
            .with_incognito(true)
            // Creating an island must not move keyboard focus.
            .with_focused(false)
            .with_devtools(false)
            .with_https_scheme(true)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                respond(&files, &request.uri().to_string())
            })
            .with_navigation_handler(move |url| navigation(&rule, &nav, url))
            .with_new_window_req_handler(move |url, _| {
                new_window(&popups, url);
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let from = request.uri().to_string();
                message(&messages, from, request.into_body());
            })
            .with_url(start);
        let first = LIVE.with(|live| live.borrow().iter().find_map(Weak::upgrade));
        if let Some(first) = first {
            builder = builder.with_environment(first.environment());
        }
        let webview = Rc::new(builder.build_as_child(&Parent(parent))?);
        LIVE.with(|live| {
            let mut live = live.borrow_mut();
            live.retain(|w| w.strong_count() > 0);
            live.push(Rc::downgrade(&webview));
        });
        Ok(Self {
            webview,
            placed: Rc::default(),
        })
    }

    /// The island as an element: the child window follows where this is laid out. The first
    /// layout also shows it.
    pub fn element(&self) -> AnyElement {
        let (webview, placed) = (self.webview.clone(), self.placed.clone());
        // Prepaint runs once per drawn frame with the slot's rectangle in window coordinates.
        canvas(
            move |bounds, window, _cx| {
                let rect = PhysRect::of(
                    bounds.origin.x.into(),
                    bounds.origin.y.into(),
                    bounds.size.width.into(),
                    bounds.size.height.into(),
                    window.scale_factor(),
                );
                if placed.get() != Some(rect) {
                    let first = placed.get().is_none();
                    if webview.set_bounds(to_wry(rect)).is_ok() {
                        placed.set(Some(rect));
                        if first {
                            let _ = webview.set_visible(true);
                        }
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full()
        .into_any_element()
    }

    /// Shows or hides the child window. An island that is left out of the layout must be
    /// hidden with this: nothing else moves its window away.
    pub fn set_visible(&self, visible: bool) {
        if self.webview.set_visible(visible).is_err() {
            eprintln!("fa-island-host: set_visible failed");
        }
    }

    /// The warm state of plan/03 §4.8: WebView2's `MemoryUsageTargetLevel`, `Low` while the
    /// island is hidden. True when the engine took it.
    pub fn set_memory_low(&self, low: bool) -> bool {
        let level = if low {
            MemoryUsageLevel::Low
        } else {
            MemoryUsageLevel::Normal
        };
        self.webview.set_memory_usage_level(level).is_ok()
    }

    /// Hands the page one script (a bridge envelope's `to_page_script`). False when the
    /// engine refused the call.
    pub fn try_post(&self, script: &str) -> bool {
        self.webview.evaluate_script(script).is_ok()
    }

    /// [`Island::try_post`], with a refusal written to stderr.
    pub fn post(&self, script: &str) {
        if !self.try_post(script) {
            eprintln!("fa-island-host: island call failed");
        }
    }

    /// Loads another URL of the island's origin (the navigation rule still applies).
    pub fn load(&self, url: &str) -> bool {
        self.webview.load_url(url).is_ok()
    }
}

impl Drop for Island {
    fn drop(&mut self) {
        let last = LIVE.with(|live| {
            live.borrow()
                .iter()
                .filter(|w| w.strong_count() > 0)
                .count()
        }) <= 1;
        if last {
            // Best effort, and only once the last web view is gone: the browser process may
            // still hold files for a moment.
            let _ = std::fs::remove_dir_all(data_dir());
        }
    }
}
