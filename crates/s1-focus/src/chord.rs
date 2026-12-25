//! A key chord and its one spelling.
//!
//! `ctrl-shift-p`, `cmd-k`, `f6`, `shift-tab`: modifiers in the order ctrl, alt, shift, cmd,
//! then the key, joined by `-`, all lowercase. The page builds the same text from a
//! `KeyboardEvent` (`assets/focus.js`, `chordOf`), the host from a GPUI keystroke, and the key
//! tables are written in it; a chord is compared as text everywhere.
//!
//! The key is one printable ASCII character (letters in lowercase) or one of [`NAMED`].
//! `cmd` is ⌘ on macOS and the Windows/Super key elsewhere.

use std::fmt;

pub const MODIFIERS: [&str; 4] = ["ctrl", "alt", "shift", "cmd"];

/// Keys that have a name instead of a character. `f1` … `f24` are named keys too.
pub const NAMED: [&str; 14] = [
    "tab",
    "enter",
    "escape",
    "space",
    "backspace",
    "delete",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
];

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub cmd: bool,
    pub key: String,
}

fn function_key(key: &str) -> bool {
    key.strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n) && !key[1..].starts_with('0'))
}

/// True for a key name a chord may end in.
pub fn valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => c.is_ascii_graphic() && !c.is_ascii_uppercase(),
        _ => NAMED.contains(&key) || function_key(key),
    }
}

impl Chord {
    /// A chord from its parts. `key` must be a [`valid_key`].
    pub fn new(ctrl: bool, alt: bool, shift: bool, cmd: bool, key: &str) -> Option<Self> {
        valid_key(key).then(|| Self {
            ctrl,
            alt,
            shift,
            cmd,
            key: key.into(),
        })
    }

    /// A key with no modifier.
    pub fn key(key: &str) -> Option<Self> {
        Self::new(false, false, false, false, key)
    }

    /// Parses a chord. Modifiers may come in any order but each at most once; the text form
    /// ([`fmt::Display`]) always writes them in the one order.
    pub fn parse(text: &str) -> Result<Self, String> {
        // The key may itself be `-`: `-`, `cmd--`.
        let (mods, key) = if text == "-" {
            ("", "-")
        } else if let Some(mods) = text.strip_suffix("--") {
            (mods, "-")
        } else {
            match text.rsplit_once('-') {
                Some(("", _)) => return Err(format!("empty modifier in chord {text:?}")),
                Some((mods, key)) => (mods, key),
                None => ("", text),
            }
        };
        if !valid_key(key) {
            return Err(format!("bad key in chord {text:?}"));
        }
        let mut chord = Self {
            ctrl: false,
            alt: false,
            shift: false,
            cmd: false,
            key: key.into(),
        };
        for name in mods.split('-').filter(|m| !m.is_empty()) {
            let flag = match name {
                "ctrl" => &mut chord.ctrl,
                "alt" => &mut chord.alt,
                "shift" => &mut chord.shift,
                "cmd" => &mut chord.cmd,
                _ => return Err(format!("unknown modifier {name:?} in chord {text:?}")),
            };
            if *flag {
                return Err(format!("modifier {name:?} twice in chord {text:?}"));
            }
            *flag = true;
        }
        if !mods.is_empty() && mods.split('-').any(str::is_empty) {
            return Err(format!("empty modifier in chord {text:?}"));
        }
        Ok(chord)
    }

    pub fn has_modifier(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.cmd
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [self.ctrl, self.alt, self.shift, self.cmd]
            .into_iter()
            .zip(MODIFIERS)
        {
            if on {
                write!(f, "{name}-")?;
            }
        }
        f.write_str(&self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_spelling() {
        for (text, want) in [
            ("cmd-k", "cmd-k"),
            ("shift-ctrl-p", "ctrl-shift-p"),
            ("cmd-alt-1", "alt-cmd-1"),
            ("f6", "f6"),
            ("shift-f6", "shift-f6"),
            ("shift-tab", "shift-tab"),
            ("ctrl-`", "ctrl-`"),
            ("cmd-\\", "cmd-\\"),
            ("cmd-,", "cmd-,"),
            ("-", "-"),
            ("cmd--", "cmd--"),
            ("ctrl-shift-enter", "ctrl-shift-enter"),
            ("f24", "f24"),
        ] {
            assert_eq!(Chord::parse(text).unwrap().to_string(), want, "{text}");
        }
    }

    #[test]
    fn refuses_what_is_not_a_chord() {
        for bad in [
            "",
            "cmd-",
            "cmd-K",
            "Cmd-k",
            "meta-k",
            "cmd-cmd-k",
            "cmd--k",
            "-k",
            "ctrl-ab",
            "f0",
            "f25",
            "f06",
            "tab-ctrl",
            "ctrl- ",
            "é",
        ] {
            assert!(Chord::parse(bad).is_err(), "{bad:?}");
        }
        assert!(Chord::new(true, false, false, false, "K").is_none());
        assert_eq!(Chord::key("escape").unwrap().to_string(), "escape");
    }
}
