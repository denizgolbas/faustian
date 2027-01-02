//! TR/EN text tables and the pseudo-language.
//!
//! Every [`Key`] has both a Turkish and an English text in one table row, so a missing
//! translation does not compile. [`Locale::Pseudo`] is derived from the English text (accents,
//! +40 % length, brackets) to make clipped or hard-coded text show up in screenshots. A
//! `{name}` placeholder is never touched.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    #[default]
    Tr,
    En,
    /// Accented, 40 % longer English (dev and CI only; not offered to users).
    Pseudo,
}

impl Locale {
    pub const ALL: [Locale; 3] = [Locale::Tr, Locale::En, Locale::Pseudo];

    /// The tag islands receive (`locale.set`) and `<html lang>` carries.
    pub const fn tag(self) -> &'static str {
        match self {
            Locale::Tr => "tr",
            Locale::En => "en",
            Locale::Pseudo => "en-XA",
        }
    }
}

macro_rules! texts {
    ($( $key:ident { tr: $tr:expr, en: $en:expr } )+) => {
        /// A text of the product UI. Add a row here, in both languages.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Key { $( $key ),+ }

        impl Key {
            pub const ALL: &'static [Key] = &[ $( Key::$key ),+ ];

            pub const fn tr(self) -> &'static str {
                match self { $( Key::$key => $tr ),+ }
            }

            pub const fn en(self) -> &'static str {
                match self { $( Key::$key => $en ),+ }
            }

            pub const fn name(self) -> &'static str {
                match self { $( Key::$key => stringify!($key) ),+ }
            }
        }
    };
}

texts! {
    Ok { tr: "Tamam", en: "OK" }
    Cancel { tr: "Vazgeç", en: "Cancel" }
    Close { tr: "Kapat", en: "Close" }
    Send { tr: "Gönder", en: "Send" }
    Retry { tr: "Yeniden dene", en: "Retry" }
    Allow { tr: "İzin ver", en: "Allow" }
    Deny { tr: "Reddet", en: "Deny" }
    Settings { tr: "Ayarlar", en: "Settings" }
    More { tr: "Daha fazla", en: "More" }
    Loading { tr: "Yükleniyor…", en: "Loading…" }
    Search { tr: "Ara", en: "Search" }
    Theme { tr: "Tema", en: "Theme" }
    ThemeSystem { tr: "Sistemi izle", en: "Follow system" }
    ThemeDark { tr: "Koyu", en: "Dark" }
    ThemeLight { tr: "Açık", en: "Light" }
    ThemeWarmDark { tr: "Sıcak koyu", en: "Warm dark" }
    ThemeHighContrast { tr: "Yüksek karşıtlık", en: "High contrast" }
    Language { tr: "Dil", en: "Language" }
    ItemsSelected { tr: "{count} öğe seçildi", en: "{count} items selected" }
    AgentWaiting { tr: "{name} yanıt bekliyor", en: "{name} is waiting for a reply" }
    FileSaved { tr: "{file} kaydedildi", en: "{file} saved" }
    // Action titles (fa-actions: the one action registry, plan/03 §3.4). The Turkish names
    // follow design/KLAVYE.md.
    ActPaletteOpen { tr: "Komut paleti", en: "Command palette" }
    ActAgentNew { tr: "Yeni ajan", en: "New agent" }
    ActAgentStop { tr: "Ajanı durdur", en: "Stop agent" }
    ActAgentGoto { tr: "Sohbete git", en: "Go to chat" }
    ActAgentGive { tr: "Ajana ver", en: "Give to agent" }
    ActChatNew { tr: "Yeni sohbet", en: "New chat" }
    ActChatSearch { tr: "Sohbetlerde ara", en: "Search chats" }
    ActChatFocusComposer { tr: "Yazma kutusuna git", en: "Go to composer" }
    ActPendingOpen { tr: "Bekleyenler", en: "Pending" }
    ActPageGoto { tr: "Sayfaya git", en: "Go to page" }
    ActAreaAgents { tr: "Ajanlar alanı", en: "Agents area" }
    ActLayoutSet { tr: "Düzen şablonu", en: "Layout" }
    ActPaneToggleFocusMode { tr: "Odak'ta aç / Odak'tan dön", en: "Toggle focus mode" }
    ActPaneSplit { tr: "Bölmeyi böl", en: "Split pane" }
    ActPaneClose { tr: "Bölmeyi kapat", en: "Close pane" }
    ActPaneMove { tr: "Bölmeyi taşı", en: "Move pane" }
    ActPaneFocusNext { tr: "Sonraki bölme", en: "Next pane" }
    ActPaneFocusPrev { tr: "Önceki bölme", en: "Previous pane" }
    ActRegionNext { tr: "Sonraki bölge", en: "Next region" }
    ActRegionPrev { tr: "Önceki bölge", en: "Previous region" }
    ActReviewOpen { tr: "İnceleme", en: "Review" }
    ActEditorSendSelection { tr: "Seçimi ajana gönder", en: "Send selection to agent" }
    ActDrawerToggle { tr: "Terminal çekmecesi aç/kapat", en: "Toggle terminal drawer" }
    ActFileQuickOpen { tr: "Dosyaya git", en: "Go to file" }
    ActPreviewOpen { tr: "Önizleme", en: "Preview" }
    ActSettingsOpen { tr: "Ayarlar", en: "Settings" }
    ActWindowNew { tr: "Yeni pencere", en: "New window" }
    ActProjectOpen { tr: "Proje aç", en: "Open project" }
    ActNotificationsToggle { tr: "Bildirim merkezi aç/kapat", en: "Toggle notifications" }
    ActEditCopy { tr: "Kopyala", en: "Copy" }
    ActEditCut { tr: "Kes", en: "Cut" }
    ActEditPaste { tr: "Yapıştır", en: "Paste" }
    ActEditSelectAll { tr: "Tümünü seç", en: "Select all" }
    ActEditUndo { tr: "Geri al", en: "Undo" }
    ActEditRedo { tr: "Yinele", en: "Redo" }
    ActHintsShow { tr: "Kısayol ipuçları", en: "Show key hints" }
    ActPendingAllowOnce { tr: "Bir kez izin ver", en: "Allow once" }
    ActPendingAllowAlways { tr: "Hep izin ver", en: "Always allow" }
    ActPendingReject { tr: "Reddet", en: "Reject" }
    ActPendingNext { tr: "Sonraki kart", en: "Next card" }
    ActPendingPrev { tr: "Önceki kart", en: "Previous card" }
    ActPendingAsk { tr: "Ajana sor", en: "Ask the agent" }
    ActThemeSet { tr: "Tema seç", en: "Set theme" }
    ActAppQuit { tr: "Çık", en: "Quit" }
    KeymapInvalid { tr: "keymap.json okunamadı (satır {line}, sütun {column}): {message}. Varsayılan tuşlar geçerli.", en: "keymap.json does not read (line {line}, column {column}): {message}. The default keys stay." }
}

