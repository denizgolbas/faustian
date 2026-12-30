//! What keys a user presses to type a sentence of the S11 corpus with each input method
//! (y78ybh, UI-S1.8): the Turkish layouts letter by letter, Japanese as romaji through Mozc (a
//! reading, then Space to convert it and Return to commit it), Chinese as pinyin through
//! libpinyin or Microsoft Pinyin (Space takes the first candidate), and Korean on the 2-set
//! (dubeolsik) keyboard, where each syllable's keys are fixed. Pure: no window, no IME.

/// A key as the test presses it: a letter of the active layout (an upper-case Latin letter is
/// the key with Shift), or a named key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    /// A letter with Ctrl held (the clipboard's keys: Ctrl+A, C, X, V, Z).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Ctrl(char),
    /// Shift+Insert, the old PC paste.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    ShiftInsert,
    /// Shift+F10, the context menu from the keyboard.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    ShiftF10,
    Tab,
    Return,
    Escape,
    /// The test's mark: no input method takes it, so it reaches the field after every key
    /// before it, and the field says what it holds then.
    Pause,
    /// Shift+Pause: GPUI's field says what it holds and keeps it (the clipboard's cells).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    ShiftPause,
}

/// An input method of the matrix, with the layout its keys are typed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    TurkishQ,
    TurkishF,
    Japanese,
    Chinese,
    Korean,
}

impl Input {
    pub const ALL: [Input; 5] = [
        Input::TurkishQ,
        Input::TurkishF,
        Input::Japanese,
        Input::Chinese,
        Input::Korean,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Input::TurkishQ => "tr-q",
            Input::TurkishF => "tr-f",
            Input::Japanese => "ja",
            Input::Chinese => "zh",
            Input::Korean => "ko",
        }
    }

    /// Whether it composes (a preedit the user commits or cancels); a layout does not.
    pub fn composes(self) -> bool {
        !matches!(self, Input::TurkishQ | Input::TurkishF)
    }

    /// Whether Return and Escape in an open syllable commit it and then do their own work (a new
    /// line, sending, closing), as Hangul does, rather than being the input method's own (Mozc
    /// and Pinyin commit the reading on Return and drop it on Escape, and the key goes no
    /// further).
    pub fn keys_go_on_after_commit(self) -> bool {
        matches!(self, Input::Korean)
    }

    /// The corpus sentences the matrix types with it: five of the twenty, chosen for what they
    /// hold (Turkish: every dotted and dotless letter, an apostrophe, a line in capitals;
    /// Japanese: kanji, kana, a small kana, a long vowel; Chinese: words and a full-width
    /// comma; Korean: syllables with and without a final consonant).
    pub fn sentences(self) -> Vec<super::corpus::Sentence> {
        use super::corpus::{chinese, japanese, korean, turkish};
        let (all, picked): (Vec<_>, [usize; 5]) = match self {
            Input::TurkishQ | Input::TurkishF => (turkish(), [0, 1, 3, 9, 10]),
            Input::Japanese => (japanese(), [0, 1, 8, 9, 18]),
            Input::Chinese => (chinese(), [0, 1, 3, 8, 17]),
            Input::Korean => (korean(), [0, 1, 2, 4, 18]),
        };
        picked.iter().map(|&i| all[i].clone()).collect()
    }

    /// A reading left open in the input method (its preedit), for the cells that cancel it or
    /// press Return in it; none for a layout.
    pub fn open_reading(self) -> Vec<Key> {
        let typed = match self {
            Input::TurkishQ | Input::TurkishF => String::new(),
            Input::Japanese => "nihongo".to_string(),
            Input::Chinese => "nihao".to_string(),
            Input::Korean => dubeolsik("한"),
        };
        typed.chars().map(Key::Char).collect()
    }
}

/// The keys of sentence `s` with input `input`, ending with every segment committed (none left
/// in the preedit).
pub fn sentence_keys(input: Input, s: &super::corpus::Sentence) -> Vec<Key> {
    let mut keys = Vec::new();
    match input {
        Input::TurkishQ | Input::TurkishF => keys.extend(s.text.chars().map(Key::Char)),
        Input::Korean => keys.extend(dubeolsik(&s.text).chars().map(Key::Char)),
        Input::Japanese => {
            for seg in &s.segments {
                keys.extend(romaji(&seg.reading).chars().map(Key::Char));
                // A kanji segment is converted (Space), then each segment is committed.
                if seg.surface != seg.reading {
                    keys.push(Key::Char(' '));
                }
                keys.push(Key::Return);
            }
        }
        Input::Chinese => {
            for seg in &s.segments {
                if seg.reading.chars().all(|c| c.is_ascii_alphabetic()) {
                    keys.extend(seg.reading.chars().map(Key::Char));
                    // The first candidate.
                    keys.push(Key::Char(' '));
                } else {
                    // Full-width punctuation is the ASCII key in Chinese mode.
                    keys.extend(seg.reading.chars().map(|c| Key::Char(halfwidth(c))));
                }
            }
        }
    }
    keys
}

/// The ASCII key that types full-width punctuation `c` in a CJK input method.
fn halfwidth(c: char) -> char {
    match c {
        '，' | '、' => ',',
        '。' => '.',
        '？' => '?',
        '！' => '!',
        '“' | '”' => '"',
        '「' => '[',
        '」' => ']',
        c => c,
    }
}

