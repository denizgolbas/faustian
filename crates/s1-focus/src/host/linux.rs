//! Linux: the WebKitGTK island of UI-S1.4 (an X11 child window of the GPUI window, on its own
//! GTK thread) and the X side of the handover.
//!
//! Keyboard focus is X input focus here. GPUI's window and the island's window are two X
//! windows of two clients, and the X server sends a key to the focus window, or, when the
//! pointer is inside a descendant of the focus window, to that descendant. So "the island has
//! the keyboard" is `XSetInputFocus` on the island's own window plus GTK focus on the web view,
//! and "the native content has the keyboard" is `XSetInputFocus` on GPUI's window plus the
//! island's windows no longer asking for key events: with the pointer over the island they
//! would get the native content's keys otherwise (the island is a descendant of GPUI's window).
//!
//! Test keys are XTEST events from `xdotool`, so they take the X server's own route.

use std::{cell::Cell, process::Command};

use gtk::{gdk, glib::object::Cast as _, glib::translate::ToGlibPtr as _, prelude::*};
use s1_focus::{
    assets,
    test_run::{Caps, Over},
};
use s1_island_linux::{
    geometry::PhysRect,
    host::{HostAction, HostEvent as Engine, IslandHost, IslandSpec},
};
use x11_dl::xlib;

use gpui::{App, AsyncApp, Bounds, Pixels, Window, WindowHandle};
use s1_focus::{
    args::Args,
    mutate::{self, Mutation},
};
use s1_island_linux::{
    backend::{BackendSetting, Session, decide},
    geometry::to_physical,
};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::app::{Events, FocusView, HostEvent, emit};

/// GPUI on X11 only: the island is an X child, also on a Wayland session (through XWayland).
pub fn application(_args: &Args) -> gpui::Application {
    let session = Session::from_env(|name| std::env::var(name).ok());
    match decide(BackendSetting::X11, session) {
        Ok(decision) => emit(
            "backend",
            serde_json::json!({ "backend": decision.backend.as_str(), "via_xwayland": decision.via_xwayland }),
        ),
        Err(e) => {
            eprintln!("faustian-focus: {e}");
            std::process::exit(3);
        }
    }
    gpui_platform::linux(gpui::WindowingModes::X11)
}

pub type Slot = PhysRect;

/// The island's slot in physical pixels.
pub fn rect(bounds: Bounds<Pixels>, scale: f32) -> PhysRect {
    to_physical(
        bounds.origin.x.into(),
        bounds.origin.y.into(),
        bounds.size.width.into(),
        bounds.size.height.into(),
        scale,
    )
}

/// Waits for the first frame to create the island (`FocusView::place`), then hands out the
/// test's driver.
pub async fn start(
    _args: &Args,
    window: WindowHandle<FocusView>,
    _events: Events,
    cx: &mut AsyncApp,
) -> Result<Driver, String> {
    let xid = window
        .update(cx, |_, window, _| xid_of(window))
        .map_err(|e| e.to_string())??;
    Ok(Driver::new(xid))
}

fn xid_of(window: &Window) -> Result<u32, String> {
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Xcb(h)) => Ok(h.window.get()),
        other => Err(format!("not an X11 window: {other:?}")),
    }
}

/// What this host can do and observe (`s1_focus::test_run::Caps`): it has an X server of its
/// own, so it moves the pointer; the page reports focus; no key reaches the host while the web
/// view has the keyboard, so reserved chords come back from the page.
pub fn caps(_args: &Args) -> Caps {
    Caps {
        pointer: true,
        page_has: true,
        hook: false,
    }
}

pub struct Island {
    host: IslandHost,
    parent_xid: u32,
    last: Cell<Option<PhysRect>>,
    events: Events,
}

impl Island {
    pub fn create_in(window: &Window, rect: PhysRect, events: Events) -> Result<Self, String> {
        let island = Self::create(xid_of(window)?, rect, events)?;
        emit(
            "island_create",
            serde_json::json!({ "xid": island.parent_xid }),
        );
        Ok(island)
    }

    fn create(parent_xid: u32, rect: PhysRect, events: Events) -> Result<Self, String> {
        let spec = IslandSpec {
            kind: assets::KIND,
            start: assets::START,
            serve: assets::serve,
            allow: |url| assets::allow(url, s1_bridge::origin::Platform::Linux),
        };
        let to_app = events.clone();
        let host = IslandHost::spawn(parent_xid, rect, spec, move |event| {
            let _ = to_app.unbounded_send(match event {
                Engine::Message { from, body } => HostEvent::Message { from, raw: body },
                Engine::NavigationDenied(url) => HostEvent::NavigationDenied(url),
                Engine::NewWindowDenied(url) => HostEvent::NewWindowDenied(url),
            });
            Vec::<HostAction>::new()
        })?;
        let island = Self {
            host,
            parent_xid,
            last: Cell::new(Some(rect)),
            events,
        };
        // Until the island is given the keyboard it must not take keys.
        island.host.with_view(|view| want_keys(view, false));
        Ok(island)
    }

    pub fn place(&self, rect: PhysRect) {
        if self.last.replace(Some(rect)) != Some(rect) {
            self.host.set_bounds(rect);
        }
    }

    pub fn post(&self, script: String) {
        self.host.post(script);
    }

