//! macOS: a WKWebView island handed to GPUI as a `NativeView` (as in UI-S1.2), and the AppKit
//! side of the handover.
//!
//! Keyboard focus is the window's first responder, and GPUI 0.3.0 already ties that to its
//! own focus: focusing the `NativeView`'s `FocusHandle` makes the web view first responder,
//! focusing any other handle takes it back. So the handover only moves GPUI focus here.
//!
//! Reserved chords: GPUI offers a key to its own bindings before the focused native view when
//! the binding's action was passed to `NativeView::reserve_action`. [`reserve`] binds every
//! reserved chord of the key table to one such action, so the app gets those keys first and
//! the page never sees them. (Without it a ⌘ or ⌃ chord goes to the web view as a key
//! equivalent and comes back to GPUI only if the page leaves it; a WKWebView takes key
//! equivalents only in the key window, so that path cannot be run in `--hidden` mode.)
//!
//! Test keys are `NSEvent`s made in this process and handed to the window the way
//! `-[NSApplication sendEvent:]` hands a real one to the key window: a key with ⌘ or ⌃ first
//! as a key equivalent (`performKeyEquivalent:`), then `sendEvent:`. They do not come from
//! the HID system, and in `--hidden` mode the window is not the key window of an active app;
//! nothing here presses a key anywhere else on the machine.

use std::{ptr::NonNull, rc::Rc};

use gpui::{App, AsyncApp, Focusable as _, NativeView, Window, WindowHandle};
use objc2::{
    class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_core_foundation::CGPoint;
use objc2_foundation::NSString;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use s1_bridge::{
    assets as bridge_assets,
    origin::{self, Platform, SCHEME},
};
use s1_focus::{
    args::Args,
    assets,
    chord::Chord,
    test_run::{Caps, Over},
};
use serde_json::json;
use wry::{NewWindowResponse, WebView, WebViewBuilder, WebViewExtMacOS};

use crate::app::{Events, FocusView, HostEvent, emit};

/// What this host can do and observe (`s1_focus::test_run::Caps`). The pointer is never moved
/// on a desk machine. WebKit tells a page it has focus (`document.hasFocus()`, so
/// `focus.changed.has`) only in the key window, and a hidden window is never key, so `--hidden`
/// cannot check `has`. Reserved chords are taken by GPUI before the web view ([`reserve`]).
pub fn caps(args: &Args) -> Caps {
    Caps {
        pointer: false,
        page_has: !args.hidden,
        hook: true,
    }
}

pub fn application(args: &Args) -> gpui::Application {
    let app = gpui_platform::application();
    if args.hidden {
        // Accessory policy before launch finishes: no Dock icon, never activated (UI-S1.1).
        app.with_windowing(gpui::WindowingRequest::Headless)
    } else {
        app
    }
}

gpui::actions!(
    focus_spike,
    [
        /// A chord the key table reserves. Every reserved chord is bound to this one action;
        /// the window's key handler reads the keystroke itself.
        ReservedChord
    ]
);

/// Binds the key table's reserved chords so GPUI takes them before the web view.
fn reserve(view: &NativeView, chords: &[String], cx: &mut App) {
    let bindings: Vec<gpui::KeyBinding> = chords
        .iter()
        .map(|chord| {
            // `KeyBinding::new` wants a 'static str; the table is read once per process.
            let keystroke: &'static str = Box::leak(chord.clone().into_boxed_str());
            gpui::KeyBinding::new(keystroke, ReservedChord, None)
        })
        .collect();
    cx.bind_keys(bindings);
    view.reserve_action::<ReservedChord>();
}

pub struct Island {
    /// Keeps wry's delegates and scheme handler alive.
    webview: Rc<WebView>,
    pub view: NativeView,
    events: Events,
    hidden: bool,
}

impl Island {
    fn create(
        hidden: bool,
        reserved: &[String],
        events: Events,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Self, String> {
        let (on_message, on_navigation, on_window) =
            (events.clone(), events.clone(), events.clone());
        let webview = WebViewBuilder::new()
            // Never focused at creation: wry activates the whole app for a focused web view.
            .with_focused(false)
            .with_visible(true)
            .with_incognito(true)
            .with_devtools(false)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                bridge_assets::response(assets::serve(&request.uri().to_string()))
            })
            .with_navigation_handler(move |url| {
                let allowed = assets::allow(&url, Platform::Mac);
                if !allowed {
                    let _ = on_navigation.unbounded_send(HostEvent::NavigationDenied(url));
                }
                allowed
            })
            .with_new_window_req_handler(move |url, _| {
                let _ = on_window.unbounded_send(HostEvent::NewWindowDenied(url));
                NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let from = request.uri().to_string();
                let _ = on_message.unbounded_send(HostEvent::Message {
                    from,
                    raw: request.into_body(),
                });
            })
            .with_url(origin::start_url(assets::KIND, assets::START))
            .build_as_child(&*window)
            .map_err(|e| format!("WKWebView island could not be created: {e}"))?;
        let wk = webview.webview();
        // wry put the view inside GPUI's own NSView; NativeView wants one outside any
        // hierarchy, and places it in a container beneath GPUI's view.
        wk.removeFromSuperview();
        let ptr = NonNull::new(Retained::as_ptr(&wk).cast_mut().cast()).ok_or("null WKWebView")?;
        // SAFETY: `ptr` is a live NSView (wry's web view holds it), just removed from its
        // superview, and this runs on the main thread inside a window update.
        let view = unsafe { NativeView::new(ptr, window, cx) }.map_err(|e| e.to_string())?;
        reserve(&view, reserved, cx);
        Ok(Self {
            webview: Rc::new(webview),
            view,
            events,
            hidden,
        })
    }

    pub fn post(&self, script: String) {
        if let Err(e) = self.webview.evaluate_script(&script) {
            emit(
                "island_error",
                json!({ "msg": format!("evaluate_script: {e}") }),
            );
        }
    }

    /// GPUI makes the web view first responder when its handle is focused.
    pub fn keyboard_in(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.view.focus_handle(cx), cx);
    }

    /// A click in the web view: GPUI has focused the view's handle itself.
    pub fn took_keyboard(&self, _window: &mut Window, _cx: &mut App) {}

    /// Nothing to do: focusing the native stop takes first responder back.
    pub fn keyboard_out(&self, _window: &mut Window, _cx: &mut App) {}

    /// Says how keys reach this window. A hidden window is never the key window (asking with
    /// `makeKeyWindow` changes nothing for a window that is not on screen; tried), and the
    /// test's keys are handed to it directly.
    pub fn check_keyboard(&self, window: &mut Window, _cx: &mut App) {
        let key = ns_window(window).is_some_and(|w| {
            // SAFETY: a live NSWindow on the main thread.
            unsafe { msg_send![&*w, isKeyWindow] }
        });
        let _ = self.events.unbounded_send(HostEvent::Keyboard {
            ok: true,
            detail: format!(
                "{}key window: {key}; test keys are NSEvents handed to the window, not HID events",
                if self.hidden { "hidden window, " } else { "" }
            ),
        });
    }

    pub fn close(self) -> bool {
        true
    }
}