/// Diacritic look-alikes for the ASCII letters; the rest of the text stays as it is.
fn accent(c: char) -> char {
    const FROM: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const TO: &str = "áƀçđéƒğħíĵķłɱñóþqřšťúvŵxýžÅßÇĐÉFĜĤÍĴĶĿMÑÖÞQŘŠŢÛVŴXÝŽ";
    FROM.chars()
        .position(|f| f == c)
        .and_then(|i| TO.chars().nth(i))
        .unwrap_or(c)
}

/// The pseudo-language form of an English text: accented letters, about 40 % longer (by its
/// letters), in brackets so a clipped end shows. `{placeholders}` are kept verbatim; a text
/// without letters stays as it is.
pub fn pseudo(en: &str) -> String {
    let mut out = String::from("[");
    let mut in_placeholder = false;
    let mut letters = 0usize;
    for c in en.chars() {
        match c {
            '{' => in_placeholder = true,
            '}' => in_placeholder = false,
            _ => {}
        }
        if in_placeholder || c == '}' {
            out.push(c);
        } else {
            out.push(accent(c));
            if c.is_ascii_alphabetic() {
                letters += 1;
            }
        }
    }
    if letters == 0 {
        // Digits and punctuation (`#212`, `62%`) do not depend on the language.
        return en.to_string();
    }
    // The filler is broken into groups of three by a zero-width space, so long texts can wrap
    // inside it like real words would.
    for i in 0..(letters * 2).div_ceil(5) {
        if i > 0 && i % 3 == 0 {
            out.push('\u{200b}');
        }
        out.push('~');
    }
    out.push(']');
    out
}

/// A text table lookup, with `{name}` placeholders left in place (see [`fill`]).
pub fn raw(key: Key, locale: Locale) -> String {
    match locale {
        Locale::Tr => key.tr().to_string(),
        Locale::En => key.en().to_string(),
        Locale::Pseudo => pseudo(key.en()),
    }
}

