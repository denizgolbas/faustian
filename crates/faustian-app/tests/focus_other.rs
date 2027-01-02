//! The focus handover where an island is a child window of the GPUI window (Windows, Linux):
//! what `tests/focus.rs` cannot show, because there (macOS) GPUI's own focus is the web
//! view's first responder. Here the window has to take GPUI's focus off a top-bar stop by
//! hand when an island gets the keyboard; for a click in the island it says so as a
//! `focus_host` event.
//!
//! The driver's window never has the OS focus, so this shows what the window does with its
//! own focus, not where the keys go.

#![cfg(not(target_os = "macos"))]

mod common;
#[allow(dead_code)]
#[path = "keys/driven.rs"]
mod driven;

use driven::{Driven, WAIT_MS, driven, press};
use serde_json::{Value, json};

/// The app's events after `after` with `name`: their data, in order.
fn events(d: &Driven, name: &str, after: u64) -> Result<Vec<Value>, String> {
    Ok(d.call("events", json!({}))?
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["seq"].as_u64().unwrap_or(0) > after && e["name"] == name)
        .map(|e| e["data"].clone())
        .collect())
}

/// The host calls the window made for the keyboard after `after`: each call's name and, for
/// one that names it, the island.
fn host_calls(d: &Driven, after: u64) -> Result<Vec<(String, String)>, String> {
    let word = |e: &Value, k: &str| e[k].as_str().unwrap_or_default().to_string();
    Ok(events(d, "focus_host", after)?
        .iter()
        .map(|e| (word(e, "call"), word(e, "island")))
        .collect())
}

/// The keyboard's owners after event `after` and before event `until`, in order.
fn owners_between(d: &Driven, after: u64, until: u64) -> Result<Vec<String>, String> {
    Ok(d.call("events", json!({}))?
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| {
            let seq = e["seq"].as_u64().unwrap_or(0);
            seq > after && seq < until && e["name"] == "focus"
        })
        .filter_map(|e| e["data"]["owner"].as_str().map(str::to_string))
        .collect())
}

/// The next owner of the keyboard after `after`, with its event's sequence number.
fn next_owner(d: &Driven, after: u64) -> Result<(String, u64), String> {
    let e = d
        .call(
            "wait_for",
            json!({"cond": {"event": "focus", "after": after}, "timeout_ms": WAIT_MS}),
        )
        .map_err(|e| format!("waiting for the keyboard to move: {e}"))?;
    let owner = e["event"]["data"]["owner"].as_str().unwrap_or_default();
    let seq = e["event"]["seq"]
        .as_u64()
        .ok_or("a focus event with no seq")?;
    Ok((owner.to_string(), seq))
}

fn on_a_page(owner: &str) -> bool {
    owner == "chat" || owner.starts_with("shell")
}

/// F6, from whichever page has the keyboard, until a stop of the top bar has it: that
/// stop, and its focus event's sequence number. `owner` has the keyboard now.
fn to_the_top_bar(d: &Driven, owner: &str, after: u64) -> Result<(String, u64), String> {
    let (mut owner, mut after) = (owner.to_string(), after);
    for _ in 0..8 {
        if !on_a_page(&owner) {
            return Ok((owner, after));
        }
        let island = if owner == "chat" { "chat" } else { "shell" };
        d.call(
            "island.eval",
            json!({"island": island, "js": press("F6", "F6", "")}),
        )?;
        (owner, after) = next_owner(d, after)?;
    }
    Err(format!("F6 did not reach the top bar: {owner}"))
}