fn ns_view(window: &Window) -> Option<Retained<AnyObject>> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: the handle's view is GPUI's live NSView; retaining it keeps it alive.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<AnyObject>()) }
}

fn ns_window(window: &Window) -> Option<Retained<AnyObject>> {
    let view = ns_view(window)?;
    // SAFETY: main thread; `window` of a live view, retained if not nil.
    unsafe {
        let window: *mut AnyObject = msg_send![&*view, window];
        Retained::retain(window)
    }
}

/// Creates the island inside a window update, then hands out the test's driver.
pub async fn start(
    args: &Args,
    window: WindowHandle<FocusView>,
    events: Events,
    cx: &mut AsyncApp,
) -> Result<Driver, String> {
    let hidden = args.hidden;
    window
        .update(cx, |view, window, cx| {
            let reserved = view.reserved();
            let island = Island::create(hidden, &reserved, events, window, cx)?;
            emit("island_create", json!({ "hidden": hidden }));
            view.island = Some(island);
            cx.notify();
            let view = ns_view(window).ok_or("no AppKit view")?;
            Ok(Driver { view, hidden })
        })
        .map_err(|e| e.to_string())?
}

/// The test's hands on macOS: synthesized key events for this window only.
pub struct Driver {
    /// GPUI's NSView.
    view: Retained<AnyObject>,
    hidden: bool,
}

const SHIFT: usize = 1 << 17;
const CONTROL: usize = 1 << 18;
const OPTION: usize = 1 << 19;
const COMMAND: usize = 1 << 20;
const FUNCTION: usize = 1 << 23;
const KEY_DOWN: usize = 10;
const KEY_UP: usize = 11;

