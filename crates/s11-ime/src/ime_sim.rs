//! A fake IME: turns a sentence into the exact call sequence a platform IME makes, per
//! platform. The sequences are modelled on what `gpui_platform_{macos,windows,linux}` 0.3.0
//! forward to the input handler (read from the pinned sources), not on a real IME's
//! candidate logic: the reading is typed one unit at a time, then the surface form is chosen.

use std::ops::Range;

use unicode_normalization::UnicodeNormalization;

use crate::{corpus::Sentence, model::TextModel};

/// One platform-to-field call. Ranges are UTF-16, as on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeEvent {
    /// `replace_text_in_range(None, text)`: commit (also a plain key's character).
    Commit(String),
    /// `replace_and_mark_text_in_range(None, text, selected)`: preedit.
    Mark(String, Option<Range<usize>>),
    /// `unmark_text()`.
    Unmark,
    /// The Backspace key while no composition is open.
    Backspace,
}

/// Anything the events can be replayed into: the bare model, or the GPUI field.
pub trait ImeSink {
    fn apply(&mut self, event: &ImeEvent);
    fn text(&self) -> String;
    fn reset(&mut self);
}

impl ImeSink for TextModel {
    fn apply(&mut self, event: &ImeEvent) {
        match event {
            ImeEvent::Commit(t) => self.replace_text_in_range(None, t),
            ImeEvent::Mark(t, sel) => self.replace_and_mark_text_in_range(None, t, sel.clone()),
            ImeEvent::Unmark => self.unmark_text(),
            ImeEvent::Backspace => self.backspace(),
        }
    }
    fn text(&self) -> String {
        TextModel::text(self).to_string()
    }
    fn reset(&mut self) {
        self.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// `setMarkedText` with an inner selection; Return on kana is `unmarkText`; a conversion
    /// is `insertText` with no replacement range.
    MacOs,
    /// TSF/IMM: `WM_IME_COMPOSITION` result string, then a `lparam == 0` message that GPUI
    /// forwards as `replace_text_in_range(None, "")`.
    Windows,
    /// `text-input-v3`: commit, then the preedit is cleared.
    Wayland,
    /// XIM / IBus on X11: the preedit is cleared, then commit.
    X11,
}

pub const PROFILES: [Profile; 4] = [
    Profile::MacOs,
    Profile::Windows,
    Profile::Wayland,
    Profile::X11,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Type one word's reading, choose it, next word.
    PerSegment,
    /// Chinese sentence input: the whole sentence's pinyin sits in the preedit and each
    /// choice commits its characters while the preedit shrinks.
    Streaming,
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn mark(profile: Profile, text: &str) -> ImeEvent {
    let n = utf16_len(text);
    match profile {
        Profile::MacOs | Profile::Windows => ImeEvent::Mark(text.to_string(), Some(n..n)),
        Profile::Wayland | Profile::X11 => ImeEvent::Mark(text.to_string(), None),
    }
}

/// The reading typed one unit at a time (one `char`; kana and pinyin letters are one each).
fn typed_prefixes(reading: &str) -> Vec<String> {
    let chars: Vec<char> = reading.chars().collect();
    (1..=chars.len())
        .map(|i| chars[..i].iter().collect())
        .collect()
}

/// A choice from the candidate list: `surface` replaces the preedit.
fn choose(profile: Profile, surface: &str, out: &mut Vec<ImeEvent>) {
    match profile {
        Profile::MacOs => out.push(ImeEvent::Commit(surface.to_string())),
        Profile::Windows => {
            out.push(ImeEvent::Commit(surface.to_string()));
            out.push(ImeEvent::Commit(String::new())); // the trailing lparam == 0 message
        }
        Profile::Wayland => {
            out.push(ImeEvent::Commit(surface.to_string()));
            out.push(mark(profile, ""));
        }
        Profile::X11 => {
            out.push(mark(profile, ""));
            out.push(ImeEvent::Commit(surface.to_string()));
        }
    }
}

/// Text that needs no conversion (kana typed as is): macOS confirms with Return =
/// `unmarkText`; the others commit it.
fn accept_as_is(profile: Profile, text: &str, out: &mut Vec<ImeEvent>) {
    if profile == Profile::MacOs {
        out.push(ImeEvent::Unmark);
    } else {
        choose(profile, text, out);
    }
}

/// The call sequence for typing one Japanese or Chinese sentence.
pub fn cjk_script(sentence: &Sentence, profile: Profile, style: Style) -> Vec<ImeEvent> {
    let mut out = Vec::new();
    match style {
        Style::PerSegment => {
            for seg in &sentence.segments {
                for p in typed_prefixes(&seg.reading) {
                    out.push(mark(profile, &p));
                }
                if seg.surface == seg.reading {
                    accept_as_is(profile, &seg.surface, &mut out);
                } else {
                    choose(profile, &seg.surface, &mut out);
                }
            }
        }
        Style::Streaming => {
            let all: String = sentence
                .segments
                .iter()
                .map(|s| s.reading.as_str())
                .collect();
            for p in typed_prefixes(&all) {
                out.push(mark(profile, &p));
            }
            let mut remaining: Vec<char> = all.chars().collect();
            for seg in &sentence.segments {
                let used = seg.reading.chars().count();
                remaining.drain(..used);
                // Commit the choice; the rest of the reading stays marked. Windows sends the
                // result string and the new composition string in one message.
                out.push(ImeEvent::Commit(seg.surface.clone()));
                if !remaining.is_empty() {
                    out.push(mark(profile, &remaining.iter().collect::<String>()));
                } else if profile == Profile::Wayland {
                    out.push(mark(profile, ""));
                }
            }
        }
    }
    out
}

/// Typos that are corrected inside the preedit before each segment: a wrong key, a second
/// wrong key, Backspace twice (the preedit shrinks), then Escape (the preedit is cleared).
/// The final text must not change.
pub fn with_typos(events: &[ImeEvent], profile: Profile) -> Vec<ImeEvent> {
    let mut out = Vec::new();
    let mut at_start = true;
    for e in events {
        if at_start && matches!(e, ImeEvent::Mark(..)) {
            for p in ["z", "zq", "z", ""] {
                out.push(mark(profile, p));
            }
        }
        at_start = !matches!(e, ImeEvent::Mark(t, _) if !t.is_empty());
        out.push(e.clone());
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurkishKeys {
    /// Every letter is one key press: `replace_text_in_range(None, "ğ")`.
    Direct,
    /// Dead key then letter (Turkish F / Q layouts on Linux compose, macOS option keys):
    /// the accent is shown as preedit, then replaced by the composed letter.
    DeadKey,
    /// The base letter and the combining mark arrive as two commits (NFD text).
    Decomposed,
}

fn spacing_accent(combining: char) -> Option<&'static str> {
    match combining {
        '\u{306}' => Some("\u{2D8}"), // breve  -> ğ
        '\u{308}' => Some("\u{A8}"),  // diaeresis -> ö ü
        '\u{327}' => Some("\u{B8}"),  // cedilla -> ç ş
        '\u{307}' => Some("\u{2D9}"), // dot above -> İ
        _ => None,
    }
}

/// The call sequence for typing a Turkish sentence.
pub fn turkish_script(sentence: &Sentence, profile: Profile, keys: TurkishKeys) -> Vec<ImeEvent> {
    let mut out = Vec::new();
    for c in sentence.text.chars() {
        let decomposed: Vec<char> = c.to_string().nfd().collect();
        match (keys, decomposed.as_slice()) {
            (TurkishKeys::DeadKey, [_, mark_char]) if spacing_accent(*mark_char).is_some() => {
                let accent = spacing_accent(*mark_char).unwrap();
                out.push(mark(profile, accent));
                out.push(ImeEvent::Commit(c.to_string()));
            }
            (TurkishKeys::Decomposed, [base, mark_char]) => {
                out.push(ImeEvent::Commit(base.to_string()));
                out.push(ImeEvent::Commit(mark_char.to_string()));
            }
            _ => out.push(ImeEvent::Commit(c.to_string())),
        }
    }
    out
}
