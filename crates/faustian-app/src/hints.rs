//! Hint mode (00fyzh, UI-1.11; plan/03 §3.5; design/KLAVYE.md "İpucu kipi", screen 04 states
//! "ipucu" and "ipucuYan"): the command key (⌘; Ctrl on Windows and Linux) held alone for
//! [`HOLD`] shows every target's key over it, in the top bar and in the pages; letting it go,
//! another key, a click, a scroll or the window losing the keyboard hides them.
//!
//! The app holds the time, not a page: a page's timers sleep in a hidden window. A hold that
//! starts gives a number ([`Hints::take_start`]); the window sets one timer for [`HOLD`] and
//! hands the number back when it fires ([`Hints::fire`]). Anything that ends the hold first
//! makes that number stale (and the window drops the timer). No GPUI here: the window feeds
//! the key's state (GPUI's modifiers while a top-bar stop has the keyboard, a page's `key.mod`
//! while a page has it) and carries out what comes back.

use std::time::Duration;

use s1_bridge::origin::Platform;
use serde_json::Value;

/// How long the command key is held alone before the hints show.
pub const HOLD: Duration = Duration::from_millis(400);

/// Whether the hints show, and which hold is being timed.
#[derive(Debug, Default)]
pub struct Hints {
    /// The hold being timed, by its number.
    held: Option<u64>,
    /// The last hold's number.
    count: u64,
    /// A hold started that no timer was set for yet.
    start: Option<u64>,
    on: bool,
}

/// What changed for the window to carry out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Show,
    Hide,
}

impl Hints {
    /// The modifiers now: `alone` when the command key is the only one down. A hold starts
    /// when it goes down alone; any other state ends it (and hides the hints).
    pub fn modifiers(&mut self, alone: bool) -> Option<Change> {
        if alone {
            if self.held.is_none() && !self.on {
                self.count += 1;
                self.held = Some(self.count);
                self.start = Some(self.count);
            }
            None
        } else {
            self.end()
        }
    }

    /// A key was pressed (the hold was for a chord, not for the hints), a click or a scroll,
    /// or the window lost the keyboard: the hold ends, the hints hide.
    pub fn end(&mut self) -> Option<Change> {
        self.held = None;
        self.start = None;
        std::mem::take(&mut self.on).then_some(Change::Hide)
    }

    /// The hold that started since last asked, for the window to set its one timer for.
    pub fn take_start(&mut self) -> Option<u64> {
        self.start.take()
    }

    /// A hold is being timed: the window keeps its timer.
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// The timer of hold `n` fired: the hints show if that hold is still going on.
    pub fn fire(&mut self, n: u64) -> Option<Change> {
        if self.held != Some(n) {
            return None;
        }
        self.held = None;
        self.on = true;
        Some(Change::Show)
    }

    pub fn on(&self) -> bool {
        self.on
    }
}

/// A page's `key.mod` body (`{meta, ctrl}`, focus.js) from `island`, while `keyboard` is the
/// island whose page has the keyboard: `Some(true)` the command key is down alone, a hold may
/// start; `Some(false)` it is not (up, or with the other one), any hold ends; `None` ignored.
/// Only the page that has the keyboard starts a hold: another island's page, or anything not
/// an island page (no `keyboard`, a body that does not read), is ignored. Another island's page
/// may end one (a click or a scroll in it while the hints show: focus.js says so before the
/// keyboard moves there).
pub fn page_mod(
    platform: Platform,
    keyboard: Option<&str>,
    island: &str,
    body: Option<&Value>,
) -> Option<bool> {
    let body = body?;
    let meta = body.get("meta")?.as_bool()?;
    let ctrl = body.get("ctrl")?.as_bool()?;
    let (command, other) = match platform {
        Platform::Mac => (meta, ctrl),
        Platform::Win | Platform::Linux => (ctrl, meta),
    };
    let alone = command && !other;
    match keyboard {
        Some(k) if k == island => Some(alone),
        _ if !alone && !meta && !ctrl => Some(false),
        _ => None,
    }
}

/// Whether these modifiers are the command key alone on `platform` (⌘ on macOS, Ctrl on the
/// others).
pub fn command_alone(platform: Platform, control: bool, alt: bool, shift: bool, cmd: bool) -> bool {
    let (command, other) = match platform {
        Platform::Mac => (cmd, control),
        Platform::Win | Platform::Linux => (control, cmd),
    };
    command && !other && !alt && !shift
}

