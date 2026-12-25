//! Linux: the WebKitGTK island of UI-S1.4 (an X11 child window of the GPUI window, on its own
//! GTK thread) and the X side of the handover.
//!
//! Keyboard focus is X input focus here. GPUI's window and the island's window are two X
//! windows of two clients, and the X server sends a key to the focus window, or, when the
//! pointer is inside a descendant of the focus window, to that descendant. Three things
//! follow, and each was needed to pass the focus test:
//! - "The island has the keyboard" is `XSetInputFocus` on the web view's own X window, and
//!   "the native content has it" is `XSetInputFocus` on GPUI's window. Nothing does either on
//!   its own: a click in the island does not move X focus (wry and GTK leave that to a window
//!   manager, and the island is not a window manager's client).
//! - GTK must be told. wry wraps the island's X window as a foreign GDK window, and GDK does
//!   not track focus for those, so GTK never thinks its window is active and WebKit never
//!   tells the page it has focus (`document.hasFocus()` stays false). The host hands GTK a
//!   focus-change event itself, as an XEmbed plug would.
//! - While the native content has the keyboard, the island's windows must not ask for key
//!   events: with the pointer over the island they would get the native content's keys (the
//!   island is a descendant of GPUI's window).
//!
//! Test keys are XTEST events from `xdotool`, so they take the X server's own route.

use std::{cell::Cell, process::Command};

use gpui::{App, AsyncApp, Bounds, Pixels, Window, WindowHandle};
use gtk::{
    gdk, glib,
    glib::translate::{ToGlibPtr as _, ToGlibPtrMut as _},
    prelude::*,
};
use s1_focus::{
    args::Args,
    assets,
    mutate::{self, Mutation},
    test_run::{Caps, Over},
};
use s1_island_linux::{
    backend::{BackendSetting, Session, decide},
    geometry::{PhysRect, to_physical},
    host::{HostAction, HostEvent as Engine, IslandHost, IslandSpec},
};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11_dl::xlib;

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
        island.host.with_view(|view| {
            let web = wry::WebViewExtUnix::webview(view);
            // Until the island is given the keyboard it must not take keys.
            want_keys(&web, false);
            // A click in the island gives it the keyboard; the page then says so
            // (`focus.changed`), and the handover follows.
            web.connect_button_press_event(|web, _| {
                take_keyboard(web);
                glib::Propagation::Proceed
            });
        });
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

    /// The keyboard to the island; GPUI's own focus is cleared so no native stop shows a
    /// focus ring.
    pub fn keyboard_in(&self, window: &mut Window, cx: &mut App) {
        window.blur(cx);
        self.host
            .with_view(|view| take_keyboard(&wry::WebViewExtUnix::webview(view)));
    }

    /// The island took the keyboard itself (a click in it; the press handler did the X side).
    pub fn took_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.blur(cx);
    }

    /// The keyboard back to GPUI's window.
    pub fn keyboard_out(&self, _window: &mut Window, _cx: &mut App) {
        let parent = self.parent_xid;
        self.host.with_view(move |view| {
            let web = wry::WebViewExtUnix::webview(view);
            gtk_focus(&web, false);
            want_keys(&web, false);
            set_input_focus(parent.into());
        });
    }

    /// Takes X input focus for GPUI's window and reports whether the server gave it. Only
    /// the focus test calls this.
    pub fn check_keyboard(&self, _window: &mut Window, _cx: &mut App) {
        let parent = self.parent_xid;
        let events = self.events.clone();
        self.host.with_view(move |view| {
            want_keys(&wry::WebViewExtUnix::webview(view), false);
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

/// The X window that gets input focus for the island: the web view's own. Not the outer
/// window wry made for the island: that one is a foreign GDK window with no widget behind
/// it, and GTK drops a key event that arrives on it, which is where the X server sends keys
/// whenever the pointer is outside the island (measured: the key reached neither side).
fn island_xid(web: &impl IsA<gtk::Widget>) -> Option<xlib::Window> {
    let window = web.window()?;
    Some(window.downcast::<gdkx11::X11Window>().ok()?.xid())
}

/// The keyboard to the island: its windows take key events again, X input focus goes to its
/// window, GTK focus to the web view, and GTK is told its window is active.
fn take_keyboard(web: &impl IsA<gtk::Widget>) {
    want_keys(web, true);
    if let Some(xid) = island_xid(web) {
        set_input_focus(xid);
    }
    web.grab_focus();
    gtk_focus(web, true);
}

/// Tells GTK that the island's window gained or lost the keyboard, with the focus-change
/// event X would have sent a window GDK tracks. GTK passes it on to the web view, and WebKit
/// to the page (`focus` and `blur` on `window`, `document.hasFocus()`).
fn gtk_focus(web: &impl IsA<gtk::Widget>, has: bool) {
    let Some(top) = web.toplevel() else { return };
    let Some(window) = top.window() else { return };
    let mut event = gdk::Event::new(gdk::EventType::FocusChange);
    // SAFETY: a fresh GdkEvent of the focus-change type, so `focus_change` is its live
    // variant. The window reference is handed to the event, which releases it when freed.
    unsafe {
        let raw: *mut gdk::ffi::GdkEvent = event.to_glib_none_mut().0;
        (*raw).focus_change.window = window.to_glib_full();
        (*raw).focus_change.send_event = 1;
        (*raw).focus_change.in_ = i16::from(has);
    }
    top.event(&event);
}

/// Whether the island's X windows ask for key events. Off while the native content has the
/// keyboard, so a key pressed with the pointer over the island still reaches GPUI's window.
fn want_keys(web: &impl IsA<gtk::Widget>, on: bool) {
    let on = on || mutate::on(Mutation::IslandKeepsKeys);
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

    /// Moves the pointer there. No click.
    pub fn pointer(&self, over: Over) {
        run_xdotool(self.move_to(over));
    }

    /// Moves the pointer there and clicks the left button.
    pub fn click(&self, over: Over) {
        let mut args = self.move_to(over);
        args.extend(["click".into(), "1".into()]);
        run_xdotool(args);
    }

    /// Window coordinates at scale 1: an empty part of the island, an empty part of the
    /// native top bar, the middle of the first native stop.
    fn move_to(&self, over: Over) -> Vec<String> {
        let (x, y) = match over {
            Over::Island => (450, 300),
            Over::NativeBar => (700, 20),
            Over::NativeStop => (68, 20),
        };
        vec![
            "mousemove".into(),
            "--window".into(),
            self.xid.to_string(),
            x.to_string(),
            y.to_string(),
        ]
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
