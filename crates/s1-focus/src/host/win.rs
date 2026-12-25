//! Windows: a WebView2 island as a child window of the GPUI window (as in UI-S1.3), and the
//! Win32 side of the handover.
//!
//! Keyboard focus is the focus window of the GUI thread. GPUI's window and WebView2's are
//! different windows (WebView2's lives in the browser process), so "the island has the
//! keyboard" is `ICoreWebView2Controller::MoveFocus` (wry's `focus`) and "the native content
//! has the keyboard" is `SetFocus` on GPUI's window (wry's `focus_parent`).
//!
//! Test keys are `SendInput` events, so they take the system's own route to whichever window
//! has the keyboard. That needs this window to be the foreground window, which is checked.

use std::{cell::Cell, num::NonZeroIsize, path::PathBuf, rc::Rc};

use gpui::{App, AsyncApp, Bounds, Pixels, Window, WindowHandle};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle as RawHandle,
};
use s1_bridge::{
    assets as bridge_assets,
    origin::{self, Platform, SCHEME},
};
use s1_focus::{
    BAR_HEIGHT,
    args::Args,
    assets,
    chord::Chord,
    test_run::{Caps, Over},
};
use serde_json::json;
use windows_sys::Win32::{
    Foundation::HWND,
    System::Threading::{AttachThreadInput, GetCurrentThreadId},
    UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_BACK,
            VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_HOME, VK_LEFT, VK_LWIN,
            VK_MENU, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
        },
        WindowsAndMessaging::{
            BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
        },
    },
};
use wry::{
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

use crate::app::{Events, FocusView, HostEvent, emit};

/// What this host can do and observe (`s1_focus::test_run::Caps`). The pointer is not moved:
/// Windows sends keys to the focus window wherever the pointer is. Reserved chords come back
/// from the page (WebView2's `AcceleratorKeyPressed` hook is not wired up here).
pub fn caps(_args: &Args) -> Caps {
    Caps {
        pointer: false,
        page_has: true,
        hook: false,
    }
}

pub fn application(_args: &Args) -> gpui::Application {
    gpui_platform::application()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn physical(x: f32, y: f32, w: f32, h: f32, scale: f32) -> PhysRect {
    let (left, top) = ((x * scale).round() as i32, (y * scale).round() as i32);
    PhysRect {
        x: left,
        y: top,
        w: (((x + w) * scale).round() as i32 - left).max(1),
        h: (((y + h) * scale).round() as i32 - top).max(1),
    }
}

pub type Slot = PhysRect;

/// The island's slot in physical pixels.
pub fn rect(bounds: Bounds<Pixels>, scale: f32) -> PhysRect {
    physical(
        bounds.origin.x.into(),
        bounds.origin.y.into(),
        bounds.size.width.into(),
        bounds.size.height.into(),
        scale,
    )
}

fn to_wry(rect: PhysRect) -> Rect {
    Rect {
        position: PhysicalPosition::new(rect.x, rect.y).into(),
        size: PhysicalSize::new(rect.w as u32, rect.h as u32).into(),
    }
}

/// The GPUI window's HWND, as wry wants it.
struct Parent(NonZeroIsize);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<RawHandle<'_>, HandleError> {
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: the HWND belongs to the GPUI window this island lives in; the island is
        // dropped before that window closes (`app::finish`).
        Ok(unsafe { RawHandle::borrow_raw(raw) })
    }
}

pub struct Island {
    webview: Rc<WebView>,
    parent: NonZeroIsize,
    last: Cell<Option<PhysRect>>,
    data_dir: PathBuf,
    events: Events,
}

