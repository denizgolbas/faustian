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

/// Keys typed through the OS, in the active window, reach the page the keyboard went to: Tab
/// from the title into the list's first stop (the new agent button), Enter there opens the
/// dialog, and the letters typed then are in its box. The window's own events say where the
/// keyboard is; the keys themselves go where the OS focus is, so this fails if the web view
/// does not get it (`OsFocus`, UI-S1.7).
///
/// Only on a CI runner that allows the window to come to the front (`CI=true`,
/// `FAUSTIAN_TEST_MAY_ACTIVATE=1`: faustian-app.yml's Windows job); elsewhere it says so and
/// does nothing, and the app refuses `window.activate`.
#[cfg(windows)]
#[test]
fn keys_typed_through_the_os_reach_the_page_tab_went_to_in_the_active_window() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_TAB};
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
        let t = d.last_seq()?;
        d.call("window.activate", json!({}))?;
        // The window says it became the active one (it reads the accounts again).
        d.event("accounts_read", t)?;
        // The window starts with the title's: a click there would change nothing, and no
        // focus event would say so. The title owns the keyboard now, or a click gives it.
        let owners = events(d, "focus", 0)?;
        let now = owners.last().and_then(|e| e["owner"].as_str());
        let mut t = if now == Some("title") {
            d.last_seq()?
        } else {
            let t = d.last_seq()?;
            d.call("click", json!({"test_id": "app.label.title"}))?;
            d.owner(t, "title")?
        };
        let mut bar = Vec::new();
        let page = loop {
            if bar.len() > 8 {
                return Err(format!(
                    "Tab typed through the OS did not reach a page: {bar:?}"
                ));
            }
            os_keys::key(VK_TAB)?;
            let (owner, seq) = driven::next_owner(d, t)?;
            t = seq;
            if driven::on_a_page(&owner) {
                break owner;
            }
            bar.push(owner);
        };
        assert_eq!(page, "shell:inbox", "after {bar:?}");
        // The page has the keyboard and the OS focus: its first stop is focused in a document
        // that has the focus.
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": "body", "timeout_ms": WAIT_MS,
                   "until": "return document.hasFocus() && document.activeElement.matches('.fa-new') || null;"}),
        )
        .map_err(|e| {
            let os = events(d, "os_focus", 0).unwrap_or_default();
            format!("the list's first stop without the OS focus (os_focus {os:?}): {e}")
        })?;
        os_keys::key(VK_RETURN)?;
        d.event("new_agent_dialog", t)?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal textarea.txt", "timeout_ms": WAIT_MS,
                   "until": "return document.activeElement === document.querySelector('.na-modal textarea.txt') || null;"}),
        )?;
        os_keys::text("selam ğü")?;
        d.call(
            "island.wait_for",
            json!({"island": "shell", "selector": ".na-modal textarea.txt", "timeout_ms": WAIT_MS,
                   "until": "return document.querySelector('.na-modal textarea.txt').value === 'selam ğü' || null;"}),
        )
        .map_err(|e| {
            let typed = d.shell("return document.querySelector('.na-modal textarea.txt').value;");
            format!("the letters typed did not reach the dialog's box ({typed:?}): {e}")
        })?;
        Ok(())
    });
}