/// A chord of the key table (`alt-cmd-j`, `ctrl-shift-p`, `cmd-k cmd-left`) as a hint and a
/// menu write it: `⌥⌘J` on macOS, `Ctrl+Shift+P` on the others; a sequence's chords with a
/// space between.
pub fn label(platform: Platform, keys: &str) -> String {
    keys.split(' ')
        .map(|chord| chord_label(platform, chord))
        .collect::<Vec<_>>()
        .join(" ")
}

fn chord_label(platform: Platform, chord: &str) -> String {
    // The key is the last part; "-" itself is written "minus" in the table.
    let (mods, key) = match chord.rsplit_once('-') {
        Some((mods, key)) if !key.is_empty() => (mods, key),
        _ => ("", chord),
    };
    let has = |m: &str| mods.split('-').any(|x| x == m);
    let mac = platform == Platform::Mac;
    let key = key_label(mac, key);
    if mac {
        let mut out = String::new();
        for (m, sign) in [("ctrl", "⌃"), ("alt", "⌥"), ("shift", "⇧"), ("cmd", "⌘")] {
            if has(m) {
                out.push_str(sign);
            }
        }
        out + &key
    } else {
        let mut parts: Vec<&str> = Vec::new();
        for (m, name) in [
            ("ctrl", "Ctrl"),
            ("cmd", "Win"),
            ("alt", "Alt"),
            ("shift", "Shift"),
        ] {
            if has(m) {
                parts.push(name);
            }
        }
        parts.push(&key);
        parts.join("+")
    }
}