impl Island {
    /// wry pumps the message loop until WebView2 is up, so this must not run while GPUI's
    /// app state is borrowed: [`start`] calls it between window updates.
    fn create(parent: NonZeroIsize, rect: PhysRect, events: Events) -> Result<Self, String> {
        // WebView2 needs a writable user-data folder; the default is next to the exe.
        let data_dir =
            std::env::temp_dir().join(format!("faustian-s1-focus-{}", std::process::id()));
        let mut context = WebContext::new(Some(data_dir.clone()));
        let (on_message, on_navigation, on_window) =
            (events.clone(), events.clone(), events.clone());
        let webview = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(to_wry(rect))
            .with_incognito(true)
            // Creating an island must not move keyboard focus.
            .with_focused(false)
            // Serve faustian-island://focus/ as https://faustian-island.focus/ (s1_bridge::origin).
            .with_https_scheme(true)
            // Ctrl+F, Ctrl+P, Ctrl+R, F5, zoom and the like are the browser's own keys in
            // WebView2; an island has no use for them and they would take keys the page or
            // the app should get.
            .with_browser_accelerator_keys(false)
            .with_custom_protocol(SCHEME.into(), move |_id, request| {
                bridge_assets::response(assets::serve(&request.uri().to_string()))
            })
            .with_url(origin::start_url(assets::KIND, assets::START))
            .with_ipc_handler(move |request| {
                let from = request.uri().to_string();
                let _ = on_message.unbounded_send(HostEvent::Message {
                    from,
                    raw: request.into_body(),
                });
            })
            .with_navigation_handler(move |url| {
                let allowed = assets::allow(&url, Platform::Win);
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
            .build_as_child(&Parent(parent))
            .map_err(|e| format!("WebView2 island could not be created: {e}"))?;
        Ok(Self {
            webview: Rc::new(webview),
            parent,
            last: Cell::new(Some(rect)),
            data_dir,
            events,
        })
    }

    pub fn place(&self, rect: PhysRect) {
        if self.last.replace(Some(rect)) != Some(rect)
            && let Err(e) = self.webview.set_bounds(to_wry(rect))
        {
            emit("island_error", json!({ "msg": format!("set_bounds: {e}") }));
        }
    }

    pub fn post(&self, script: String) {
        if let Err(e) = self.webview.evaluate_script(&script) {
            emit(
                "island_error",
                json!({ "msg": format!("evaluate_script: {e}") }),
            );
        }
    }

    /// `MoveFocus(PROGRAMMATIC)` on the WebView2 controller; GPUI's own focus is cleared.
    pub fn keyboard_in(&self, window: &mut Window, cx: &mut App) {
        window.blur(cx);
        if let Err(e) = self.webview.focus() {
            emit("island_error", json!({ "msg": format!("MoveFocus: {e}") }));
        }
    }

    /// The island took the keyboard itself (a click in it).
    pub fn took_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.blur(cx);
    }

    /// `SetFocus` on GPUI's window.
    pub fn keyboard_out(&self, _window: &mut Window, _cx: &mut App) {
        if let Err(e) = self.webview.focus_parent() {
            emit("island_error", json!({ "msg": format!("SetFocus: {e}") }));
        }
    }

    /// Makes GPUI's window the foreground window with the keyboard and reports whether
    /// Windows agreed. `SendInput` keys go to the foreground window.
    pub fn check_keyboard(&self, _window: &mut Window, _cx: &mut App) {
        let hwnd = self.parent.get() as HWND;
        // SAFETY: plain Win32 calls on this thread with this window's live handle. Attaching
        // to the foreground thread's input is the documented way past the foreground lock.
        let foreground = unsafe {
            let before = GetForegroundWindow();
            if before != hwnd {
                let other = GetWindowThreadProcessId(before, std::ptr::null_mut());
                let this = GetCurrentThreadId();
                let attached =
                    other != 0 && other != this && AttachThreadInput(this, other, 1) != 0;
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
                if attached {
                    AttachThreadInput(this, other, 0);
                }
            }
            GetForegroundWindow()
        };
        let _ = self.webview.focus_parent();
        let _ = self.events.unbounded_send(HostEvent::Keyboard {
            ok: foreground == hwnd,
            detail: format!(
                "foreground window {:#x}, this window {:#x}",
                foreground as usize, hwnd as usize
            ),
        });
    }

    pub fn close(self) -> bool {
        true
    }
}

impl Drop for Island {
    fn drop(&mut self) {
        // Best effort: the browser processes may still hold files for a moment.
        let _ = std::fs::remove_dir_all(&self.data_dir);
    }
}

/// Creates the island outside any window update, then hands out the test's driver.
pub async fn start(
    _args: &Args,
    window: WindowHandle<FocusView>,
    events: Events,
    cx: &mut AsyncApp,
) -> Result<Driver, String> {
    let (parent, first) = window
        .update(cx, |_, window, _| {
            let handle = HasWindowHandle::window_handle(window).map_err(|e| e.to_string())?;
            let RawWindowHandle::Win32(win32) = handle.as_raw() else {
                return Err("not a Win32 window".to_string());
            };
            let viewport = window.viewport_size();
            let height = f32::from(viewport.height) - 2.0 * BAR_HEIGHT;
            let first = physical(
                0.0,
                BAR_HEIGHT,
                viewport.width.into(),
                height,
                window.scale_factor(),
            );
            Ok((win32.hwnd, first))
        })
        .map_err(|e| e.to_string())??;
    let island = Island::create(parent, first, events)?;
    emit(
        "island_create",
        json!({ "hwnd": format!("{:#x}", parent.get()) }),
    );
    window
        .update(cx, |view, _, cx| {
            view.island = Some(island);
            cx.notify();
        })
        .map_err(|e| e.to_string())?;
    Ok(Driver { window: parent })
}

/// The test's hands: real key presses through `SendInput`.
pub struct Driver {
    window: NonZeroIsize,
}

impl Driver {
    /// Presses the chord's modifiers, the key, and releases them in reverse.
    pub fn press(&self, chord: &str) {
        let Some(keys) = virtual_keys(chord) else {
            return emit(
                "driver_error",
                json!({ "msg": format!("no virtual key for {chord}") }),
            );
        };
        // Never type into another application: the keys go to the foreground window.
        // SAFETY: a plain query.
        let foreground = unsafe { GetForegroundWindow() };
        if foreground != self.window.get() as HWND {
            return emit(
                "driver_error",
                json!({ "msg": format!(
                    "{chord} not pressed: foreground window {:#x} is not this window {:#x}",
                    foreground as usize,
                    self.window.get()
                ) }),
            );
        }
        let down = keys.iter().map(|vk| key_input(*vk, false));
        let up = keys.iter().rev().map(|vk| key_input(*vk, true));
        let inputs: Vec<INPUT> = down.chain(up).collect();
        // SAFETY: `inputs` is a live array of `inputs.len()` INPUT structures of that size.
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        if sent as usize != inputs.len() {
            emit(
                "driver_error",
                json!({ "msg": format!("{chord}: SendInput took {sent} of {} events", inputs.len()) }),
            );
        }
    }

