//! Linux host: a WebKitGTK web view in an X11 child window of the GPUI window, on its own GTK
//! thread, as in s1-island-linux (spikes/a155pd: that thread is never ended). The freeze test
//! needs four things that host does not expose, so this one is the freeze test's own:
//! - a snapshot (`webkit_web_view_get_snapshot`, a cairo image surface, copied on the CPU);
//! - hide and show that return once the X server has done them (the island's X connection is
//!   synced on the GTK thread before the caller goes on);
//! - X keyboard focus moved between the island and the GPUI window;
//! - the window's pixels (X `GetImage`) and key presses through XTest, on connections of
//!   their own.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use gtk::{cairo, glib};
use s1_bridge::{assets, origin};
use s1_freeze::{
    PhysRect,
    fault::{self, Fault},
    frames::Capture,
    page,
};
use s1_island_linux::backend::{Backend, BackendSetting, Session, decide};
use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt as _};
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder, WebViewExtUnix as _,
    dpi::{PhysicalPosition, PhysicalSize},
    raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XlibWindowHandle,
    },
};
use x11rb::{
    connection::Connection as _,
    protocol::{
        xproto::{ChangeWindowAttributesAux, ConnectionExt as _, ImageFormat, InputFocus},
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

use crate::{
    app::{Ev, Host, Snap, Tx},
    capture::Capturer,
};

thread_local! {
    static VIEW: RefCell<Option<WebView>> = const { RefCell::new(None) };
}

/// GPUI on X11 (also on a Wayland session, through XWayland), as the S1.4 host decides.
/// The window is always shown here (`_shown` is macOS's question).
pub fn application(_shown: bool) -> gpui::Application {
    let session = Session::from_env(|name| std::env::var(name).ok());
    let modes = match decide(BackendSetting::Auto, session) {
        Ok(d) if d.islands && d.backend == Backend::X11 => gpui::WindowingModes::X11,
        other => {
            eprintln!("faustian-freeze: no X server for the island: {other:?}");
            std::process::exit(3);
        }
    };
    gpui_platform::linux(modes)
}

/// The GPUI window's X window id.
pub fn parent(window: &gpui::Window) -> Result<u32, String> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xcb(h)) => Ok(h.window.get()),
        other => Err(format!("not an X11 window: {other:?}")),
    }
}

struct Parent(u32);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Xlib(XlibWindowHandle::new(self.0.into()));
        // SAFETY: the id names the live GPUI window; the process exits with it.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

fn to_wry(r: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(r.x, r.y).into(),
        size: PhysicalSize::new(r.w, r.h).into(),
    }
}

/// Queues `f` on the GTK thread (never inline: see s1-island-linux's host).
fn queue(f: impl FnOnce() + Send + 'static) {
    let mut f = Some(f);
    glib::idle_add_full(glib::Priority::DEFAULT, move || {
        if let Some(f) = f.take() {
            f();
        }
        glib::ControlFlow::Break
    });
}

fn with_view(f: impl FnOnce(&WebView) + Send + 'static) {
    queue(move || VIEW.with(|v| v.borrow().as_ref().map(f)).unwrap_or(()));
}

/// Runs `f` on the GTK thread and waits for it, then syncs that thread's X connection so
/// whatever `f` asked of the X server is done when this returns.
fn on_gtk_sync(f: impl FnOnce(&WebView) + Send + 'static) -> bool {
    let (tx, rx) = mpsc::channel();
    queue(move || {
        VIEW.with(|v| {
            if let Some(view) = v.borrow().as_ref() {
                f(view);
            }
        });
        if let Some(display) = gtk::gdk::Display::default() {
            display.sync();
        }
        let _ = tx.send(());
    });
    rx.recv_timeout(Duration::from_secs(2)).is_ok()
}

pub struct LinuxHost {
    xid: u32,
    x: RustConnection,
    keycodes: RefCell<Option<Vec<(u32, u8)>>>,
    tx: Tx,
}