fn key_label(mac: bool, key: &str) -> String {
    let named = match key {
        "left" => "←",
        "right" => "→",
        "up" => "↑",
        "down" => "↓",
        "enter" if mac => "↵",
        "enter" => "Enter",
        "escape" => "Esc",
        "tab" if mac => "⇥",
        "tab" => "Tab",
        "backspace" if mac => "⌫",
        "backspace" => "Backspace",
        "delete" => "Del",
        "space" => "Space",
        "pageup" => "PgUp",
        "pagedown" => "PgDn",
        "home" => "Home",
        "end" => "End",
        "minus" => "-",
        _ => "",
    };
    if !named.is_empty() {
        named.to_string()
    } else {
        key.to_uppercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hints_show_when_the_holds_timer_fires_and_hide_on_any_other_key() {
        let mut h = Hints::default();
        assert_eq!(h.modifiers(true), None);
        let n = h.take_start().expect("a hold started");
        assert_eq!(h.take_start(), None, "one timer per hold");
        assert!(h.holding());
        // Still held: no new hold, no new timer.
        assert_eq!(h.modifiers(true), None);
        assert_eq!(h.take_start(), None);
        assert_eq!(h.fire(n), Some(Change::Show));
        assert!(h.on() && !h.holding());
        // Still held while they show: nothing more; let go: they hide.
        assert_eq!(h.modifiers(true), None);
        assert_eq!(h.take_start(), None);
        assert_eq!(h.modifiers(false), Some(Change::Hide));
        assert!(!h.on());
        // A chord (⌘K): the key went down before the timer fired; its fire is stale.
        h.modifiers(true);
        let n = h.take_start().unwrap();
        assert_eq!(h.end(), None);
        assert!(!h.holding());
        assert_eq!(h.fire(n), None);
        // ⌘ then ⇧ (⌘⇧P on its way): no longer alone, the hold ends.
        h.modifiers(true);
        let n = h.take_start().unwrap();
        assert_eq!(h.modifiers(false), None);
        assert_eq!(h.fire(n), None);
        // A new hold after an ended one: the old timer's number does not show the hints.
        h.modifiers(true);
        let old = h.take_start().unwrap();
        h.end();
        h.modifiers(true);
        let new = h.take_start().unwrap();
        assert_ne!(old, new);
        assert_eq!(h.fire(old), None);
        assert_eq!(h.fire(new), Some(Change::Show));
        // A key, a click or a scroll while they show hides them.
        assert_eq!(h.end(), Some(Change::Hide));
    }

    #[test]
    fn ctrl_alt_held_never_starts_a_hold_on_windows_and_linux() {
        // AltGr is Ctrl+Alt: as GPUI's modifiers it is never the command key alone.
        for platform in [Platform::Win, Platform::Linux] {
            let mut h = Hints::default();
            let altgr = command_alone(platform, true, true, false, false);
            assert!(!altgr);
            assert_eq!(h.modifiers(altgr), None);
            assert_eq!(h.take_start(), None);
            assert!(!h.holding() && !h.on());
            // Ctrl went down first (AltGr gives Ctrl, then Alt): the hold it started ends with
            // Alt, and its timer's fire is stale.
            h.modifiers(command_alone(platform, true, false, false, false));
            let n = h.take_start().unwrap();
            h.modifiers(command_alone(platform, true, true, false, false));
            assert_eq!(h.fire(n), None);
            assert!(!h.on());
        }
    }

    #[test]
    fn key_mod_counts_from_the_page_with_the_keyboard_only() {
        use serde_json::json;
        let down = json!({"meta": true, "ctrl": false});
        let up = json!({"meta": false, "ctrl": false});
        let mac = Platform::Mac;
        // The page with the keyboard: down alone starts a hold, up ends it.
        assert_eq!(page_mod(mac, Some("chat"), "chat", Some(&down)), Some(true));
        assert_eq!(page_mod(mac, Some("chat"), "chat", Some(&up)), Some(false));
        // Another island's page: its down is ignored, its up ends a hold.
        assert_eq!(page_mod(mac, Some("chat"), "shell", Some(&down)), None);
        assert_eq!(page_mod(mac, Some("chat"), "shell", Some(&up)), Some(false));
        // No page has the keyboard (a top-bar stop has it): GPUI's modifiers count, not pages.
        assert_eq!(page_mod(mac, None, "chat", Some(&down)), None);
        // Not focus.js's body: ignored.
        assert_eq!(page_mod(mac, Some("chat"), "chat", None), None);
        assert_eq!(
            page_mod(
                mac,
                Some("chat"),
                "chat",
                Some(&json!({"key": "meta", "down": true}))
            ),
            None
        );
        assert_eq!(
            page_mod(
                mac,
                Some("chat"),
                "chat",
                Some(&json!({"meta": "yes", "ctrl": false}))
            ),
            None
        );
        // The command key is Ctrl on Windows and Linux; both down is not alone.
        let ctrl = json!({"meta": false, "ctrl": true});
        assert_eq!(
            page_mod(Platform::Win, Some("chat"), "chat", Some(&ctrl)),
            Some(true)
        );
        assert_eq!(
            page_mod(Platform::Win, Some("chat"), "chat", Some(&down)),
            Some(false)
        );
        assert_eq!(
            page_mod(mac, Some("chat"), "chat", Some(&ctrl)),
            Some(false)
        );
        let both = json!({"meta": true, "ctrl": true});
        assert_eq!(
            page_mod(Platform::Linux, Some("chat"), "chat", Some(&both)),
            Some(false)
        );
    }

    #[test]
    fn the_command_key_is_cmd_on_macos_and_ctrl_elsewhere() {
        assert!(command_alone(Platform::Mac, false, false, false, true));
        assert!(!command_alone(Platform::Mac, true, false, false, false));
        assert!(!command_alone(Platform::Mac, false, false, true, true));
        assert!(command_alone(Platform::Linux, true, false, false, false));
        assert!(command_alone(Platform::Win, true, false, false, false));
        assert!(!command_alone(Platform::Win, false, false, false, true));
        assert!(!command_alone(Platform::Linux, true, true, false, false));
    }

    #[test]
    fn a_chord_is_written_as_the_design_writes_it() {
        let mac = |k| label(Platform::Mac, k);
        let win = |k| label(Platform::Win, k);
        assert_eq!(mac("cmd-n"), "⌘N");
        assert_eq!(mac("alt-cmd-j"), "⌥⌘J");
        assert_eq!(mac("shift-cmd-enter"), "⇧⌘↵");
        assert_eq!(mac("ctrl-cmd-1"), "⌃⌘1");
        assert_eq!(mac("cmd-,"), "⌘,");
        assert_eq!(mac("cmd-\\"), "⌘\\");
        assert_eq!(mac("f6"), "F6");
        assert_eq!(mac("cmd-k cmd-left"), "⌘K ⌘←");
        assert_eq!(win("ctrl-shift-p"), "Ctrl+Shift+P");
        assert_eq!(win("ctrl-alt-j"), "Ctrl+Alt+J");
        assert_eq!(win("ctrl-`"), "Ctrl+`");
        assert_eq!(win("alt-shift-left"), "Alt+Shift+←");
    }
}