/// Hiragana (or katakana) `kana` as the romaji Mozc and Microsoft IME take: Kunrei-style
/// syllables (`si`, `tu`), `nn` for ん, a doubled consonant for っ, `-` for ー, a palatal
/// syllable as its consonant and `y` (きょ: `kyo`), and the ASCII keys of the punctuation.
pub fn romaji(kana: &str) -> String {
    let chars: Vec<char> = kana.chars().map(hiragana).collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == 'っ' {
            // The next syllable's consonant, doubled; alone, the small tsu itself.
            match next.and_then(syllable).and_then(|r| r.chars().next()) {
                Some(k) if !"aiueon".contains(k) => out.push(k),
                _ => out.push_str("xtu"),
            }
            i += 1;
            continue;
        }
        if let (Some(r), Some(small @ ('ゃ' | 'ゅ' | 'ょ'))) = (syllable(c), next)
            && r.len() == 2
            && r.ends_with('i')
            && r != "xi"
        {
            out.push_str(&r[..1]);
            out.push_str(match small {
                'ゃ' => "ya",
                'ゅ' => "yu",
                _ => "yo",
            });
            i += 2;
            continue;
        }
        match syllable(c) {
            Some(r) => out.push_str(r),
            None => out.push(halfwidth(c)),
        }
        i += 1;
    }
    out
}

/// Katakana `c` as its hiragana; anything else as it is.
fn hiragana(c: char) -> char {
    match c {
        'ァ'..='ヶ' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
        c => c,
    }
}

/// One hiragana's romaji.
fn syllable(c: char) -> Option<&'static str> {
    const ROWS: [(&str, [&str; 5]); 25] = [
        ("あいうえお", ["a", "i", "u", "e", "o"]),
        ("かきくけこ", ["ka", "ki", "ku", "ke", "ko"]),
        ("がぎぐげご", ["ga", "gi", "gu", "ge", "go"]),
        ("さしすせそ", ["sa", "si", "su", "se", "so"]),
        ("ざじずぜぞ", ["za", "zi", "zu", "ze", "zo"]),
        ("たちつてと", ["ta", "ti", "tu", "te", "to"]),
        ("だぢづでど", ["da", "di", "du", "de", "do"]),
        ("なにぬねの", ["na", "ni", "nu", "ne", "no"]),
        ("はひふへほ", ["ha", "hi", "hu", "he", "ho"]),
        ("ばびぶべぼ", ["ba", "bi", "bu", "be", "bo"]),
        ("ぱぴぷぺぽ", ["pa", "pi", "pu", "pe", "po"]),
        ("まみむめも", ["ma", "mi", "mu", "me", "mo"]),
        ("らりるれろ", ["ra", "ri", "ru", "re", "ro"]),
        ("ぁぃぅぇぉ", ["xa", "xi", "xu", "xe", "xo"]),
        ("やゆよ", ["ya", "yu", "yo", "", ""]),
        ("ゃゅょ", ["xya", "xyu", "xyo", "", ""]),
        ("わをん", ["wa", "wo", "nn", "", ""]),
        ("ゔ", ["vu", "", "", "", ""]),
        ("ー", ["-", "", "", "", ""]),
        ("ゎ", ["xwa", "", "", "", ""]),
        ("。", [".", "", "", "", ""]),
        ("、", [",", "", "", "", ""]),
        ("「", ["[", "", "", "", ""]),
        ("」", ["]", "", "", "", ""]),
        ("！", ["!", "", "", "", ""]),
    ];
    ROWS.iter().find_map(|(row, romaji)| {
        row.chars()
            .position(|k| k == c)
            .map(|i| romaji[i])
            .filter(|r| !r.is_empty())
    })
}

/// Korean `text` as the keys of the 2-set keyboard (an upper-case letter is Shift): each
/// syllable split into its initial, vowel and final (Unicode's arithmetic), each part on its
/// key or keys; anything that is not a syllable as it is.
pub fn dubeolsik(text: &str) -> String {
    const INITIAL: [&str; 19] = [
        "r", "R", "s", "e", "E", "f", "a", "q", "Q", "t", "T", "d", "w", "W", "c", "z", "x", "v",
        "g",
    ];
    const VOWEL: [&str; 21] = [
        "k", "o", "i", "O", "j", "p", "u", "P", "h", "hk", "ho", "hl", "y", "n", "nj", "np", "nl",
        "b", "m", "ml", "l",
    ];
    const FINAL: [&str; 28] = [
        "", "r", "R", "rt", "s", "sw", "sg", "e", "f", "fr", "fa", "fq", "ft", "fx", "fv", "fg",
        "a", "q", "qt", "t", "T", "d", "w", "c", "z", "x", "v", "g",
    ];
    let mut out = String::new();
    for c in text.chars() {
        let n = c as u32;
        if (0xAC00..=0xD7A3).contains(&n) {
            let s = (n - 0xAC00) as usize;
            out.push_str(INITIAL[s / 588]);
            out.push_str(VOWEL[(s % 588) / 28]);
            out.push_str(FINAL[s % 28]);
        } else {
            out.push(c);
        }
    }
    out
}