    pub fn pointer(&self, _over: Over) {}

    pub fn click(&self, _over: Over) {}

    /// Nothing to do: a visible window gets its frames.
    pub fn pump(&self) {}
}

fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// The chord as virtual-key codes: modifiers first, the key last.
fn virtual_keys(chord: &str) -> Option<Vec<u16>> {
    let chord = Chord::parse(chord).ok()?;
    let key = match chord.key.as_str() {
        "tab" => VK_TAB,
        "enter" => VK_RETURN,
        "escape" => VK_ESCAPE,
        "space" => VK_SPACE,
        "backspace" => VK_BACK,
        "delete" => VK_DELETE,
        "up" => VK_UP,
        "down" => VK_DOWN,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" => VK_PRIOR,
        "pagedown" => VK_NEXT,
        k if k.len() > 1 => VK_F1 + k[1..].parse::<u16>().ok()? - 1,
        // Letters and digits are their own uppercase ASCII codes.
        k => {
            let c = k.chars().next()?;
            if !c.is_ascii_alphanumeric() {
                return None;
            }
            c.to_ascii_uppercase() as u16
        }
    };
    let mut keys = Vec::new();
    for (on, vk) in [
        (chord.ctrl, VK_CONTROL),
        (chord.alt, VK_MENU),
        (chord.shift, VK_SHIFT),
        (chord.cmd, VK_LWIN),
    ] {
        if on {
            keys.push(vk);
        }
    }
    keys.push(key);
    Some(keys)
}