pub fn create(xid: u32, rect: PhysRect, tx: Tx) -> Result<Rc<dyn Host>, String> {
    let (ready_tx, ready_rx) = mpsc::channel();
    let events = tx.clone();
    thread::Builder::new()
        .name("island-gtk".into())
        .spawn(move || match build(xid, rect, events) {
            Ok(view) => {
                VIEW.with(|v| *v.borrow_mut() = Some(view));
                let _ = ready_tx.send(Ok(()));
                gtk::main();
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
            }
        })
        .map_err(|e| e.to_string())?;
    ready_rx
        .recv()
        .map_err(|_| "the island thread died while starting".to_string())??;
    let (x, _) = RustConnection::connect(None).map_err(|e| format!("X connection: {e}"))?;
    let host = LinuxHost {
        xid,
        x,
        keycodes: RefCell::new(None),
        tx,
    };
    host.clear_background();
    Ok(Rc::new(host))
}

fn build(xid: u32, rect: PhysRect, tx: Tx) -> Result<WebView, String> {
    // The island is always an X11 client (of XWayland on a Wayland session).
    gtk::gdk::set_allowed_backends("x11");
    gtk::init().map_err(|e| format!("gtk init: {e}"))?;
    let ipc = tx.clone();
    WebViewBuilder::new()
        .with_bounds(to_wry(rect))
        .with_incognito(true)
        .with_custom_protocol(origin::SCHEME.into(), move |_id, request| {
            assets::response(page::serve(&request.uri().to_string()))
        })
        .with_navigation_handler(|url| page::allow(&url))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_ipc_handler(move |request| {
            let at = Instant::now();
            let from = request.uri().to_string();
            let _ = ipc.unbounded_send(Ev::Page {
                from,
                body: request.into_body(),
                at,
            });
        })
        .with_url(origin::start_url(page::KIND, page::START))
        .build_as_child(&Parent(xid))
        .map_err(|e| format!("web view: {e}"))
}

impl LinuxHost {
    /// The island's container window: the GPUI window's only child.
    fn island_xid(&self) -> Option<u32> {
        let tree = self.x.query_tree(self.xid).ok()?.reply().ok()?;
        tree.children.last().copied()
    }

    /// No background on the island's X window. wry creates it with a black one, and the X
    /// server paints that on every map, before WebKit draws: a black island for tens of
    /// milliseconds on each thaw. With none, the server leaves the pixels below as they were,
    /// which is the snapshot GPUI keeps drawing there.
    fn clear_background(&self) {
        if fault::active(Fault::BlackBackground) {
            return;
        }
        if let Some(island) = self.island_xid() {
            let aux = ChangeWindowAttributesAux::new().background_pixmap(x11rb::NONE);
            if let Ok(c) = self.x.change_window_attributes(island, &aux) {
                let _ = c.check();
            }
        }
    }

    fn set_focus(&self, window: u32) {
        if let Ok(c) = self
            .x
            .set_input_focus(InputFocus::PARENT, window, x11rb::CURRENT_TIME)
        {
            let _ = c.check();
        }
    }

    fn keycode(&self, ch: char) -> Option<u8> {
        let mut cache = self.keycodes.borrow_mut();
        if cache.is_none() {
            let setup = self.x.setup();
            let (min, max) = (setup.min_keycode, setup.max_keycode);
            let map = self
                .x
                .get_keyboard_mapping(min, max - min + 1)
                .ok()?
                .reply()
                .ok()?;
            let per = map.keysyms_per_keycode.max(1) as usize;
            let list = map
                .keysyms
                .chunks(per)
                .enumerate()
                .filter_map(|(i, syms)| syms.first().map(|&s| (s, min + i as u8)))
                .collect();
            *cache = Some(list);
        }
        cache
            .as_ref()?
            .iter()
            .find(|(sym, _)| *sym == ch as u32)
            .map(|&(_, code)| code)
    }
}

impl Host for LinuxHost {
    fn set_bounds(&self, rect: PhysRect) {
        with_view(move |v| {
            let _ = v.set_bounds(to_wry(rect));
        });
    }

    fn set_visible(&self, visible: bool) {
        if visible {
            // GTK may have set one again while hidden.
            self.clear_background();
        }
        on_gtk_sync(move |v| {
            let _ = v.set_visible(visible);
        });
    }

    fn focus_island(&self, _: &mut gpui::Window, _: &mut gpui::App) {
        on_gtk_sync(|v| {
            let _ = v.focus();
        });
        if let Some(island) = self.island_xid() {
            self.set_focus(island);
        }
    }

    fn focus_window(&self, _: &mut gpui::Window, _: &mut gpui::App) {
        self.set_focus(self.xid);
    }

    fn post(&self, script: String) {
        with_view(move |v| {
            let _ = v.evaluate_script(&script);
        });
    }

