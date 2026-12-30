//! The Linux host: a WebKitGTK web view as an X11 child window of the GPUI window.
//!
//! From the S3 host (`s3-chats/src/host_linux.rs`) and S1's before it: GPUI's Linux backend
//! has no GTK main loop, so the islands live on one thread that runs `gtk::main()` with its
//! own X connection, and every call crosses to it as a queued closure. That thread is never
//! ended. The engine's reports come from that thread, which is why [`Reports`] can cross
//! threads.
//!
//! Every island after the first is put into the first one's web process (`related-view`,
//! plan/03 §4.8). wry's child web view is X11 only: under Wayland the GPUI window has to run
//! on XWayland.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use gpui::{AnyElement, AnyWindowHandle, AsyncApp, Window};
use gtk::{
    cairo, gdk, glib,
    glib::translate::{ToGlibPtr as _, ToGlibPtrMut as _},
    prelude::*,
};
use raw_window_handle::RawWindowHandle;
use s1_bridge::origin::SCHEME;
use webkit2gtk::{LoadEvent, SnapshotOptions, SnapshotRegion, WebViewExt as _};
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle as WryRaw, WindowHandle, XlibWindowHandle,
    },
};
use x11_dl::xlib;
use x11rb::{protocol::xproto::ConnectionExt as _, rust_connection::RustConnection};

use crate::{
    NO_PASTE_KEY, PasteKey, PhysRect, Reports, Spec,
    child::{Change, Slot},
    dragged, message, navigation, new_window, respond,
};

thread_local! {
    /// The web views, on the GTK thread only.
    static VIEWS: RefCell<HashMap<usize, WebView>> = RefCell::new(HashMap::new());
    /// The pages of the live islands, on the GTK thread only ([`respond_any`]).
    static PAGES: RefCell<HashMap<usize, Spec>> = RefCell::new(HashMap::new());
    /// Where each island was last told to be, on the GTK thread only ([`place`]).
    static PLACES: RefCell<HashMap<usize, PhysRect>> = RefCell::new(HashMap::new());
    /// The islands whose first load wry has committed, on the GTK thread only: before it wry
    /// keeps the scripts it is given and runs them then, in their order ([`Web::post`]).
    static COMMITTED: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
    /// Each island's last paste key, on the GTK thread only ([`Web::pasted_image`]).
    static PASTE_KEYS: RefCell<HashMap<usize, PasteKey>> = RefCell::new(HashMap::new());
}

/// Whether a key pressed in an island pastes there, as WebKitGTK binds it: Ctrl+V (Ctrl+Shift+V
/// too) and Shift+Insert.
fn paste_key(key: gdk::keys::Key, state: gdk::ModifierType) -> bool {
    use gdk::keys::constants as k;
    let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
    let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
    let alt = state.contains(gdk::ModifierType::MOD1_MASK);
    let key = key.to_lower();
    if alt {
        false
    } else if key == k::v {
        ctrl
    } else {
        (key == k::Insert || key == k::KP_Insert) && shift && !ctrl
    }
}

/// The script that hands the page an envelope given as its argument `s` ([`Web::post`]):
/// always the same, so the page keeps one script, not one per envelope.
const RECEIVE: &str = "window.__faustian&&window.__faustian.receive(JSON.parse(s));";

/// [`RECEIVE`]'s arguments: the envelope's JSON as `s`, in the `a{sv}` dictionary
/// `call_async_javascript_function` takes.
fn receive_args(json: &str) -> glib::Variant {
    let args = glib::VariantDict::new(None);
    args.insert_value("s", &json.to_variant());
    args.end()
}

/// When a new place is applied again. A resize that comes soon after the web view was made
/// can be undone by GTK: the X window has the new size, but the web view inside it is laid
/// out again from an older size (seen: the page stayed 1 px wide, the size it was created
/// with, in two runs out of three). Applying the same place again a moment later settles it.
const AGAIN: [Duration; 3] = [
    Duration::from_millis(50),
    Duration::from_millis(250),
    Duration::from_millis(1000),
];