impl Driver {
    /// Key down and key up for `chord`, handed to the window. Call outside any GPUI update:
    /// the window handles the event before this returns.
    pub fn press(&self, chord: &str) {
        let Some(key) = mac_key(chord) else {
            return emit(
                "driver_error",
                json!({ "msg": format!("no macOS key for {chord}") }),
            );
        };
        // SAFETY: main thread; every receiver is nil-checked or a live retained object, and
        // the argument types are those of the AppKit selectors.
        unsafe {
            let window: *mut AnyObject = msg_send![&*self.view, window];
            if window.is_null() {
                return emit("driver_error", json!({ "msg": "the view has no window" }));
            }
            let number: isize = msg_send![window, windowNumber];
            let info: *mut AnyObject = msg_send![class!(NSProcessInfo), processInfo];
            let now: f64 = msg_send![info, systemUptime];
            let characters = NSString::from_str(&key.characters);
            let unmodified = NSString::from_str(&key.unmodified);
            let event = |kind: usize| -> *mut AnyObject {
                msg_send![
                    class!(NSEvent),
                    keyEventWithType: kind,
                    location: CGPoint::new(0.0, 0.0),
                    modifierFlags: key.flags,
                    timestamp: now,
                    windowNumber: number,
                    context: std::ptr::null_mut::<AnyObject>(),
                    characters: &*characters,
                    charactersIgnoringModifiers: &*unmodified,
                    isARepeat: Bool::NO,
                    keyCode: key.code,
                ]
            };
            let down = event(KEY_DOWN);
            // As -[NSApplication sendEvent:] does for the key window.
            let taken: Bool = if key.flags & (COMMAND | CONTROL) != 0 {
                msg_send![window, performKeyEquivalent: down]
            } else {
                Bool::NO
            };
            if !taken.as_bool() {
                let _: () = msg_send![window, sendEvent: down];
            }
            let _: () = msg_send![window, sendEvent: event(KEY_UP)];
        }
    }

    pub fn pointer(&self, _over: Over) {}

    pub fn click(&self, _over: Over) {}

    /// A hidden window gets no display-link frames, so GPUI would never draw, place the web
    /// view or move first responder. Ask the layer to display, as AppKit does (UI-S1.2).
    pub fn pump(&self) {
        if !self.hidden {
            return;
        }
        // SAFETY: main thread; the layer is nil-checked.
        unsafe {
            let layer: *mut AnyObject = msg_send![&*self.view, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setNeedsDisplay];
                let _: () = msg_send![layer, displayIfNeeded];
            }
        }
    }
}

struct MacKey {
    code: u16,
    flags: usize,
    characters: String,
    unmodified: String,
}

/// The chord as a US-layout key code, modifier flags and the characters AppKit would report.
fn mac_key(chord: &str) -> Option<MacKey> {
    let chord = Chord::parse(chord).ok()?;
    let mut flags = 0;
    for (on, flag) in [
        (chord.shift, SHIFT),
        (chord.ctrl, CONTROL),
        (chord.alt, OPTION),
        (chord.cmd, COMMAND),
    ] {
        if on {
            flags |= flag;
        }
    }
    let function = |code: u16, c: u32| Some((code, char::from_u32(c)?.to_string(), true));
    let (code, unmodified, is_function) = match chord.key.as_str() {
        "tab" if chord.shift => (48, "\u{19}".to_string(), false),
        "tab" => (48, "\t".into(), false),
        "enter" => (36, "\r".into(), false),
        "escape" => (53, "\u{1b}".into(), false),
        "space" => (49, " ".into(), false),
        "backspace" => (51, "\u{7f}".into(), false),
        "delete" => function(117, 0xF728)?,
        "up" => function(126, 0xF700)?,
        "down" => function(125, 0xF701)?,
        "left" => function(123, 0xF702)?,
        "right" => function(124, 0xF703)?,
        "home" => function(115, 0xF729)?,
        "end" => function(119, 0xF72B)?,
        "pageup" => function(116, 0xF72C)?,
        "pagedown" => function(121, 0xF72D)?,
        k if k.len() > 1 => {
            let n: u32 = k[1..].parse().ok()?;
            const F: [u16; 12] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111];
            function(*F.get(n as usize - 1)?, 0xF704 + n - 1)?
        }
        k => {
            const ANSI: &str = "asdfhgzxcv\u{0}bqweryt123465=97-80]ou[ip\u{0}lj'k;\\,/nm.";
            let c = k.chars().next()?;
            (
                ANSI.chars().position(|a| a == c)? as u16,
                k.to_string(),
                false,
            )
        }
    };
    if is_function {
        flags |= FUNCTION;
    }
    // With Control, AppKit reports the control character for a letter.
    let characters = match unmodified.chars().next() {
        Some(c) if chord.ctrl && c.is_ascii_lowercase() => {
            char::from(c as u8 - b'a' + 1).to_string()
        }
        _ => unmodified.clone(),
    };
    Some(MacKey {
        code,
        flags,
        characters,
        unmodified,
    })
}