/// A click in the shell page while a top-bar stop has the focus. The driver cannot click for
/// real, so the page's own report of it is sent as the page sends it. The window moves GPUI's
/// focus off the stop to its root (`focus_host`, `root`) and the keyboard stays with the page:
/// left on the stop, the next tick took the stop for clicked and handed the keyboard back to
/// it.
#[test]
fn a_click_in_an_island_takes_gpuis_focus_off_the_stop_and_keeps_the_keyboard() {
    driven(|d| {
        // A stop of the top bar has the focus: from the chat's composer, F6 until it does.
        let chat = d.start_chat()?;
        let (stop, after) = to_the_top_bar(d, "chat", chat)?;
        assert!(!on_a_page(&stop), "{stop}");
        d.shell(
            "window.ipc.postMessage(JSON.stringify({v: 1, t: 'focus.changed', \
             b: {has: true, editable: false, part: 'inbox'}})); return true;",
        )?;
        let (owner, _) = next_owner(d, after)?;
        assert_eq!(owner, "shell:inbox", "the page did not get the keyboard");
        d.event("focus_host", after)?;
        assert_eq!(
            host_calls(d, after)?.last().map(|c| c.0.as_str()),
            Some("root")
        );
        // Many ticks later (the accounts are read again in between) a key on the page: up to
        // that key, the keyboard has not gone back to a stop.
        d.call("window.activated", json!({}))?;
        d.event("accounts_read", after)?;
        let key = d.last_seq()?;
        assert_eq!(
            owners_between(d, after, key + 1)?,
            std::slice::from_ref(&owner),
            "the keyboard went back to a stop"
        );
        // And the page's key is the page's: F6 there moves the keyboard on.
        d.shell(&press("F6", "F6", ""))?;
        let (next, moved) = next_owner(d, key)?;
        assert_ne!(next, owner);
        assert_eq!(owners_between(d, after, moved)?, [owner]);
        Ok(())
    });
}

/// A chord GPUI gets while a page has the keyboard reaches the window's key context and key
/// handler: GPUI's focus is at the window's root then, not nowhere. With none, GPUI gave the
/// key to its own root view alone, and the menu's Ctrl+N and Ctrl+\ and the panes' Alt+Shift+→
/// did nothing (the driver's chords, as the window gets them from GPUI).
#[test]
fn a_chord_while_a_page_has_the_keyboard_reaches_the_window() {
    driven(|d| {
        d.start_chat()?;
        // A chord of the key table no menu has: the window's key handler reads it.
        let after = d.last_seq()?;
        d.key("alt-shift-right")?;
        let ran = d.call(
            "wait_for",
            json!({"cond": {"event": "action", "after": after}, "timeout_ms": WAIT_MS}),
        )?;
        assert_eq!(ran["event"]["data"]["id"], "pane.focusNext", "{ran}");
        // A menu item's chord: its action runs, and the new agent's dialog opens.
        let after = d.last_seq()?;
        d.key("ctrl-n")?;
        d.event("new_agent_dialog", after)?;
        Ok(())
    });
}

/// Tab from the window's own stops into a page and back out, both ways and round the ring's
/// end (UI-S1.7 in the app: [`driven::tab_round`]).
#[test]
fn tab_goes_from_the_top_bar_into_a_page_and_back_out_both_ways() {
    driven(driven::tab_round);
}

/// F6 and ⇧F6 with the window split: each pane in the layout's order
/// ([`driven::f6_through_panes`]).
#[test]
fn f6_goes_to_each_pane_left_to_right_and_back() {
    driven(driven::f6_through_panes);
}

/// Hint mode, timed by the app ([`driven::hint_mode`]).
#[test]
fn holding_the_command_key_alone_shows_each_targets_key() {
    driven(driven::hint_mode);
}

/// v2's keys with Ctrl, from the key table's layers ([`driven::v2_keys`]).
#[test]
fn v2_keys_reach_the_app_as_the_key_tables_actions() {
    driven(driven::v2_keys);
}

/// The data root's keymap.json, read and read again ([`driven::keymap_json_is_read_and_read_again`]).
#[test]
fn keymap_json_is_read_when_the_window_opens_and_again_when_it_changes() {
    driven::keymap_json_is_read_and_read_again();
}