    /// X input focus to the island's window, GTK focus to the web view; GPUI's own focus is
    /// cleared so no native stop shows a focus ring.
    pub fn keyboard_in(&self, window: &mut Window, cx: &mut App) {
        window.blur(cx);
        self.host.with_view(|view| {
            want_keys(view, true);
            let web = wry::WebViewExtUnix::webview(view);
            if let Some(xid) = island_xid(&web) {
                set_input_focus(xid);
            }
            web.grab_focus();
        });
    }

    /// The island took the keyboard itself (a click in it).
    pub fn took_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.blur(cx);
        self.host.with_view(|view| want_keys(view, true));
    }

    /// X input focus back to GPUI's window.
    pub fn keyboard_out(&self, _window: &mut Window, _cx: &mut App) {
        let parent = self.parent_xid;
        self.host.with_view(move |view| {
            want_keys(view, false);
            set_input_focus(parent.into());
        });
    }

    /// Takes X input focus for GPUI's window and reports whether the server gave it.
    pub fn check_keyboard(&self, _window: &mut Window, _cx: &mut App) {
        let parent = self.parent_xid;
        let events = self.events.clone();
        self.host.with_view(move |view| {
            want_keys(view, false);
            set_input_focus(parent.into());
            let focus = input_focus();
            let _ = events.unbounded_send(HostEvent::Keyboard {
                ok: focus == Some(parent.into()),
                detail: format!(
                    "X input focus {:#x} after XSetInputFocus on the window {parent:#x}",
                    focus.unwrap_or(0)
                ),
            });
        });
    }

    pub fn close(self) -> bool {
        self.host.close()
    }
}

/// The X window wry made for the island: the GTK window the web view sits in.
fn island_xid(web: &impl IsA<gtk::Widget>) -> Option<xlib::Window> {
    let window = web.toplevel()?.window()?;
    Some(window.downcast::<gdkx11::X11Window>().ok()?.xid())
}

/// Whether the island's X windows ask for key events. Off while the native content has the
/// keyboard, so a key pressed with the pointer over the island still reaches GPUI's window.
fn want_keys(view: &wry::WebView, on: bool) {
    let on = on || mutate::on(Mutation::IslandKeepsKeys);
    let web = wry::WebViewExtUnix::webview(view);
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

fn with_display<T>(f: impl FnOnce(&xlib::Xlib, *mut xlib::Display) -> T) -> Option<T> {
    let display = gdk::Display::default()?
        .downcast::<gdkx11::X11Display>()
        .ok()?;
    let xlib = xlib::Xlib::open().ok()?;
    // SAFETY: the pointer is the live Xlib display of GDK's default display, used on the GTK
    // thread that owns it.
    let raw = unsafe { gdkx11::ffi::gdk_x11_display_get_xdisplay(display.to_glib_none().0) };
    // An X error would end the process (GDK's handler); a window that just went away must not.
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

/// The test's hands: real key presses and pointer moves through the X server.
pub struct Driver {
    xid: u32,
}

impl Driver {
    pub fn new(xid: u32) -> Self {
        Self { xid }
    }

    /// Presses and releases `chord` with XTEST (`xdotool key`).
    pub fn press(&self, chord: &str) {
        let Some(keys) = xdotool_key(chord) else {
            emit(
                "driver_error",
                serde_json::json!({ "msg": format!("no X key for {chord}") }),
            );
            return;
        };
        run_xdotool(vec!["key".into(), keys]);
    }

    /// Moves the pointer over the island's middle or over the native top bar. No click.
    pub fn pointer(&self, over: Over) {
        let (x, y) = match over {
            Over::Island => (450, 300),
            Over::NativeBar => (700, 20),
        };
        run_xdotool(vec![
            "mousemove".into(),
            "--window".into(),
            self.xid.to_string(),
            x.to_string(),
            y.to_string(),
        ]);
    }

    /// Nothing to do: X delivers frames to a mapped window.
    pub fn pump(&self) {}
}

fn run_xdotool(args: Vec<String>) {
    // Off the UI thread: the X server answers while GPUI goes on.
    std::thread::spawn(move || {
        let ok = Command::new("xdotool")
            .args(&args)
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            emit(
                "driver_error",
                serde_json::json!({ "msg": format!("xdotool {args:?} failed") }),
            );
        }
    });
}

/// `ctrl-shift-p` → `ctrl+shift+p`, with X keysym names for the named keys.
fn xdotool_key(chord: &str) -> Option<String> {
    let chord = s1_focus::chord::Chord::parse(chord).ok()?;
    let key = match chord.key.as_str() {
        "tab" => "Tab".to_string(),
        "enter" => "Return".into(),
        "escape" => "Escape".into(),
        "space" => "space".into(),
        "backspace" => "BackSpace".into(),
        "delete" => "Delete".into(),
        "up" => "Up".into(),
        "down" => "Down".into(),
        "left" => "Left".into(),
        "right" => "Right".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "Prior".into(),
        "pagedown" => "Next".into(),
        k if k.len() > 1 => k.to_uppercase(), // f6 → F6
        k if k.chars().all(|c| c.is_ascii_alphanumeric()) => k.into(),
        _ => return None,
    };
    let mut out = String::new();
    for (on, name) in [
        (chord.ctrl, "ctrl"),
        (chord.alt, "alt"),
        (chord.shift, "shift"),
        (chord.cmd, "super"),
    ] {
        if on {
            out.push_str(name);
            out.push('+');
        }
    }
    out.push_str(&key);
    Some(out)
}
