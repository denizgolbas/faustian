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
    collections::HashMap,
    rc::Rc,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use gpui::{AnyElement, AnyWindowHandle, AsyncApp, Window};
use gtk::{
    cairo, glib,
    prelude::{Cast as _, WidgetExt as _},
};
use raw_window_handle::RawWindowHandle;
use s1_bridge::origin::SCHEME;
use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt as _};
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle as WryRaw, WindowHandle, XlibWindowHandle,
    },
};
use x11rb::{
    connection::Connection as _,
    protocol::xproto::{ConnectionExt as _, InputFocus},
    rust_connection::RustConnection,
};

use crate::{
    PhysRect, Reports, Spec,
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

/// The X connection the keyboard's moves are made on ([`Web::focus`], [`Web::unfocus`],
/// [`focus_in`]): one of its own, usable from any thread, as the S1 host had. None if the X
/// server cannot be reached.
fn x() -> Option<&'static RustConnection> {
    static X: OnceLock<Option<RustConnection>> = OnceLock::new();
    X.get_or_init(|| RustConnection::connect(None).ok().map(|(x, _)| x))
        .as_ref()
}

/// Gives `window` the X input focus; true if it has it afterwards.
fn set_focus(window: u32) -> bool {
    let Some(x) = x() else {
        return false;
    };
    let set = x
        .set_input_focus(InputFocus::PARENT, window, x11rb::CURRENT_TIME)
        .map_err(|e| e.to_string())
        .and_then(|c| c.check().map_err(|e| e.to_string()));
    if let Err(e) = set {
        errln!("fa-island-host: the X input focus was refused: {e}");
        return false;
    }
    x.get_input_focus()
        .ok()
        .and_then(|c| c.reply().ok())
        .is_some_and(|f| f.focus == window)
}

/// Whether the X input focus is in the GPUI `window`: on it, or on a window inside it (an
/// island's). GPUI's own "active" is off while an island has it (X tells the window that the
/// focus went out, to a window inside it), so on Linux this is what says the window is the
/// active one ([`os_focus`](crate::os_focus)).
pub fn focus_in(window: &Window) -> bool {
    let (Ok(parent), Some(x)) = (x_window(window), x()) else {
        return false;
    };
    let Some(mut at) = x
        .get_input_focus()
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|f| f.focus)
    else {
        return false;
    };
    // The focus window, then its parents up to the root (a child window is a few deep).
    for _ in 0..8 {
        if at == parent {
            return true;
        }
        match x.query_tree(at).ok().and_then(|c| c.reply().ok()) {
            Some(tree) if tree.parent != x11rb::NONE && at != tree.root => at = tree.parent,
            _ => return false,
        }
    }
    false
}

/// On the island thread; the island's X window (wry's container, a child of `parent`).
fn build(id: usize, spec: Spec, inbox: Reports, parent: u32) -> Result<u32, String> {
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
    // The web view's GTK window is wry's container X window, a foreign one to GDK.
    let container = view
        .webview()
        .toplevel()
        .and_then(|top| top.window())
        .and_then(|w| w.downcast::<gdkx11::X11Window>().ok())
        .map_or(0, |w| w.xid() as u32);
    VIEWS.with(|v| v.borrow_mut().insert(id, view));
    Ok(container)
}

/// One island: its web view lives on the island thread, this is its handle.
pub struct Web {
    id: usize,
    slot: Rc<Slot>,
    /// The GPUI window's X window.
    parent: u32,
    /// The island's own X window (none: 0), which takes the X input focus for its page.
    container: u32,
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
        let container = rx
            .recv_timeout(ANSWER)
            .map_err(|_| anyhow::anyhow!("the island thread did not answer"))?
            .map_err(anyhow::Error::msg)?;
        let slot = Slot::new(move |change| match change {
            Change::Bounds(rect) => queue(move || place(id, rect)),
            Change::Visible(visible) => queue(move || show(id, visible)),
        });
        Ok(Self {
            id,
            slot,
            parent,
            container,
        })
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
    pub fn post(&self, script: &str) {
        let script = script.to_string();
        on_view(self.id, move |view| {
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

    /// Gives the web view the keyboard: the X input focus to the island's window (keys go to
    /// the window that has it), and GTK's focus in it to the web view. No WebKit call moves
    /// the X focus by itself, and a key typed while the GPUI window has it is GPUI's.
    pub fn focus(&self) {
        on_view(self.id, |view| {
            let _ = view.focus();
        });
        if self.container == 0 || !set_focus(self.container) {
            errln!("fa-island-host: the web view did not take the focus");
        }
    }

    /// Gives the keyboard back to the GPUI window; true if it has it afterwards.
    pub fn unfocus(&self) -> bool {
        let took = set_focus(self.parent);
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
            PAGES.with(|pages| pages.borrow_mut().remove(&id));
            PLACES.with(|places| places.borrow_mut().remove(&id));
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
    use super::png_from_bgra;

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