/// Keys typed through the OS (`SendInput`): they go to whatever has the OS focus, as a user's.
#[cfg(windows)]
mod os_keys {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
        KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY,
    };

    fn input(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        }
    }

    fn send(inputs: &[INPUT]) -> Result<(), String> {
        // SAFETY: a slice of initialised INPUTs and their size; SendInput reads them only.
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err(format!("SendInput took {sent} of {} inputs", inputs.len()))
        }
    }

    /// A key pressed and let go.
    pub fn key(vk: VIRTUAL_KEY) -> Result<(), String> {
        let none = KEYBD_EVENT_FLAGS(0);
        send(&[input(vk, 0, none), input(vk, 0, KEYEVENTF_KEYUP)])
    }

    /// A key pressed and let go with Shift held.
    pub fn shift(vk: VIRTUAL_KEY) -> Result<(), String> {
        use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;
        let none = KEYBD_EVENT_FLAGS(0);
        send(&[
            input(VK_SHIFT, 0, none),
            input(vk, 0, none),
            input(vk, 0, KEYEVENTF_KEYUP),
            input(VK_SHIFT, 0, KEYEVENTF_KEYUP),
        ])
    }

    /// Each letter of `text` typed as a key of its own.
    pub fn text(text: &str) -> Result<(), String> {
        for unit in text.encode_utf16() {
            send(&[
                input(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE),
                input(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ])?;
        }
        Ok(())
    }
}

/// Keys typed through the X server (XTest): they go where its input focus is, as a user's.
/// Under Xvfb no window manager makes a window the active one, so [`activate`] does what one
/// does on a click: it gives the app's window the input focus.
#[cfg(target_os = "linux")]
mod os_keys {
    use x11rb::{
        connection::Connection as _,
        protocol::{
            xproto::{AtomEnum, ConnectionExt as _, InputFocus, MapState, Window},
            xtest::ConnectionExt as _,
        },
        rust_connection::RustConnection,
        wrapper::ConnectionExt as _,
    };

    pub const TAB: u32 = 0xff09;
    pub const RETURN: u32 = 0xff0d;
    const SHIFT_L: u32 = 0xffe1;

    fn x() -> Result<RustConnection, String> {
        RustConnection::connect(None)
            .map(|(x, _)| x)
            .map_err(|e| format!("X connection: {e}"))
    }

    fn err(e: impl std::fmt::Display) -> String {
        e.to_string()
    }

    /// The app's window: the shown top-level window with a process id (GPUI sets
    /// `_NET_WM_PID`). The test runs alone on its X server.
    fn app_window(x: &RustConnection) -> Result<(Window, i16, i16, u16, u16), String> {
        let root = x.setup().roots[0].root;
        let pid = x
            .intern_atom(false, b"_NET_WM_PID")
            .map_err(err)?
            .reply()
            .map_err(err)?
            .atom;
        let mut found = Vec::new();
        for w in x
            .query_tree(root)
            .map_err(err)?
            .reply()
            .map_err(err)?
            .children
        {
            let shown = x
                .get_window_attributes(w)
                .map_err(err)?
                .reply()
                .is_ok_and(|a| a.map_state == MapState::VIEWABLE);
            let has_pid = x
                .get_property(false, w, pid, AtomEnum::CARDINAL, 0, 1)
                .map_err(err)?
                .reply()
                .is_ok_and(|p| p.value_len == 1);
            if shown && has_pid {
                let g = x.get_geometry(w).map_err(err)?.reply().map_err(err)?;
                found.push((w, g.x, g.y, g.width, g.height));
            }
        }
        match found.as_slice() {
            [one] => Ok(*one),
            _ => Err(format!("not one app window on the X server: {found:?}")),
        }
    }

    /// The pointer leaves the app's window, then the window gets the X input focus. A key
    /// goes to the window with the focus, or to a window inside it under the pointer; and a
    /// page under the pointer as the window gets the focus is told it has it too. So the
    /// pointer is away first: keys reach a page only if the page has the focus.
    pub fn activate() -> Result<(), String> {
        let x = x()?;
        let (w, wx, wy, ww, wh) = app_window(&x)?;
        let screen = &x.setup().roots[0];
        let (sx, sy) = (
            screen.width_in_pixels as i16 - 1,
            screen.height_in_pixels as i16 - 1,
        );
        let (px, py) = if sx < wx + ww as i16 || sy < wy + wh as i16 {
            if wx < 1 && wy < 1 {
                return Err(format!("the app's window covers the screen ({ww}x{wh})"));
            }
            (0, 0)
        } else {
            (sx, sy)
        };
        // 6 = MotionNotify, absolute on the root window.
        x.xtest_fake_input(6, 0, x11rb::CURRENT_TIME, screen.root, px, py, 0)
            .map_err(err)?;
        x.sync().map_err(err)?;
        x.set_input_focus(InputFocus::PARENT, w, x11rb::CURRENT_TIME)
            .map_err(err)?
            .check()
            .map_err(err)?;
        x.sync().map_err(err)
    }

