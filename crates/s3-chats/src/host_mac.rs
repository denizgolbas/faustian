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
    /// GPUI's NSView, to draw by hand while the window is hidden.
    pump: Option<Retained<AnyObject>>,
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
                loop {
                    cx.background_executor().timer(StartWatch::WAIT).await;
                    let Some(webview) = held.upgrade() else {
                        break;
                    };
                    if !watch.lock().unwrap().waited() {
                        break;
                    }
                    let why = "it asked for no file";
                    ctl.lock().unwrap().restarted(id, why, Instant::now());
                    apply(&webview, id, vec![Action::Load(start.clone())]);
                }
            })
            .detach();
        self.views.borrow_mut().insert(id, made);
        self.pump();
        Ok(())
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
