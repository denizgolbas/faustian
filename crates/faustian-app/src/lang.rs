//! The language of the app's own words (h5mf9j).
//!
//! One source for the whole app: [`crate::chat::language`], which v2's chat page already
//! follows: the first of `LC_ALL`, `LC_MESSAGES`, `LANG` that names a language, else the
//! system's preferred language; Turkish if that is Turkish, English otherwise. The native top
//! bar and the chat pane's own lines follow it too. v2's shell page does not: it is written
//! in Turkish only, and what the app adds to that page stays Turkish with it.

use std::sync::OnceLock;

use fa_chat_pane::outcome::{self, Lang};

/// The user's language is Turkish. (In this crate's unit tests always: they read the Turkish
/// words.)
pub fn turkish() -> bool {
    static TURKISH: OnceLock<bool> = OnceLock::new();
    cfg!(test) || *TURKISH.get_or_init(|| crate::chat::language() == "tr")
}

/// `tr` or `en`, as [`turkish`] says.
pub fn say(tr: &'static str, en: &'static str) -> &'static str {
    pick(turkish(), tr, en)
}

/// `tr` or `en`.
pub fn pick(turkish: bool, tr: &'static str, en: &'static str) -> &'static str {
    if turkish { tr } else { en }
}

/// Gives the user's language to the parts that keep their own (the chat pane's lines for a
/// limit and an interrupted turn). Once, when the app starts.
pub fn apply() {
    outcome::set_language(if turkish() { Lang::Tr } else { Lang::En });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_picked_by_the_language() {
        assert_eq!(pick(true, "hazır", "ready"), "hazır");
        assert_eq!(pick(false, "hazır", "ready"), "ready");
        // The unit tests of this crate read Turkish.
        assert_eq!(say("hazır", "ready"), "hazır");
    }
}