/// Replaces `{name}` placeholders by the given values.
pub fn fill(text: &str, args: &[(&str, &dyn fmt::Display)]) -> String {
    let mut out = text.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

pub fn text(key: Key, locale: Locale) -> String {
    raw(key, locale)
}

pub fn text_with(key: Key, locale: Locale, args: &[(&str, &dyn fmt::Display)]) -> String {
    fill(&raw(key, locale), args)
}

/// The `{placeholder}` names of a text, in order.
pub fn placeholders(text: &str) -> Vec<&str> {
    text.split('{')
        .skip(1)
        .filter_map(|r| r.split_once('}').map(|(n, _)| n))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_are_filled_and_trimmed() {
        for k in Key::ALL {
            for (l, t) in [("tr", k.tr()), ("en", k.en())] {
                assert!(!t.trim().is_empty(), "{} {l}", k.name());
                assert_eq!(t, t.trim(), "{} {l}", k.name());
            }
        }
    }

    #[test]
    fn placeholders_agree_between_languages() {
        for k in Key::ALL {
            let (mut a, mut b) = (placeholders(k.tr()), placeholders(k.en()));
            a.sort_unstable();
            b.sort_unstable();
            assert_eq!(a, b, "{}", k.name());
        }
    }

    #[test]
    fn keys_are_unique() {
        let mut names: Vec<_> = Key::ALL.iter().map(|k| k.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Key::ALL.len());
    }

    /// The `Act*` keys are fa-actions' titles (00fyzh, UI-1.9): labels for a palette row and a
    /// menu item, not sentences. No placeholder (an action's title does not depend on its
    /// arguments), no closing full stop, at most 40 characters in either language.
    #[test]
    fn action_titles_are_short_labels() {
        let acts: Vec<_> = Key::ALL
            .iter()
            .filter(|k| k.name().starts_with("Act"))
            .collect();
        assert!(acts.len() >= 44, "{} action titles", acts.len());
        for k in acts {
            for t in [k.tr(), k.en()] {
                assert!(
                    !t.contains('{') && !t.ends_with('.') && t.chars().count() <= 40,
                    "{}: {t:?}",
                    k.name()
                );
            }
        }
    }

    #[test]
    fn pseudo_is_longer_accented_and_keeps_placeholders() {
        let en = "{count} items selected";
        let p = pseudo(en);
        assert!(p.starts_with('[') && p.ends_with(']'));
        assert!(p.contains("{count}"));
        assert!(!p.contains("items"));
        for k in Key::ALL {
            assert!(
                pseudo(k.en()).chars().count() > k.en().chars().count(),
                "{}",
                k.name()
            );
        }
    }

    /// The same cases `design/i18n/pseudo.js` is checked against (design/tools/selftest.mjs).
    #[test]
    fn pseudo_matches_the_shared_cases_of_the_design_mockups() {
        let doc = include_str!("../../../design/i18n/pseudo-cases.json");
        let v: serde_json::Value = serde_json::from_str(doc).unwrap();
        let cases = v["cases"].as_array().unwrap();
        assert!(cases.len() >= 5);
        for c in cases {
            let (en, want) = (c[0].as_str().unwrap(), c[1].as_str().unwrap());
            assert_eq!(pseudo(en), want, "{en:?}");
        }
    }

    #[test]
    fn fill_replaces_every_occurrence() {
        assert_eq!(
            text_with(Key::ItemsSelected, Locale::En, &[("count", &3)]),
            "3 items selected"
        );
        assert_eq!(
            text_with(Key::FileSaved, Locale::Tr, &[("file", &"a.rs")]),
            "a.rs kaydedildi"
        );
    }

    /// fa-actions' keymap.json notice (00fyzh): the place and serde's words fill in.
    #[test]
    fn the_keymap_notice_fills_in() {
        let args: [(&str, &dyn fmt::Display); 3] =
            [("line", &2), ("column", &16), ("message", &"expected `,`")];
        assert_eq!(
            text_with(Key::KeymapInvalid, Locale::Tr, &args),
            "keymap.json okunamadı (satır 2, sütun 16): expected `,`. Varsayılan tuşlar geçerli."
        );
    }

    #[test]
    fn locale_tags() {
        assert_eq!(Locale::ALL.map(Locale::tag), ["tr", "en", "en-XA"]);
    }
}
