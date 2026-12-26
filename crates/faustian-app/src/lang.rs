//! The language of the app's own words (h5mf9j).
//!
//! One source for the whole app: [`crate::chat::language`], which v2's chat page already
//! follows: the first of `LC_ALL`, `LC_MESSAGES`, `LANG` that names a language, else the
//! system's preferred language; Turkish if that is Turkish, English otherwise. The native top
//! bar and the chat pane's own lines follow it too, and so does v2's shell page: its files are
//! Turkish only, and on an English page `assets/shell/words.js` puts its words into English.

use std::sync::OnceLock;

use fa_chat_pane::outcome::{self, Lang};

/// Whether v2's shell page speaks the user's language: `assets/shell/words.js` gives it its
/// English. The one switch for it; everything the app adds to that page reads its language
/// from here ([`shell`]).
const SHELL_SPEAKS_ENGLISH: bool = true;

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

/// The shell page's language, `tr` or `en`: the page's `<html lang>`, which the app's scripts
/// on that page read their words by, and the shell pane's. The user's language once the page
/// speaks it ([`SHELL_SPEAKS_ENGLISH`]); Turkish otherwise.
pub fn shell() -> &'static str {
    if shell_turkish() { "tr" } else { "en" }
}

fn shell_turkish() -> bool {
    !SHELL_SPEAKS_ENGLISH || turkish()
}

/// Gives the language to the parts that keep their own: the chat pane's lines for a limit and
/// an interrupted turn (the user's), the shell pane's rows (the shell page's). Once, when the
/// app starts.
pub fn apply() {
    outcome::set_language(if turkish() { Lang::Tr } else { Lang::En });
    fa_shell_pane::state::set_language(if shell_turkish() { Lang::Tr } else { Lang::En });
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
        // The shell page's follows it.
        assert_eq!(shell(), "tr");
    }
}