/// Moves island `id` to `rect`, now and again at [`AGAIN`] unless it has been moved since.
/// On the island thread.
fn place(id: usize, rect: PhysRect) {
    let apply = move || {
        VIEWS.with(|v| {
            if let Some(view) = v.borrow().get(&id)
                && view.set_bounds(to_wry(rect)).is_err()
            {
                errln!("fa-island-host: the child window refused its place");
            }
        });
    };
    PLACES.with(|places| places.borrow_mut().insert(id, rect));
    apply();
    for after in AGAIN {
        glib::timeout_add_local(after, move || {
            if PLACES.with(|places| places.borrow().get(&id) == Some(&rect)) {
                apply();
            }
            glib::ControlFlow::Break
        });
    }
}

/// Shows or hides island `id`. On the island thread.
///
/// A web view that was hidden comes back in the size it was created with (seen: the page
/// was 1 px wide after its island had been left out of the layout and laid out again, in
/// three runs out of three), so showing it puts it at its place again ([`place`]).
fn show(id: usize, visible: bool) {
    VIEWS.with(|v| {
        if let Some(view) = v.borrow().get(&id)
            && view.set_visible(visible).is_err()
        {
            errln!("fa-island-host: the child window refused a change");
        }
    });
    if visible && let Some(rect) = PLACES.with(|places| places.borrow().get(&id).copied()) {
        place(id, rect);
    }
}

/// The scheme handler's answer on Linux. Islands after the first share the first one's
/// WebKit context (`related-view`), and a context has one handler per scheme: the first
/// island's. So whichever island's handler is called, it answers from the page whose files
/// the URL names; origins differ per kind, so at most one page has them. Without this a
/// second island of another kind got "not found" for its own start page.
fn respond_any(url: &str) -> http::Response<std::borrow::Cow<'static, [u8]>> {
    PAGES.with(|pages| {
        let pages = pages.borrow();
        let owner = pages.values().find(|spec| (spec.serve)(url).is_some());
        match owner.or_else(|| pages.values().next()) {
            Some(spec) => respond(spec, url),
            None => s1_bridge::assets::response(None),
        }
    })
}

/// Where a web view is while the layout has no place for it: far outside the window.
const OFF_SCREEN: PhysRect = PhysRect {
    x: -30000,
    y: -30000,
    w: 1,
    h: 1,
};

/// How long a call waits for the island thread.
const ANSWER: Duration = Duration::from_secs(30);
/// How long [`Web::unfocus`] waits for the island thread to say where the X focus went.
const UNFOCUS: Duration = Duration::from_secs(1);

static NEXT: AtomicUsize = AtomicUsize::new(1);
static GTK: OnceLock<Result<(), String>> = OnceLock::new();

struct Parent(u32);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = WryRaw::Xlib(XlibWindowHandle::new(self.0.into()));
        // SAFETY: the id names the live GPUI window that owns the island; the island is
        // dropped before that window goes away.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn x_window(window: &Window) -> anyhow::Result<u32> {
    match raw_window_handle::HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xcb(h)) => Ok(h.window.get()),
        other => Err(anyhow::anyhow!("not an X11 window: {other:?}")),
    }
}

/// The GPUI window can be destroyed while its islands still exist (the app quits, the window
/// is closed): the X server then destroys the child windows with it, and the next request
/// this thread makes for one of them is answered with `BadWindow`. GDK ends the process on
/// an X error (`_exit(1)`), which would turn every clean quit into a failure. The islands are
/// gone with their window either way, so X errors on this thread's connection are trapped
/// for as long as it runs.
fn trap_x_errors() {
    #[allow(deprecated)]
    gtk::gdk::error_trap_push();
}

