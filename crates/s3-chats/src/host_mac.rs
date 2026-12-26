//! The macOS host: many WKWebViews, each shown in the GPUI window as a GPUI `NativeView`.
//!
//! Built like the S1 macOS host (`s1-island/src/mac.rs`, item esk68f, one island): wry
//! builds the web view with the `faustian-island://` scheme handler, page → host IPC and the
//! navigation delegate; the view is then taken out of GPUI's own NSView and handed to GPUI
//! as a `NativeView`, which owns its frame, visibility and stacking. The difference is the
//! count: the window's root view ([`crate::app::Bar`]) holds a map of panes by island id
//! and paints each `NativeView` in its rectangle.
//!
//! Everything runs on the main thread. AppKit delivers the engine's callbacks between GPUI
//! updates, so a handler may lock the controller and call the web view directly.
//!
//! There is no process lever on macOS (plan/03 §4.2: `WKProcessPool` does nothing since
//! macOS 12): every WKWebView gets its own web content process, so `--sharing` changes
//! nothing here.
//!
//! `hidden` is for a desk machine (RULES.md UPDATE 2): the window is never shown, so it gets
//! no display-link frames, and GPUI is made to draw by hand ([`Hosts::pump`]). A hidden web
//! view may get no animation frames at all; numbers from such a run are not measurements.

use std::{
    cell::{OnceCell, RefCell},
    collections::{BTreeMap, HashMap},
    ptr::NonNull,
    rc::{Rc, Weak},
    sync::{Arc, Mutex},
    time::Instant,
};

use gpui::{
    AnyElement, AsyncApp, IntoElement as _, NativeView, ParentElement as _, Styled as _, Window,
    WindowHandle, div, px,
};
use objc2::{msg_send, rc::Retained, runtime::AnyObject};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_bridge::{origin::SCHEME, test_run::Action};
use wry::{
    NewWindowResponse, PageLoadEvent, WebView, WebViewBuilder, WebViewBuilderExtDarwin,
    WebViewExtMacOS,
};

use fa_island_host::StartWatch;

use crate::{PhysRect, Serve, app::Bar, control::Controller};

/// One island as the root view paints it.
struct Pane {
    view: NativeView,
    rect: PhysRect,
    visible: bool,
}

/// The panes of the window, by island id. Lives in the root view.
#[derive(Default)]
pub struct Panes(BTreeMap<usize, Pane>);

impl Panes {
    /// One absolutely placed element per visible pane. A pane that is not painted is hidden
    /// by GPUI.
    pub fn elements(&self, scale: f32) -> Vec<AnyElement> {
        self.0
            .values()
            .filter(|pane| pane.visible)
            .map(|pane| {
                let at = |v: i32| px(v as f32 / scale);
                div()
                    .absolute()
                    .left(at(pane.rect.x))
                    .top(at(pane.rect.y))
                    .w(at(pane.rect.w))
                    .h(at(pane.rect.h))
                    .child(pane.view.clone())
                    .into_any_element()
            })
            .collect()
    }
}

type Slot = Rc<OnceCell<Weak<WebView>>>;

pub struct Hosts {
    window: WindowHandle<Bar>,
    cx: AsyncApp,
    ctl: Arc<Mutex<Controller>>,
    serve: Serve,
    views: RefCell<HashMap<usize, Rc<WebView>>>,
    /// What each island was made with, to make its web view anew ([`Hosts::remake_dead`]).
    made: RefCell<HashMap<usize, (String, PhysRect)>>,
    /// GPUI's NSView, to draw by hand while the window is hidden.
    pump: Option<Retained<AnyObject>>,
}

/// Whether the WKWebView is in a window now. wry builds it inside GPUI's own view; this host
/// takes it out at once and GPUI puts it back, under its view, when the pane is first drawn.
fn in_a_window(webview: &WebView) -> bool {
    let wk = webview.webview();
    // SAFETY: main thread; a plain getter of the live WKWebView wry holds.
    let window: *mut AnyObject = unsafe { msg_send![&*wk, window] };
    !window.is_null()
}

