//! The Windows host: a WebView2 web view as a child window of the GPUI window.
//!
//! From the S3 host (`s3-chats/src/host_win.rs`) and S1's before it. Everything runs on the
//! main thread. wry pumps the message loop while WebView2 starts, so [`Web::open`] must
//! not run while GPUI's app state is borrowed: call it from a task, between updates.
//!
//! The start URL is the bridge's (`faustian-island://<kind>.localhost/…`), so wry's
//! workaround serves the island at `https://faustian-island.<kind>.localhost/`.
//!
//! File drops (`Spec::with_file_drops`) are not bound here: with a drag handler wry turns
//! WebView2's own drag and drop off for the whole page, so a page could no longer take a
//! drop of text either. A dropped file goes on reaching the page as before, as data.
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

use gpui::{AnyElement, AnyWindowHandle, AsyncApp, Window};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use s1_bridge::origin::SCHEME;
use webview2_com::{
    CapturePreviewCompletedHandler,
    Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
};
use windows::Win32::System::Com::{
    IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET, StructuredStorage::CreateStreamOnHGlobal,
};
use wry::{
    MemoryUsageLevel, NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

use crate::{
    PhysRect, Reports, Spec,
    child::{Change, Slot},
    message, navigation, new_window, respond,
};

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

/// One island: its web view, a child window that follows [`Web::element`].
pub struct Web {
    webview: Rc<WebView>,
    slot: Rc<Slot>,
}

impl Web {
    /// Creates the island in `window`, from a task (outside any window update). The same
    /// call on every OS.
    pub fn open(
        spec: Spec,
        inbox: Reports,
        window: AnyWindowHandle,
        cx: &mut AsyncApp,
    ) -> anyhow::Result<Self> {
        let parent = window.update(cx, |_, window, _| hwnd(window))??;
        Self::create(spec, inbox, parent)
    }

    /// `parent` is the GPUI window's HWND. Not inside a GPUI update.
    pub fn create(spec: Spec, inbox: Reports, parent: NonZeroIsize) -> anyhow::Result<Self> {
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
        let child = Rc::downgrade(&webview);
        let slot = Slot::new(move |change| {
            let Some(webview) = child.upgrade() else {
                return;
            };
            let done = match change {
                Change::Bounds(rect) => webview.set_bounds(to_wry(rect)),
                Change::Visible(visible) => webview.set_visible(visible),
            };
            if done.is_err() {
                eprintln!("fa-island-host: the child window refused a change");
            }
        });
        Ok(Self { webview, slot })
    }

    /// The island as an element: the child window follows where this is laid out, and is
    /// hidden after a draw that leaves the element out.
    pub fn element(&self) -> AnyElement {
        self.slot.element()
    }

    /// Hides an island that is still in the layout, or lets it be shown again.
    pub fn set_visible(&self, visible: bool) {
        self.slot.set_visible(visible);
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

    /// [`Web::try_post`], with a refusal written to stderr.
    pub fn post(&self, script: &str) {
        if !self.try_post(script) {
            eprintln!("fa-island-host: island call failed");
        }
    }

    /// Runs `js` in the page and hands its result, as JSON, to `done`.
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        if self
            .webview
            .evaluate_script_with_callback(js, done)
            .is_err()
        {
            eprintln!("fa-island-host: island read failed");
        }
    }

    /// A picture of the page as WebView2 draws it (`CapturePreview`), as PNG bytes, handed
    /// to `done` on this thread; a refusal answers with the reason.
    pub fn snapshot(&self, done: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static) {
        type Done = Box<dyn FnOnce(Result<Vec<u8>, String>)>;
        // Shared by the handler and this call: whichever ends the snapshot takes it.
        let done: Rc<Cell<Option<Done>>> = Rc::new(Cell::new(Some(Box::new(done))));
        let answer = |done: &Cell<Option<Done>>, picture: Result<Vec<u8>, String>| {
            if let Some(done) = done.take() {
                done(picture);
            }
        };
        // SAFETY: COM calls on the UI thread that owns the web view; the stream and the
        // handler are reference counted and live until the handler has run.
        let stream: IStream = match unsafe { CreateStreamOnHGlobal(Default::default(), true) } {
            Ok(stream) => stream,
            Err(e) => return answer(&done, Err(format!("stream: {e}"))),
        };
        let (read_from, in_handler) = (stream.clone(), done.clone());
        let handler = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
            let picture = match hr {
                Ok(()) => read_png(&read_from),
                Err(e) => Err(format!("CapturePreview failed: {e}")),
            };
            answer(&in_handler, picture);
            Ok(())
        }));
        let core = self.webview.webview();
        // SAFETY: as above.
        if let Err(e) = unsafe {
            core.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &handler,
            )
        } {
            answer(&done, Err(format!("CapturePreview: {e}")));
        }
    }

    /// Loads another URL of the island's origin (the navigation rule still applies).
    pub fn load(&self, url: &str) -> bool {
        self.webview.load_url(url).is_ok()
    }
}

/// The bytes WebView2 wrote into `stream`.
fn read_png(stream: &IStream) -> Result<Vec<u8>, String> {
    // SAFETY: a live stream this thread owns; `buf` has room for `len` bytes.
    unsafe {
        stream
            .Seek(0, STREAM_SEEK_SET, None)
            .map_err(|e| e.to_string())?;
        let mut stat = STATSTG::default();
        stream
            .Stat(&mut stat, STATFLAG_NONAME)
            .map_err(|e| e.to_string())?;
        let len = stat.cbSize as usize;
        let mut buf = vec![0u8; len];
        let mut read = 0u32;
        stream
            .Read(buf.as_mut_ptr().cast(), len as u32, Some(&mut read))
            .ok()
            .map_err(|e| e.to_string())?;
        buf.truncate(read as usize);
        Ok(buf)
    }
}

impl Drop for Web {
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