/// Starts the island thread once.
fn gtk_thread() -> Result<(), String> {
    GTK.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("island-gtk".into())
            .spawn(move || {
                // On a Wayland session GDK would pick Wayland; a Wayland client cannot be a
                // child of an X window.
                gtk::gdk::set_allowed_backends("x11");
                match gtk::init() {
                    Ok(()) => {
                        trap_x_errors();
                        let _ = tx.send(Ok(()));
                        gtk::main();
                    }
                    Err(e) => {
                        let _ = tx.send(Err(format!("gtk init: {e}")));
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        rx.recv()
            .map_err(|_| "the island thread died while starting".to_string())?
    })
    .clone()
}

/// Queues `f` on the island thread's main loop. Always queued, never run inline.
fn queue(f: impl FnOnce() + Send + 'static) {
    let mut f = Some(f);
    glib::idle_add_full(glib::Priority::DEFAULT, move || {
        if let Some(f) = f.take() {
            f();
        }
        glib::ControlFlow::Break
    });
}

fn on_view(id: usize, f: impl FnOnce(&WebView) + Send + 'static) {
    queue(move || {
        VIEWS.with(|v| {
            if let Some(view) = v.borrow().get(&id) {
                f(view);
            }
        });
    });
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32).into(),
    }
}

// The keyboard on Linux is the X input focus. The GPUI window and an island's web view are
// X windows of two clients, and the X server sends a key to the focus window or, when the
// pointer is inside a window within it, to that one. Nothing moves the X focus by itself (wry
// and GTK leave that to a window manager, and an island is no client of one), so the host
// does what the h5mf9j spike found needed (`spikes/h5mf9j/RAPOR.md`, finding 1;
// `s1-focus`'s Linux host):
// - the X focus goes to the web view's own X window ([`take_keyboard`]), or back to the GPUI
//   window ([`Web::unfocus`]);
// - GTK is told with a focus-change event ([`gtk_focus`]): GDK tracks no focus for wry's
//   foreign window, so WebKit would never tell the page it has it;
// - the island's windows ask for key events only while its page has the keyboard
//   ([`want_keys`]): with the pointer over the island they would take the window's keys;
// - a click in the island gives it the keyboard (its press handler, set in [`build`]).

/// The X window of the web view itself, which gets the X focus for the page. Not wry's outer
/// window for the island: that one is a foreign GDK window with no widget behind it, and GTK
/// drops a key that arrives on it, where the X server sends keys while the pointer is outside
/// the island.
fn island_xid(web: &impl IsA<gtk::Widget>) -> Option<xlib::Window> {
    let window = web.window()?;
    Some(window.downcast::<gdkx11::X11Window>().ok()?.xid())
}

/// On the island thread: the keyboard to the island: its windows take keys again, the X focus
/// goes to the web view's window, GTK's focus to the web view, and GTK is told its window is
/// the active one. False if the web view has no X window yet.
fn take_keyboard(web: &impl IsA<gtk::Widget>) -> bool {
    want_keys(web, true);
    let Some(xid) = island_xid(web) else {
        return false;
    };
    set_input_focus(xid);
    web.grab_focus();
    gtk_focus(web, true);
    true
}

/// Tells GTK that the island's window gained or lost the keyboard, with the focus-change event
/// X would have sent a window GDK tracks; GTK passes it on to the web view, WebKit to the page
/// (`document.hasFocus()`, `focus` and `blur` on `window`).
fn gtk_focus(web: &impl IsA<gtk::Widget>, has: bool) {
    let Some(top) = web.toplevel() else { return };
    let Some(window) = top.window() else { return };
    let mut event = gdk::Event::new(gdk::EventType::FocusChange);
    // SAFETY: a fresh GdkEvent of the focus-change type, so `focus_change` is its live
    // variant. The window's reference is handed to the event, which releases it when freed.
    unsafe {
        let raw: *mut gdk::ffi::GdkEvent = event.to_glib_none_mut().0;
        (*raw).focus_change.window = window.to_glib_full();
        (*raw).focus_change.send_event = 1;
        (*raw).focus_change.in_ = i16::from(has);
    }
    top.event(&event);
}