    /// The keycode a keysym is on, in the X server's keyboard map (unshifted).
    fn keycode(x: &RustConnection, sym: u32) -> Result<u8, String> {
        let setup = x.setup();
        let (min, max) = (setup.min_keycode, setup.max_keycode);
        let map = x
            .get_keyboard_mapping(min, max - min + 1)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        let per = usize::from(map.keysyms_per_keycode.max(1));
        map.keysyms
            .chunks(per)
            .position(|syms| syms.first() == Some(&sym))
            .map(|i| min + i as u8)
            .ok_or_else(|| format!("no keycode for keysym {sym:#x}"))
    }

    fn press(x: &RustConnection, code: u8) -> Result<(), String> {
        let root = x.setup().roots[0].root;
        // 2 = KeyPress, 3 = KeyRelease.
        for kind in [2u8, 3u8] {
            x.xtest_fake_input(kind, code, x11rb::CURRENT_TIME, root, 0, 0, 0)
                .map_err(err)?;
        }
        x.sync().map_err(err)
    }

    /// A key pressed and let go, by its keysym.
    pub fn key(sym: u32) -> Result<(), String> {
        let x = x()?;
        press(&x, keycode(&x, sym)?)
    }

    /// A key pressed and let go with Shift held, by its keysym.
    pub fn shift(sym: u32) -> Result<(), String> {
        let x = x()?;
        let (shift, code) = (keycode(&x, SHIFT_L)?, keycode(&x, sym)?);
        let root = x.setup().roots[0].root;
        // 2 = KeyPress, 3 = KeyRelease.
        for (kind, key) in [(2u8, shift), (2, code), (3, code), (3, shift)] {
            x.xtest_fake_input(kind, key, x11rb::CURRENT_TIME, root, 0, 0, 0)
                .map_err(err)?;
        }
        x.sync().map_err(err)
    }

    /// Each letter of `text` typed as a key of its own: lower-case Latin letters and the
    /// space, the keys Xvfb's keyboard map has unshifted (a Latin-1 keysym is its letter).
    pub fn text(text: &str) -> Result<(), String> {
        let x = x()?;
        for ch in text.chars() {
            press(&x, keycode(&x, ch as u32)?)?;
        }
        Ok(())
    }
}