    fn snapshot(&self, requested: Instant, by_service: bool) {
        let tx = self.tx.clone();
        with_view(move |v| {
            v.webview().snapshot(
                SnapshotRegion::Visible,
                SnapshotOptions::NONE,
                None::<&gtk::gio::Cancellable>,
                move |res| {
                    let got = Instant::now();
                    let result = res
                        .map_err(|e| e.to_string())
                        .and_then(|surface| to_bgra(surface, requested, got));
                    let _ = tx.unbounded_send(Ev::Snap {
                        requested,
                        by_service,
                        result,
                    });
                },
            );
        });
    }

    fn point_at_island(&self) {
        let root = self.x.setup().roots[0].root;
        let Ok(Ok(at)) = self
            .x
            .translate_coordinates(self.xid, root, 0, 0)
            .map(|c| c.reply())
        else {
            return;
        };
        // The field: 8 px from the island's top-left corner, below the top bar.
        let (x, y) = (
            at.dst_x + 60,
            at.dst_y + s1_freeze::TOP_BAR_HEIGHT as i16 + 20,
        );
        // 6 = MotionNotify; absolute on the root window.
        let _ = self
            .x
            .xtest_fake_input(6, 0, x11rb::CURRENT_TIME, root, x, y, 0);
        let _ = self.x.sync();
    }

    fn capturer(&self) -> Result<Box<dyn Capturer>, String> {
        let (x, _) = RustConnection::connect(None).map_err(|e| format!("X connection: {e}"))?;
        Ok(Box::new(XCapture { x, xid: self.xid }))
    }

    fn type_key(&self, ch: char) -> Result<(), String> {
        let code = self
            .keycode(ch)
            .ok_or_else(|| format!("no keycode for {ch:?}"))?;
        let root = self.x.setup().roots[0].root;
        for kind in [2u8, 3u8] {
            // 2 = KeyPress, 3 = KeyRelease.
            self.x
                .xtest_fake_input(kind, code, x11rb::CURRENT_TIME, root, 0, 0, 0)
                .map_err(|e| e.to_string())?;
        }
        self.x.sync().map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// A cairo ARGB32 surface (premultiplied, native-endian words: BGRA bytes here) to tight BGRA
/// rows. The page is opaque, so premultiplication changes nothing.
fn to_bgra(surface: cairo::Surface, requested: Instant, got: Instant) -> Result<Snap, String> {
    let t0 = Instant::now();
    let image =
        cairo::ImageSurface::try_from(surface).map_err(|_| "not an image surface".to_string())?;
    image.flush();
    let (w, h, stride) = (
        image.width() as usize,
        image.height() as usize,
        image.stride() as usize,
    );
    if image.format() != cairo::Format::ARgb32 && image.format() != cairo::Format::Rgb24 {
        return Err(format!("surface format {:?}", image.format()));
    }
    let mut out = Vec::with_capacity(w * h * 4);
    image
        .with_data(|data| {
            for y in 0..h {
                out.extend_from_slice(&data[y * stride..y * stride + w * 4]);
            }
        })
        .map_err(|e| e.to_string())?;
    for p in out.as_chunks_mut::<4>().0 {
        p[3] = 255;
    }
    Ok(Snap {
        w: w as u32,
        h: h as u32,
        bgra: out,
        engine_ms: (got - requested).as_secs_f64() * 1e3,
        convert_ms: t0.elapsed().as_secs_f64() * 1e3,
    })
}

/// X `GetImage` of the GPUI window (children included, as the X server composes them).
struct XCapture {
    x: RustConnection,
    xid: u32,
}

impl Capturer for XCapture {
    fn capture(&mut self) -> Result<Capture, String> {
        let geo = self
            .x
            .get_geometry(self.xid)
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?;
        let img = self
            .x
            .get_image(
                ImageFormat::Z_PIXMAP,
                self.xid,
                0,
                0,
                geo.width,
                geo.height,
                !0,
            )
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| e.to_string())?;
        let (w, h) = (geo.width as u32, geo.height as u32);
        if img.data.len() < (w * h * 4) as usize {
            return Err(format!(
                "depth {} image of {} bytes for {w}x{h}",
                img.depth,
                img.data.len()
            ));
        }
        Ok(Capture {
            w,
            h,
            bgra: img.data,
        })
    }
}