/// Whether the island's X windows ask for key events: off while the window's own content has
/// the keyboard, so a key pressed with the pointer over the island still reaches the window.
fn want_keys(web: &impl IsA<gtk::Widget>, on: bool) {
    let keys = gdk::EventMask::KEY_PRESS_MASK | gdk::EventMask::KEY_RELEASE_MASK;
    let mut windows: Vec<gdk::Window> = Vec::new();
    if let Some(top) = web.toplevel().and_then(|t| t.window()) {
        windows.extend(top.children());
        windows.push(top);
    }
    if let Some(own) = web.window() {
        windows.extend(own.children());
        windows.push(own);
    }
    for window in windows {
        let events = window.events();
        window.set_events(if on { events | keys } else { events - keys });
    }
}

/// `f` with GDK's own X display, on the island thread, X errors trapped (a window that just
/// went away must not end the process), and synced afterwards.
fn with_display<T>(f: impl FnOnce(&xlib::Xlib, *mut xlib::Display) -> T) -> Option<T> {
    let display = gdk::Display::default()?
        .downcast::<gdkx11::X11Display>()
        .ok()?;
    let xlib = xlib::Xlib::open().ok()?;
    // SAFETY: the pointer is the live Xlib display of GDK's default display, used on the GTK
    // thread that owns it.
    let raw = unsafe { gdkx11::ffi::gdk_x11_display_get_xdisplay(display.to_glib_none().0) };
    display.error_trap_push();
    let out = f(&xlib, raw.cast());
    // SAFETY: `raw` is the display above; XSync has no other requirement.
    unsafe { (xlib.XSync)(raw.cast(), xlib::False) };
    display.error_trap_pop_ignored();
    Some(out)
}

fn set_input_focus(window: xlib::Window) {
    with_display(|x, display| {
        // SAFETY: a live display and a window id; an id that is gone is an X error, trapped.
        unsafe { (x.XSetInputFocus)(display, window, xlib::RevertToParent, xlib::CurrentTime) };
    });
}

fn input_focus() -> Option<xlib::Window> {
    with_display(|x, display| {
        let (mut focus, mut revert) = (0, 0);
        // SAFETY: a live display and two out-pointers to locals.
        unsafe { (x.XGetInputFocus)(display, &mut focus, &mut revert) };
        focus
    })
}

/// Whether the X input focus is in the GPUI `window`: on it, or on a window inside it (an
/// island's). GPUI's own "active" goes off while an island has it (X tells the window the
/// focus went out, into a window inside it), so on Linux this is what says the window is the
/// active one for the keyboard's moves. Read on a connection of its own, from the window's
/// thread.
pub fn focus_in(window: &Window) -> bool {
    static X: OnceLock<Option<RustConnection>> = OnceLock::new();
    let x = X.get_or_init(|| RustConnection::connect(None).ok().map(|(x, _)| x));
    let (Ok(parent), Some(x)) = (x_window(window), x.as_ref()) else {
        return false;
    };
    let Some(focus) = x
        .get_input_focus()
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|f| f.focus)
    else {
        return false;
    };
    crate::os_focus::inside(focus, parent, |at| {
        let tree = x.query_tree(at).ok()?.reply().ok()?;
        Some(tree.parent).filter(|&p| p != x11rb::NONE && at != tree.root)
    })
}

