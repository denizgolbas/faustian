//! Hint mode (00fyzh, UI-1.11; plan/03 §3.5; design/KLAVYE.md "İpucu kipi", screen 04 state
//! "ipucu"): the command key (⌘; Ctrl on Windows and Linux) held alone for [`HOLD`] shows
//! every target's key over it, in the top bar and in the pages; letting it go, another key or
//! the window losing the keyboard hides them.
//!
//! The app holds the time, not a page: a page's timers sleep in a hidden window. The window's
//! tick asks [`Hints::tick`]; while a hold is being timed it ticks often. No GPUI here: the
//! window feeds the key's state (GPUI's modifiers while a top-bar stop has the keyboard, a
//! page's `key.mod` while a page has it) and carries out what comes back.

use std::time::{Duration, Instant};

use s1_bridge::origin::Platform;

/// How long the command key is held alone before the hints show.
pub const HOLD: Duration = Duration::from_millis(400);

/// Whether the hints show, and since when the command key is held alone.
#[derive(Debug, Default)]
pub struct Hints {
    since: Option<Instant>,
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
    pub fn modifiers(&mut self, alone: bool, now: Instant) -> Option<Change> {
        if alone {
            if self.since.is_none() && !self.on {
                self.since = Some(now);
            }
            None
        } else {
            self.end()
        }
    }

    /// A key was pressed (the hold was for a chord, not for the hints), or the window lost the
    /// keyboard: the hold ends, the hints hide.
    pub fn end(&mut self) -> Option<Change> {
        self.since = None;
        std::mem::take(&mut self.on).then_some(Change::Hide)
    }

    /// From the window's tick: the hints show once the key was held alone for [`HOLD`].
    pub fn tick(&mut self, now: Instant) -> Option<Change> {
        let since = self.since?;
        if now.duration_since(since) < HOLD {
            return None;
        }
        self.since = None;
        self.on = true;
        Some(Change::Show)
    }

    /// A hold is being timed: the window ticks often meanwhile.
    pub fn timing(&self) -> bool {
        self.since.is_some()
    }

    pub fn on(&self) -> bool {
        self.on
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
    fn the_hints_show_after_the_hold_and_hide_on_any_other_key() {
        let t0 = Instant::now();
        let mut h = Hints::default();
        assert_eq!(h.modifiers(true, t0), None);
        assert!(h.timing());
        assert_eq!(h.tick(t0 + HOLD - Duration::from_millis(1)), None);
        assert_eq!(h.tick(t0 + HOLD), Some(Change::Show));
        assert!(h.on() && !h.timing());
        // Still held: nothing more; let go: they hide.
        assert_eq!(h.modifiers(true, t0 + HOLD * 2), None);
        assert_eq!(h.tick(t0 + HOLD * 3), None);
        assert_eq!(h.modifiers(false, t0 + HOLD * 3), Some(Change::Hide));
        assert!(!h.on());
        // A chord (⌘K): the key went down before the hold was over; the hints never show.
        h.modifiers(true, t0);
        assert_eq!(h.end(), None);
        assert_eq!(h.tick(t0 + HOLD), None);
        // ⌘ then ⇧ (⌘⇧P on its way): no longer alone, the hold ends.
        h.modifiers(true, t0);
        assert_eq!(h.modifiers(false, t0 + Duration::from_millis(100)), None);
        assert_eq!(h.tick(t0 + HOLD), None);
        // A key while they show hides them.
        h.modifiers(true, t0);
        h.tick(t0 + HOLD);
        assert_eq!(h.end(), Some(Change::Hide));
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
