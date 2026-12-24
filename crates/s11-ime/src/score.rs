//! The error count of a typing trial: edit distance between what the sentence says and what
//! ended up in the field, over NFC characters. NFC first, so `ğ` typed as `g` + U+0306 counts
//! as typed correctly (the field shows the same glyph); [`exact`] says whether it was also
//! byte-identical.

use unicode_normalization::UnicodeNormalization;

pub fn errors(expected: &str, typed: &str) -> usize {
    let a: Vec<char> = expected.nfc().collect();
    let b: Vec<char> = typed.nfc().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

pub fn exact(expected: &str, typed: &str) -> bool {
    expected == typed
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Trial {
    pub sentences: usize,
    /// Sentences with at least one error.
    pub wrong_sentences: usize,
    /// Total edit distance over all sentences.
    pub errors: usize,
    /// Sentences whose text is not byte-identical (NFD instead of NFC counts here, not above).
    pub not_exact: usize,
    pub chars: usize,
}

impl Trial {
    pub fn add(&mut self, expected: &str, typed: &str) {
        self.sentences += 1;
        self.chars += expected.nfc().count();
        let e = errors(expected, typed);
        self.errors += e;
        self.wrong_sentences += usize::from(e > 0);
        self.not_exact += usize::from(!exact(expected, typed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_basics() {
        assert_eq!(errors("abc", "abc"), 0);
        assert_eq!(errors("abc", "abd"), 1);
        assert_eq!(errors("abc", "ab"), 1);
        assert_eq!(errors("", "ab"), 2);
        assert_eq!(errors("ışık", "isik"), 3);
    }

    #[test]
    fn nfd_counts_as_correct_but_not_exact() {
        let nfd = "dag\u{306}";
        assert_eq!(errors("dağ", nfd), 0);
        assert!(!exact("dağ", nfd));
        let mut t = Trial::default();
        t.add("dağ", nfd);
        assert_eq!((t.errors, t.not_exact, t.wrong_sentences), (0, 1, 0));
    }

    #[test]
    fn dotless_i_confusion_is_an_error() {
        // The classic Turkish bug: a layout or a case map that turns ı into i.
        assert_eq!(errors("Iğdır", "Iğdir"), 1);
        assert_eq!(errors("İzmir", "Izmir"), 1);
    }
}