/// On the island thread.
fn build(id: usize, spec: Spec, inbox: Reports, parent: u32) -> Result<(), String> {
    let start = spec.start.clone();
    let drops = spec.drops.clone();
    PAGES.with(|pages| pages.borrow_mut().insert(id, spec.clone()));
    let rule = spec;
    let (nav, popups, messages) = (inbox.clone(), inbox.clone(), inbox);
    let mut builder = WebViewBuilder::new()
        // Out of sight until the layout places it, but not hidden: a WebKitGTK view that is
        // created hidden and shown later never gets an animation frame (its GDK frame clock
        // is missing), and a page that waits for one before it says it is ready waits for
        // ever.
        .with_bounds(to_wry(OFF_SCREEN))
        .with_incognito(true)
        .with_devtools(false)
        .with_custom_protocol(SCHEME.into(), move |_id, request| {
            respond_any(&request.uri().to_string())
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
    // Only an island that asked for file drops gets wry's drag handler (called on this
    // thread): without one a drag is WebKit's alone, as before.
    if let Some(drops) = drops {
        builder = builder.with_drag_drop_handler(move |event| dragged(&drops, event));
    }
    let related = VIEWS.with(|v| v.borrow().values().next().map(WebViewExtUnix::webview));
    if let Some(related) = related {
        builder = builder.with_related_view(related);
    }
    let view = builder.build_as_child(&Parent(parent)).map_err(|e| {
        PAGES.with(|pages| pages.borrow_mut().remove(&id));
        format!("web view: {e}")
    })?;
    let web = view.webview();
    // Until the island is given the keyboard it takes no keys.
    want_keys(&web, false);
    // A click in the island gives it the keyboard; its page then says so (`focus.changed`),
    // and the window's handover follows.
    web.connect_button_press_event(|web, _| {
        take_keyboard(web);
        glib::Propagation::Proceed
    });
    // The user's paste key lets the page have the clipboard's picture read once
    // ([`Web::pasted_image`]). The key is still WebKit's: it pastes the text as ever.
    web.connect_key_press_event(move |_, event| {
        if paste_key(event.keyval(), event.state()) {
            PASTE_KEYS.with(|k| {
                k.borrow_mut()
                    .entry(id)
                    .or_default()
                    .pressed(Instant::now())
            });
        }
        glib::Propagation::Proceed
    });
    // Told after wry's own handler, which runs the scripts it kept (handlers run in the order
    // they were connected, and wry's was connected when the view was built).
    web.connect_load_changed(move |_, event| {
        if event == LoadEvent::Committed {
            COMMITTED.with(|c| c.borrow_mut().insert(id));
        }
    });
    VIEWS.with(|v| v.borrow_mut().insert(id, view));
    Ok(())
}

/// One island: its web view lives on the island thread, this is its handle.
pub struct Web {
    id: usize,
    slot: Rc<Slot>,
    /// The GPUI window's X window.
    parent: u32,
}

impl Web {
    /// Creates the island in `window`, from a task (outside any window update). The same
    /// call on every OS. Returns when the web view exists.
    pub fn open(
        spec: Spec,
        inbox: Reports,
        window: AnyWindowHandle,
        cx: &mut AsyncApp,
    ) -> anyhow::Result<Self> {
        let parent = window.update(cx, |_, window, _| x_window(window))??;
        Self::create(spec, inbox, parent)
    }

    /// `parent` is the GPUI window's X window id.
    pub fn create(spec: Spec, inbox: Reports, parent: u32) -> anyhow::Result<Self> {
        gtk_thread().map_err(anyhow::Error::msg)?;
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        queue(move || {
            let _ = tx.send(build(id, spec, inbox, parent));
        });
        rx.recv_timeout(ANSWER)
            .map_err(|_| anyhow::anyhow!("the island thread did not answer"))?
            .map_err(anyhow::Error::msg)?;
        let slot = Slot::new(move |change| match change {
            Change::Bounds(rect) => queue(move || place(id, rect)),
            Change::Visible(visible) => queue(move || show(id, visible)),
        });
        Ok(Self { id, slot, parent })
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

    /// WebKitGTK has no memory level for a web view (plan/03 §4.2): always false.
    pub fn set_memory_low(&self, _low: bool) -> bool {
        false
    }

    /// Draws the page at `zoom` times its CSS size (the engine's zoom level).
    pub fn set_zoom(&self, zoom: f64) {
        on_view(self.id, move |view| {
            if view.zoom(zoom).is_err() {
                errln!("fa-island-host: the zoom was refused");
            }
        });
    }

    /// Queues one script for the page (a bridge envelope's `to_page_script`). The call
    /// happens on the island thread, so this cannot tell whether the engine took it.
    pub fn try_post(&self, script: &str) -> bool {
        self.post(script);
        true
    }

    /// Hands the page one script; a refusal is written to stderr.
    ///
    /// An envelope goes as the argument of a script that is always the same
    /// ([`s1_bridge::envelope::page_json`], WebKitGTK's `call_async_javascript_function`):
    /// WebKit keeps each script it ran by its text, and a script per envelope kept one more
    /// each time. Before wry's first load is committed, and for any other script, it goes to
    /// wry as ever: wry keeps those until then and runs them first, so the page gets them in
    /// their order. Both run in the page's own world.
    pub fn post(&self, script: &str) {
        let (id, script) = (self.id, script.to_string());
        on_view(id, move |view| {
            let committed = COMMITTED.with(|c| c.borrow().contains(&id));
            if committed && let Some(json) = s1_bridge::envelope::page_json(&script) {
                let none: Option<&gtk::gio::Cancellable> = None;
                view.webview().call_async_javascript_function(
                    RECEIVE,
                    Some(&receive_args(json)),
                    None,
                    None,
                    none,
                    |_| {},
                );
                return;
            }
            if view.evaluate_script(&script).is_err() {
                errln!("fa-island-host: island call failed");
            }
        });
    }

    /// Runs `js` in the page and hands its result, as JSON, to `done` (called on the island
    /// thread).
    pub fn read(&self, js: &str, done: impl Fn(String) + Send + 'static) {
        let js = js.to_string();
        on_view(self.id, move |view| {
            if view.evaluate_script_with_callback(&js, done).is_err() {
                errln!("fa-island-host: island read failed");
            }
        });
    }

    /// A picture of the page as WebKit draws it (what is in view), as PNG bytes, handed to
    /// `done` on the island thread; an island that is gone answers with the reason.
    pub fn snapshot(&self, done: impl FnOnce(Result<Vec<u8>, String>) + Send + 'static) {
        let id = self.id;
        queue(move || {
            VIEWS.with(|v| match v.borrow().get(&id) {
                Some(view) => view.webview().snapshot(
                    SnapshotRegion::Visible,
                    SnapshotOptions::NONE,
                    None::<&gtk::gio::Cancellable>,
                    move |picture| {
                        done(
                            picture
                                .map_err(|e| e.to_string())
                                .and_then(|surface| png_of(&surface)),
                        )
                    },
                ),
                None => done(Err("the web view is gone".into())),
            });
        });
    }

    /// The picture on the clipboard as PNG bytes, for the page's `clip.readFiles` (a paste that
    /// gave the page no file: WebKitGTK gives it no picture), handed to `done` on the island
    /// thread: `Ok(None)` when there is no picture there. Only after the user's paste key in
    /// this island, once for each key ([`PasteKey`]); without one, `Err(NO_PASTE_KEY)`. A PNG
    /// is taken as it is, another type of picture (JPEG, BMP…) as GTK reads it, made a PNG
    /// here. The bytes go to `done` only: no file, no log.
    pub fn pasted_image(
        &self,
        done: impl FnOnce(Result<Option<Vec<u8>>, &'static str>) + Send + 'static,
    ) {
        let id = self.id;
        queue(move || {
            let leave = PASTE_KEYS.with(|k| {
                k.borrow_mut()
                    .get_mut(&id)
                    .is_some_and(|k| k.take(Instant::now()))
            });
            if !leave {
                return done(Err(NO_PASTE_KEY));
            }
            let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
            clipboard.request_contents(&gdk::Atom::intern("image/png"), move |clipboard, data| {
                let png = data.data();
                if !png.is_empty() {
                    return done(Ok(Some(png)));
                }
                clipboard.request_image(move |_, picture| {
                    done(match picture {
                        None => Ok(None),
                        Some(p) => p
                            .save_to_bufferv("png", &[])
                            .map(Some)
                            .map_err(|_| "clip_unreadable"),
                    })
                });
            });
        });
    }

    /// Gives the web view the keyboard ([`take_keyboard`]), on the island thread.
    pub fn focus(&self) {
        on_view(self.id, |view| {
            if !take_keyboard(&view.webview()) {
                errln!("fa-island-host: the web view did not take the focus");
            }
        });
    }

    /// Gives the keyboard back to the GPUI window: GTK is told the island lost it, its windows
    /// stop taking keys, and the X focus goes to the GPUI window. On the island thread, after
    /// any move asked before; true if the window has the X focus afterwards (waited for
    /// [`UNFOCUS`] at most).
    pub fn unfocus(&self) -> bool {
        let parent = xlib::Window::from(self.parent);
        let (tx, rx) = mpsc::channel();
        on_view(self.id, move |view| {
            let web = view.webview();
            gtk_focus(&web, false);
            want_keys(&web, false);
            set_input_focus(parent);
            let _ = tx.send(input_focus() == Some(parent));
        });
        let took = rx.recv_timeout(UNFOCUS).unwrap_or(false);
        if !took {
            errln!("fa-island-host: the window did not take the focus back");
        }
        took
    }

    /// Loads another URL of the island's origin (the navigation rule still applies).
    pub fn load(&self, url: &str) -> bool {
        let url = url.to_string();
        on_view(self.id, move |view| {
            if view.load_url(&url).is_err() {
                errln!("fa-island-host: load failed");
            }
        });
        true
    }
}

impl Drop for Web {
    /// Destroys the web view and waits until the X server has done it (the GPUI window must
    /// outlive its child windows; see the S1 host's `close`).
    fn drop(&mut self) {
        let id = self.id;
        let (tx, rx) = mpsc::channel();
        queue(move || {
            VIEWS.with(|v| v.borrow_mut().remove(&id));
            COMMITTED.with(|c| c.borrow_mut().remove(&id));
            PAGES.with(|pages| pages.borrow_mut().remove(&id));
            PLACES.with(|places| places.borrow_mut().remove(&id));
            PASTE_KEYS.with(|k| k.borrow_mut().remove(&id));
            if let Some(display) = gtk::gdk::Display::default() {
                display.sync();
            }
            let _ = tx.send(());
        });
        let _ = rx.recv_timeout(ANSWER);
    }
}

/// WebKit's picture (a cairo image surface) as a PNG.
fn png_of(surface: &cairo::Surface) -> Result<Vec<u8>, String> {
    let image = cairo::ImageSurface::try_from(surface.clone())
        .map_err(|_| "the picture is not an image surface".to_string())?;
    image.flush();
    if image.format() != cairo::Format::ARgb32 && image.format() != cairo::Format::Rgb24 {
        return Err(format!("the picture's format is {:?}", image.format()));
    }
    let (w, h, stride) = (
        image.width() as usize,
        image.height() as usize,
        image.stride() as usize,
    );
    let mut png = Err("the picture has no bytes".to_string());
    image
        .with_data(|data| png = png_from_bgra(data, w, h, stride))
        .map_err(|e| e.to_string())?;
    png
}

/// Rows of cairo's ARGB32 or RGB24 pixels (in memory: blue, green, red, then alpha or
/// nothing), `stride` bytes a row, as an RGBA PNG. A page is opaque, so every pixel is.
fn png_from_bgra(data: &[u8], w: usize, h: usize, stride: usize) -> Result<Vec<u8>, String> {
    if w == 0 || h == 0 || stride < w * 4 || data.len() < stride * (h - 1) + w * 4 {
        return Err(format!(
            "a picture of {w} x {h} with {} bytes, {stride} a row",
            data.len()
        ));
    }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in data.chunks(stride).take(h) {
        for p in row[..w * 4].as_chunks::<4>().0 {
            rgba.extend_from_slice(&[p[2], p[1], p[0], 255]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{RECEIVE, paste_key, png_from_bgra, receive_args};
    use gtk::{gdk, glib};

    /// Ctrl+V (with Shift, and with Caps Lock: a capital V) and Shift+Insert paste, as
    /// WebKitGTK binds them; V alone, Alt+Ctrl+V, Ctrl+Insert (copy) and Ctrl+C do not.
    #[test]
    fn the_paste_keys_are_ctrl_v_and_shift_insert() {
        use gdk::ModifierType as M;
        use gdk::keys::constants as k;
        let ctrl = M::CONTROL_MASK;
        let shift = M::SHIFT_MASK;
        assert!(paste_key(k::v, ctrl));
        assert!(paste_key(k::V, ctrl | shift));
        assert!(paste_key(k::V, ctrl | M::LOCK_MASK));
        assert!(paste_key(k::Insert, shift));
        assert!(paste_key(k::KP_Insert, shift));
        assert!(!paste_key(k::v, M::empty()));
        assert!(!paste_key(k::v, ctrl | M::MOD1_MASK));
        assert!(!paste_key(k::Insert, ctrl));
        assert!(!paste_key(k::Insert, ctrl | shift));
        assert!(!paste_key(k::c, ctrl));
    }

    /// The envelope's JSON reaches the page as the one argument the script reads, as it is.
    #[test]
    fn an_envelope_is_the_receive_scripts_one_argument() {
        let env =
            s1_bridge::envelope::parse(r#"{"v":1,"t":"sys.init","b":{"kind":"x\");alert(1);//"}}"#)
                .unwrap();
        let script = env.to_page_script();
        let json = s1_bridge::envelope::page_json(&script).unwrap();
        let args = receive_args(json);
        assert_eq!(args.type_().as_str(), "a{sv}");
        let dict = glib::VariantDict::new(Some(&args));
        assert_eq!(dict.lookup::<String>("s").unwrap().as_deref(), Some(json));
        assert_eq!(args.n_children(), 1);
        assert!(RECEIVE.contains("JSON.parse(s)"), "{RECEIVE}");
    }

    /// Two rows of two pixels with padding at each row's end, as cairo keeps them: the PNG
    /// has the picture's size and its colours in RGBA order, every pixel opaque.
    #[test]
    fn a_cairo_picture_becomes_a_png_of_its_size_and_colours() {
        // blue, green, red, alpha (or nothing); 2 bytes of padding a row.
        let data = [
            255, 0, 0, 255, /**/ 0, 255, 0, 0, /**/ 9, 9, //
            0, 0, 255, 255, /**/ 10, 20, 30, 255, /**/ 9, 9,
        ];
        let png = png_from_bgra(&data, 2, 2, 10).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let decoder = png::Decoder::new(std::io::Cursor::new(&png));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (2, 2));
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(
            &pixels[..info.buffer_size()],
            [
                0, 0, 255, 255, /**/ 0, 255, 0, 255, //
                255, 0, 0, 255, /**/ 30, 20, 10, 255,
            ]
        );
    }

    /// A picture with no pixels, or with fewer bytes than its size needs, is refused.
    #[test]
    fn a_picture_without_its_bytes_is_refused() {
        assert!(png_from_bgra(&[], 0, 0, 0).is_err());
        assert!(png_from_bgra(&[0; 8], 2, 2, 8).is_err());
        assert!(png_from_bgra(&[0; 16], 2, 2, 4).is_err());
    }
}