/// What a WKWebView says of itself, for the life of an island that does not start: whether
/// it is loading, how far, its URL, whether it is in a window, and whether the island's
/// scheme has a handler in its configuration.
fn state_of(webview: &WebView) -> String {
    let wk = webview.webview();
    // SAFETY: main thread; `wk` is the live WKWebView wry holds. These are plain getters of
    // its public interface; the URL and its string are nil-checked before they are read.
    unsafe {
        let loading: bool = msg_send![&*wk, isLoading];
        let progress: f64 = msg_send![&*wk, estimatedProgress];
        let url: *mut AnyObject = msg_send![&*wk, URL];
        let mut at = String::from("no URL");
        if !url.is_null() {
            let text: *mut AnyObject = msg_send![url, absoluteString];
            if !text.is_null() {
                let utf8: *const std::ffi::c_char = msg_send![text, UTF8String];
                if !utf8.is_null() {
                    at = std::ffi::CStr::from_ptr(utf8)
                        .to_string_lossy()
                        .into_owned();
                }
            }
        }
        let configuration: *mut AnyObject = msg_send![&*wk, configuration];
        let mut handler = "no configuration";
        if !configuration.is_null()
            && let Ok(scheme) = std::ffi::CString::new(SCHEME)
        {
            let name: *mut AnyObject =
                msg_send![objc2::class!(NSString), stringWithUTF8String: scheme.as_ptr()];
            let registered: *mut AnyObject =
                msg_send![configuration, urlSchemeHandlerForURLScheme: name];
            handler = if registered.is_null() {
                "no scheme handler"
            } else {
                "scheme handler registered"
            };
        }
        format!(
            "{}, progress {progress:.2}, at {at}, {}, {handler}",
            if loading { "loading" } else { "not loading" },
            if in_a_window(webview) {
                "in a window"
            } else {
                "in no window"
            }
        )
    }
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

impl Hosts {
    /// `window` is the spike's window. With `hidden`, GPUI's frames are driven by [`Hosts::pump`].
    pub fn new(
        window: WindowHandle<Bar>,
        cx: &AsyncApp,
        ctl: Arc<Mutex<Controller>>,
        serve: Serve,
        hidden: bool,
    ) -> Result<Self, String> {
        let pump = if hidden {
            window
                .update(&mut cx.clone(), |_, window, _| gpui_view(window))
                .map_err(|e| e.to_string())?
        } else {
            None
        };
        Ok(Self {
            window,
            cx: cx.clone(),
            ctl,
            serve,
            views: RefCell::default(),
            made: RefCell::default(),
            pump,
        })
    }

    /// Creates island `id` at `rect` and loads `url`. Returns when the web view exists.
    /// Do not hold the controller's lock while calling this.
    pub fn create(&self, id: usize, url: String, rect: PhysRect) -> Result<(), String> {
        let serve = self.serve.clone();
        let (ipc, nav, new_window) = (self.ctl.clone(), self.ctl.clone(), self.ctl.clone());
        // The island's life, for a page that never says hello: what was asked for, the page
        // load, the web content process ending.
        let (asked, loads, ended) = (self.ctl.clone(), self.ctl.clone(), self.ctl.clone());
        // The island host's rule (`fa_island_host::StartWatch`): a page that has not asked
        // for a file in time, or whose web content process ended, is loaded again, counted.
        let watch = Arc::new(Mutex::new(StartWatch::default()));
        let (watch_asked, watch_ended) = (watch.clone(), watch.clone());

        let slot: Slot = Rc::default();
        let ipc_slot = slot.clone();
        let (ended_slot, ended_url, start) = (slot.clone(), url.clone(), url.clone());
        let again = url.clone();
        let made_note = self.ctl.clone();
        let made = self
            .window
            .update(
                &mut self.cx.clone(),
                |bar, window, cx| -> Result<Rc<WebView>, String> {
                    let webview = WebViewBuilder::new()
                        // Never focused at creation: wry activates the whole app for a visible,
                        // focused web view, which would bring the app to the front.
                        .with_focused(false)
                        .with_visible(true)
                        .with_incognito(true)
                        .with_devtools(false)
                        .with_custom_protocol(SCHEME.into(), move |_id, request| {
                            let answer = serve(&request.uri().to_string());
                            let what =
                                format!("asked {} {}", request.uri().path(), answer.status());
                            asked.lock().unwrap().note(id, what, Instant::now());
                            watch_asked.lock().unwrap().asked();
                            answer
                        })
                        .with_on_page_load_handler(move |event, url| {
                            let word = match event {
                                PageLoadEvent::Started => "load started",
                                PageLoadEvent::Finished => "load finished",
                            };
                            let what = format!("{word} {url}");
                            loads.lock().unwrap().note(id, what, Instant::now());
                        })
                        .with_on_web_content_process_terminate_handler(move || {
                            let what = "web content process ended";
                            ended.lock().unwrap().note(id, what, Instant::now());
                            if !watch_ended.lock().unwrap().ended() {
                                return;
                            }
                            if let Some(webview) = ended_slot.get().and_then(Weak::upgrade) {
                                let why = "its web content process ended";
                                ended.lock().unwrap().restarted(id, why, Instant::now());
                                apply(&webview, id, vec![Action::Load(ended_url.clone())]);
                            }
                        })
                        .with_navigation_handler(move |url| {
                            let mut ctl = nav.lock().unwrap();
                            let allowed = ctl.navigation_allowed(id, &url);
                            // Whether WebKit got as far as asking: a web view that never
                            // starts may not even do that.
                            let what = format!(
                                "navigation asked for {url}: {}",
                                if allowed { "allowed" } else { "refused" }
                            );
                            ctl.note(id, what, Instant::now());
                            if !allowed {
                                ctl.navigation_denied(id, url);
                            }
                            allowed
                        })
                        .with_new_window_req_handler(move |url, _| {
                            new_window.lock().unwrap().navigation_denied(id, url);
                            NewWindowResponse::Deny
                        })
                        .with_download_started_handler(|_, _| false)
                        .with_ipc_handler(move |request| {
                            let now = Instant::now();
                            let from = request.uri().to_string();
                            // The lock is let go before the engine is called back.
                            let actions =
                                ipc.lock()
                                    .unwrap()
                                    .on_message(id, &from, request.body(), now);
                            if let Some(webview) = ipc_slot.get().and_then(Weak::upgrade) {
                                apply(&webview, id, actions);
                            }
                        })
                        .with_url(url)
                        .build_as_child(&*window)
                        .map_err(|e| format!("WKWebView island {id} could not be created: {e}"))?;
                    let webview = Rc::new(webview);
                    // The island's life starts with what the new web view says of itself,
                    // still inside GPUI's view, where wry built and loaded it.
                    let built = format!("built ({})", state_of(&webview));
                    made_note.lock().unwrap().note(id, built, Instant::now());
                    let wk = webview.webview();
                    // wry put the view inside GPUI's own NSView; NativeView wants one outside any
                    // hierarchy, and places it in a container beneath GPUI's view.
                    wk.removeFromSuperview();
                    let ptr = NonNull::new(Retained::as_ptr(&wk).cast_mut().cast())
                        .ok_or_else(|| "null WKWebView".to_string())?;
                    // SAFETY: `ptr` is a live NSView (wry's web view holds it), just removed from
                    // its superview, and this runs on the main thread inside a window update.
                    let view =
                        unsafe { NativeView::new(ptr, window, cx) }.map_err(|e| e.to_string())?;
                    bar.panes.0.insert(
                        id,
                        Pane {
                            view,
                            rect,
                            visible: true,
                        },
                    );
                    cx.notify();
                    Ok(webview)
                },
            )
            .map_err(|e| e.to_string())??;
        let _ = slot.set(Rc::downgrade(&made));
        // The watch: a page that has not asked for a file after a while is loaded again, a
        // few times. The island going away ends it.
        let (held, ctl) = (Rc::downgrade(&made), self.ctl.clone());
        self.cx
            .spawn(async move |cx| {
                // Loaded again once. A web view that still asks for nothing is not helped by
                // loading (run 51910885776: three loads in vain, six islands of six): its
                // web view is made anew instead (`Hosts::remake_dead`).
                // When GPUI puts the web view back into the window is noted too: a web view
                // that never starts may have been loading while it was in none.
                let mut placed = false;
                for attempt in 0..2 {
                    let until = Instant::now() + StartWatch::WAIT;
                    while Instant::now() < until {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(50))
                            .await;
                        let Some(webview) = held.upgrade() else {
                            return;
                        };
                        if !placed && in_a_window(&webview) {
                            placed = true;
                            ctl.lock().unwrap().note(id, "in a window", Instant::now());
                        }
                    }
                    let Some(webview) = held.upgrade() else {
                        break;
                    };
                    if watch.lock().unwrap().started() {
                        break;
                    }
                    let state = state_of(&webview);
                    if attempt == 0 && watch.lock().unwrap().waited() {
                        let why = format!("it asked for no file ({state})");
                        ctl.lock().unwrap().restarted(id, &why, Instant::now());
                        apply(&webview, id, vec![Action::Load(start.clone())]);
                    } else {
                        ctl.lock().unwrap().wants_remake(id, &state, Instant::now());
                    }
                }
            })
            .detach();
        self.views.borrow_mut().insert(id, made);
        self.made.borrow_mut().insert(id, (again, rect));
        self.pump();
        Ok(())
    }

    /// Makes anew the web view of every island that asked for it (a page that did not start
    /// even when loaded again): the old web view is destroyed, a new one made in its place
    /// with the same page, and the island's record says so. Returns how many. Call it from
    /// the scenario's tick, outside any GPUI update.
    pub fn remake_dead(&self) -> usize {
        let ids = self.ctl.lock().unwrap().take_remakes();
        let mut done = 0;
        for id in ids {
            let Some((url, rect)) = self.made.borrow().get(&id).cloned() else {
                continue;
            };
            self.destroy(id);
            self.ctl.lock().unwrap().remade(id, Instant::now());
            match self.create(id, url, rect) {
                Ok(()) => done += 1,
                Err(e) => eprintln!("s3-chats: island {id} could not be made again: {e}"),
            }
        }
        done
    }

    fn with_panes(&self, f: impl FnOnce(&mut Panes)) {
        let _ = self.window.update(&mut self.cx.clone(), |bar, _, cx| {
            f(&mut bar.panes);
            cx.notify();
        });
        self.pump();
    }

    pub fn set_visible(&self, id: usize, visible: bool) {
        self.with_panes(|panes| {
            if let Some(pane) = panes.0.get_mut(&id) {
                pane.visible = visible;
            }
        });
    }

    /// WKWebView has no memory level for a web view (plan/03 §4.2): always false.
    pub fn set_memory_low(&self, _id: usize, _low: bool) -> bool {
        false
    }

    /// Host → page: evaluates one bridge envelope's script.
    pub fn post(&self, id: usize, script: String) {
        let view = self.views.borrow().get(&id).cloned();
        if let Some(view) = view {
            apply(&view, id, vec![Action::Post(script)]);
        }
    }

    pub fn destroy(&self, id: usize) -> bool {
        // The native view goes first, then the web view it showed.
        self.with_panes(|panes| {
            panes.0.remove(&id);
        });
        let view = self.views.borrow_mut().remove(&id);
        drop(view);
        true
    }

    pub fn close_all(&self) -> bool {
        self.with_panes(|panes| panes.0.clear());
        let views: Vec<_> = self.views.borrow_mut().drain().collect();
        drop(views);
        true
    }

    /// Hidden window only: makes GPUI draw one frame now, native view placement included
    /// (what AppKit's display link does for a shown window). Call outside any GPUI update.
    pub fn pump(&self) {
        let Some(view) = &self.pump else { return };
        // SAFETY: main thread; `view` is GPUI's live NSView (retained); the layer is nil-checked.
        unsafe {
            let layer: *mut AnyObject = msg_send![&**view, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setNeedsDisplay];
                let _: () = msg_send![layer, displayIfNeeded];
            }
        }
    }
}

fn gpui_view(window: &Window) -> Option<Retained<AnyObject>> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: the handle's view is GPUI's live NSView; retaining it keeps it alive.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<AnyObject>()) }
}