/// Keys typed through the OS, in the active window, reach the page the keyboard went to: Tab
/// from the title into the list's first stop (the new agent button), Enter there opens the
/// dialog, and the letters typed then are in its box. The window's own events say where the
/// keyboard is; the keys themselves go where the OS focus is, so this fails if the web view
/// does not get it (`OsFocus`, UI-S1.7).
///
/// Only on a CI runner that allows the window to come to the front (`CI=true`,
/// `FAUSTIAN_TEST_MAY_ACTIVATE=1`: faustian-app.yml's Windows and Linux jobs); elsewhere it
/// says so and does nothing, and the app refuses `window.activate`. On Linux the letters are
/// Latin ones only: Xvfb's keyboard map has no Turkish letter on a key.
#[test]
fn keys_typed_through_the_os_reach_the_page_tab_went_to_in_the_active_window() {
    #[cfg(windows)]
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN as RETURN, VK_TAB as TAB};
    #[cfg(windows)]
    const TYPED: &str = "selam ğü";
    #[cfg(target_os = "linux")]
    use os_keys::{RETURN, TAB};
    #[cfg(target_os = "linux")]
    const TYPED: &str = "selam yeni";
    let ci = std::env::var("CI").is_ok_and(|v| v == "true");
    let allowed = std::env::var("FAUSTIAN_TEST_MAY_ACTIVATE").is_ok_and(|v| v == "1");
    if !(ci && allowed) {
        eprintln!(
            "not run: only on a CI runner that allows the window to come to the front \
             (CI=true, FAUSTIAN_TEST_MAY_ACTIVATE=1)"
        );
        return;
    }
    driven(|d| {
        d.event("ready", 0)?;
        // The shell page has named its parts, the list among them: Tab before that enters the
        // page as a whole ("shell"), not its list (seen on Linux, where the run is quick).
        let mut seen = 0;
        loop {
            let e = d.call(
                "wait_for",
                json!({"cond": {"event": "page_focus", "after": seen}, "timeout_ms": WAIT_MS}),
            )?;
            seen = e["event"]["seq"]
                .as_u64()
                .ok_or("a page_focus event with no seq")?;
            let parts = &e["event"]["data"]["said"]["parts"];
            if parts
                .as_array()
                .is_some_and(|p| p.iter().any(|x| x == "inbox"))
            {
                break;
            }
        }
        let t = d.last_seq()?;
        d.call("window.activate", json!({}))?;
        // No window manager under Xvfb: the test gives the window the input focus as one does.
        #[cfg(target_os = "linux")]
        os_keys::activate()?;
        // The window says it became the active one (it reads the accounts again).
        d.event("accounts_read", t)?;
        // The keyboard is the title's: where the window starts, which no focus event says
        // (only a change is one), or a click gives it. A click on the title that has it
        // changes nothing, and no event would say so either.
        let owners = events(d, "focus", 0)?;
        let now = owners.last().map_or(Some("title"), |e| e["owner"].as_str());
        let mut t = if now == Some("title") {
            d.last_seq()?
        } else {
            let t = d.last_seq()?;
            d.call("click", json!({"test_id": "app.label.title"}))?;
            d.owner(t, "title")
                .map_err(|e| format!("{e}; the keyboard's owners so far: {owners:?}"))?
        };
        let mut bar = Vec::new();
        let page = loop {
            if bar.len() > 8 {
                return Err(format!(
                    "Tab typed through the OS did not reach a page: {bar:?}"
                ));
            }
            os_keys::key(TAB)?;
            let (owner, seq) = driven::next_owner(d, t)?;
            t = seq;
            if driven::on_a_page(&owner) {
                break owner;
            }
            bar.push(owner);
        };
        let said = |what: &str| {
            format!(
                "{what}; os_focus {:?}; the pages said {:?}",
                events(d, "os_focus", 0).unwrap_or_default(),
                events(d, "page_focus", 0).unwrap_or_default()
            )
        };
        assert_eq!(page, "shell:inbox", "{}", said(&format!("after {bar:?}")));
        // The page has the keyboard and the OS focus: its first stop is focused in a document
        // that has the focus.
        let in_page = || {
            d.call(
                "island.wait_for",
                json!({"island": "shell", "selector": "body", "timeout_ms": WAIT_MS,
                       "until": "return document.hasFocus() && document.activeElement.matches('.fa-new') || null;"}),
            )
            .map_err(|e| said(&format!("the list's first stop without the OS focus: {e}")))
        };
        in_page()?;
        // Back out with a real Shift+Tab on the list's first stop: the gear has the keyboard,
        // and the page has lost the OS focus with it (keys typed now are the window's).
        os_keys::shift(TAB)?;
        let (back, seq) = driven::next_owner(d, t)?;
        assert_eq!(back, "settings", "{}", said("Shift+Tab out of the list"));
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": WAIT_MS,
                   "until": "return document.hasFocus() ? null : true;"}),
        )
        .map_err(|e| said(&format!("the page kept the OS focus out of it: {e}")))?;
        // And in again with a real Tab.
        os_keys::key(TAB)?;
        let (again, seq) = driven::next_owner(d, seq)?;
        assert_eq!(again, "shell:inbox", "{}", said("Tab back into the list"));
        t = seq;
        in_page()?;
        os_keys::key(RETURN)?;
        d.event("new_agent_dialog", t)?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal textarea.txt", "timeout_ms": WAIT_MS,
                   "until": "return document.activeElement === document.querySelector('.na-modal textarea.txt') || null;"}),
        )?;
        os_keys::text(TYPED)?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal textarea.txt", "timeout_ms": WAIT_MS,
                   "until": format!("return document.querySelector('.na-modal textarea.txt').value === {} || null;", json!(TYPED))}),
        )
        .map_err(|e| {
            let typed = d.shell("return document.querySelector('.na-modal textarea.txt').value;");
            format!("the letters typed did not reach the dialog's box ({typed:?}): {e}")
        })?;
        Ok(())
    });
}
