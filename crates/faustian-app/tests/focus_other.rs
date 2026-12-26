//! The focus handover where an island is a child window of the GPUI window (Windows, Linux):
//! what `tests/focus.rs` cannot show, because there (macOS) GPUI's own focus is the web
//! view's first responder. Here the window has to take GPUI's focus off a top-bar stop by
//! hand when an island gets the keyboard, and on Windows it asks the island host to move the
//! OS focus into the web view and back. Each of these is said as a `focus_host` event.
//!
//! The driver's window never has the OS focus, so these tests show what the window asks
//! for, not that the keys then reach the page: that is the island host's own try
//! (`fa-island-host-smoke --focus`, in a window that does have the focus) and a person at a
//! keyboard.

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
/// real, so the page's own report of it is sent as the page sends it. The window takes GPUI's
/// focus off the stop (`focus_host`, `blur`) and the keyboard stays with the page: left on
/// the stop, the next tick took the stop for clicked and handed the keyboard back to it.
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
            Some("blur")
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

/// Windows, where the web view is a window of its own: when the handover gives an island the
/// keyboard the window asks the host to move it into the web view (`focus_host`, `focus`,
/// with the island), and when a stop of the top bar takes it back the host is asked to give
/// it to the GPUI window first (`unfocus`).
#[cfg(windows)]
#[test]
fn on_windows_the_host_moves_the_keyboard_into_an_island_and_back_out() {
    driven(|d| {
        // The chat page got the keyboard when it was ready.
        d.start_chat()?;
        let before = host_calls(d, 0)?;
        assert!(
            before.contains(&("focus".to_string(), "chat".to_string())),
            "{before:?}"
        );
        // F6, from whichever page has the keyboard, until a stop of the top bar has it.
        let start = d.last_seq()?;
        to_the_top_bar(d, "chat", start)?;
        let calls = host_calls(d, start)?;
        assert!(
            calls.contains(&("focus".to_string(), "shell".to_string())),
            "the shell page took the keyboard on the way: {calls:?}"
        );
        assert_eq!(
            calls.last(),
            Some(&("unfocus".to_string(), String::new())),
            "{calls:?}"
        );
        Ok(())
    });
}
