//! S11 spike: Turkish and CJK text input in a GPUI text field.
//!
//! * [`model`]: the field's text buffer and the IME protocol (UTF-16 ranges, preedit).
//! * [`turkish`]: dotted/dotless casing that Rust's std gets wrong.
//! * [`corpus`]: 20 Turkish, 20 Japanese and 20 Chinese sentences.
//! * [`ime_sim`]: replays the call sequences of the macOS, Windows, Wayland and X11 IMEs.
//! * [`score`]: the error count of a trial.
//! * [`field`]: the GPUI text field itself (implements `EntityInputHandler`).

pub mod corpus;
pub mod field;
pub mod ime_sim;
pub mod model;
pub mod score;
pub mod turkish;

use corpus::Sentence;
use ime_sim::{ImeSink, Profile, Style, TurkishKeys, cjk_script, turkish_script, with_typos};
use score::Trial;

/// Which IME behaviour a trial row reproduces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Turkish(TurkishKeys),
    Japanese,
    Chinese(Style),
}

impl Language {
    pub fn label(self) -> &'static str {
        match self {
            Language::Turkish(TurkishKeys::Direct) => "tr-direct",
            Language::Turkish(TurkishKeys::DeadKey) => "tr-deadkey",
            Language::Turkish(TurkishKeys::Decomposed) => "tr-nfd",
            Language::Japanese => "ja",
            Language::Chinese(Style::PerSegment) => "zh-word",
            Language::Chinese(Style::Streaming) => "zh-sentence",
        }
    }

    pub fn sentences(self) -> Vec<Sentence> {
        match self {
            Language::Turkish(_) => corpus::turkish(),
            Language::Japanese => corpus::japanese(),
            Language::Chinese(_) => corpus::chinese(),
        }
    }
}

/// Types every sentence of `language` into `sink` (cleared between sentences), as `profile`'s
/// IME would, and counts the errors. `typos` adds corrected typos inside the preedit.
pub fn run_trial(
    sink: &mut impl ImeSink,
    language: Language,
    profile: Profile,
    typos: bool,
) -> Trial {
    let mut trial = Trial::default();
    for sentence in language.sentences() {
        let mut events = match language {
            Language::Turkish(keys) => turkish_script(&sentence, profile, keys),
            Language::Japanese => cjk_script(&sentence, profile, Style::PerSegment),
            Language::Chinese(style) => cjk_script(&sentence, profile, style),
        };
        if typos && !matches!(language, Language::Turkish(_)) {
            events = with_typos(&events, profile);
        }
        sink.reset();
        for e in &events {
            sink.apply(e);
        }
        trial.add(&sentence.text, &sink.text());
    }
    trial
}

pub const ALL_LANGUAGES: [Language; 6] = [
    Language::Turkish(TurkishKeys::Direct),
    Language::Turkish(TurkishKeys::DeadKey),
    Language::Turkish(TurkishKeys::Decomposed),
    Language::Japanese,
    Language::Chinese(Style::PerSegment),
    Language::Chinese(Style::Streaming),
];

#[cfg(test)]
mod tests {
    use super::*;
    use ime_sim::PROFILES;
    use model::TextModel;

    #[test]
    fn every_language_on_every_platform_types_without_error() {
        for profile in ime_sim::PROFILES {
            for language in ALL_LANGUAGES {
                for typos in [false, true] {
                    let mut m = TextModel::new();
                    let t = run_trial(&mut m, language, profile, typos);
                    assert_eq!(t.sentences, 20);
                    assert_eq!(
                        t.errors,
                        0,
                        "{:?} {} typos={typos}: {t:?}",
                        profile,
                        language.label()
                    );
                    assert!(!m.is_composing(), "composition left open");
                }
            }
        }
    }

    #[test]
    fn nfd_keys_are_correct_but_not_byte_identical() {
        let mut m = TextModel::new();
        let t = run_trial(
            &mut m,
            Language::Turkish(TurkishKeys::Decomposed),
            Profile::MacOs,
            false,
        );
        assert_eq!(t.errors, 0);
        assert!(t.not_exact > 0, "NFD input should differ byte-wise");
        let t = run_trial(
            &mut m,
            Language::Turkish(TurkishKeys::Direct),
            Profile::MacOs,
            false,
        );
        assert_eq!(t.not_exact, 0);
        let _ = PROFILES;
    }

    #[test]
    fn a_broken_field_is_caught_by_the_trial() {
        // Guards the harness itself: a sink that drops the marked text must score errors.
        struct Dropper(TextModel);
        impl ImeSink for Dropper {
            fn apply(&mut self, e: &ime_sim::ImeEvent) {
                if !matches!(e, ime_sim::ImeEvent::Mark(..)) {
                    self.0.apply(e);
                }
            }
            fn text(&self) -> String {
                self.0.text().to_string()
            }
            fn reset(&mut self) {
                self.0.clear();
            }
        }
        let mut d = Dropper(TextModel::new());
        // macOS kana "accept as is" is a bare Unmark with nothing marked: text is lost.
        let t = run_trial(&mut d, Language::Japanese, Profile::MacOs, false);
        assert!(t.errors > 0);
    }

    /// `cargo test -p s11-ime matrix -- --nocapture` prints the table the report quotes.
    #[test]
    fn matrix() {
        println!("profile    mode         typos  sentences chars errors wrong not_exact");
        for profile in PROFILES {
            for language in ALL_LANGUAGES {
                for typos in [false, true] {
                    let mut m = TextModel::new();
                    let t = run_trial(&mut m, language, profile, typos);
                    println!(
                        "{:<10} {:<12} {:<6} {:>9} {:>5} {:>6} {:>5} {:>9}",
                        format!("{profile:?}"),
                        language.label(),
                        typos,
                        t.sentences,
                        t.chars,
                        t.errors,
                        t.wrong_sentences,
                        t.not_exact
                    );
                }
            }
        }
    }
}
