//! The text buffer behind the field, with the IME protocol the three platforms share.
//!
//! GPUI hands every platform IME (macOS `NSTextInputClient`, Windows TSF, Linux IBus / fcitx
//! over `text-input-v3` or XIM) to the field through the same few calls, in **UTF-16** units:
//! `replace_text_in_range` (commit), `replace_and_mark_text_in_range` (preedit) and
//! `unmark_text`. This model implements those calls without GPUI, so the exact sequences a
//! Japanese or Chinese IME produces can be replayed and checked in a plain unit test.
//!
//! Internally text is a UTF-8 `String`; ranges coming from the platform are converted, and an
//! offset that lands inside a surrogate pair (a rare kanji such as 𠮷) is clamped to a
//! character boundary instead of panicking.

use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TextModel {
    text: String,
    /// Selection in UTF-8 bytes. `start == end` is the caret.
    selection: Range<usize>,
    /// The composition (preedit) in UTF-8 bytes, if one is open.
    marked: Option<Range<usize>>,
}

impl TextModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_composing(&self) -> bool {
        self.marked.is_some()
    }

    /// The marked text itself (what the field underlines), if composing.
    pub fn marked_text(&self) -> Option<&str> {
        self.marked.clone().map(|r| &self.text[r])
    }

    /// The composition range in UTF-8 bytes.
    pub fn marked_range_utf8(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// Moves the selection (UTF-8 bytes, clamped to the text and to character boundaries).
    pub fn set_selection(&mut self, r: Range<usize>) {
        let clamp = |i: usize| {
            let mut i = i.min(self.text.len());
            while !self.text.is_char_boundary(i) {
                i -= 1;
            }
            i
        };
        self.selection = clamp(r.start)..clamp(r.end);
    }

    /// Selection in UTF-8 bytes.
    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    /// The selected text, if any is selected.
    pub fn selected_text(&self) -> Option<&str> {
        (self.selection.start != self.selection.end).then(|| &self.text[self.selection.clone()])
    }

    // ---- UTF-16 <-> UTF-8 ------------------------------------------------------------------

    pub fn len_utf16(&self) -> usize {
        self.text.encode_utf16().count()
    }

    /// UTF-8 byte offset of a UTF-16 offset; clamps past the end and inside a surrogate pair.
    pub fn utf8_of(&self, utf16: usize) -> usize {
        let mut units = 0;
        for (i, c) in self.text.char_indices() {
            if units >= utf16 {
                return i;
            }
            let next = units + c.len_utf16();
            if next > utf16 {
                // Inside a surrogate pair: take the start of the character.
                return i;
            }
            units = next;
        }
        self.text.len()
    }

    pub fn utf16_of(&self, utf8: usize) -> usize {
        let utf8 = utf8.min(self.text.len());
        self.text[..utf8].encode_utf16().count()
    }

    pub fn range_to_utf8(&self, r: &Range<usize>) -> Range<usize> {
        let a = self.utf8_of(r.start);
        let b = self.utf8_of(r.end);
        a.min(b)..a.max(b)
    }

    pub fn range_to_utf16(&self, r: &Range<usize>) -> Range<usize> {
        self.utf16_of(r.start)..self.utf16_of(r.end)
    }

    // ---- The protocol the platforms call ---------------------------------------------------

    /// `selectedTextRange`, in UTF-16.
    pub fn selected_range_utf16(&self) -> Range<usize> {
        self.range_to_utf16(&self.selection)
    }

    /// `markedRange`, in UTF-16.
    pub fn marked_range_utf16(&self) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.range_to_utf16(r))
    }

    /// `attributedSubstringForProposedRange`: the text, and the range actually returned.
    pub fn text_for_range_utf16(&self, r: Range<usize>) -> (String, Range<usize>) {
        let b = self.range_to_utf8(&r);
        (self.text[b.clone()].to_string(), self.range_to_utf16(&b))
    }

    /// Commit. With no range the platform means "the composition if there is one, else the
    /// selection". Ends the composition and puts the caret after the new text.
    pub fn replace_text_in_range(&mut self, range_utf16: Option<Range<usize>>, new_text: &str) {
        let r = self.target_range(range_utf16);
        self.text.replace_range(r.clone(), new_text);
        let caret = r.start + new_text.len();
        self.selection = caret..caret;
        self.marked = None;
    }

    /// Preedit. Replaces the composition (or the given range) with `new_text` and marks it.
    /// `new_selected_utf16` is relative to the start of `new_text` (the IME's inner caret);
    /// when absent the caret goes to the end. Empty `new_text` cancels the composition.
    pub fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_utf16: Option<Range<usize>>,
    ) {
        let r = self.target_range(range_utf16);
        self.text.replace_range(r.clone(), new_text);
        let start = r.start;
        let end = start + new_text.len();
        self.marked = (!new_text.is_empty()).then_some(start..end);
        self.selection = match new_selected_utf16 {
            Some(sel) => {
                let within = TextModel {
                    text: new_text.to_string(),
                    ..Default::default()
                };
                let a = within.utf8_of(sel.start);
                let b = within.utf8_of(sel.end);
                (start + a.min(b))..(start + a.max(b))
            }
            None => end..end,
        };
    }

    /// `unmarkText`: the preedit becomes ordinary text (this is how macOS commits a kana
    /// composition with Return).
    pub fn unmark_text(&mut self) {
        self.marked = None;
    }

    fn target_range(&self, range_utf16: Option<Range<usize>>) -> Range<usize> {
        match range_utf16 {
            Some(r) => self.range_to_utf8(&r),
            None => self
                .marked
                .clone()
                .unwrap_or_else(|| self.selection.clone()),
        }
    }

    // ---- Editing keys (grapheme aware) -----------------------------------------------------

    /// Backspace. Deletes the selection, else one **grapheme** before the caret (so `ğ`
    /// typed as `g` + U+0306, or `か` + U+3099, goes in one press). While composing, the IME
    /// owns backspace; this is only used when no composition is open.
    pub fn backspace(&mut self) {
        if self.is_composing() {
            return;
        }
        if self.selection.start != self.selection.end {
            let r = self.selection.clone();
            self.delete_range(r);
            return;
        }
        let caret = self.selection.start;
        if let Some(prev) = self.prev_boundary(caret) {
            self.delete_range(prev..caret);
        }
    }

    /// Forward delete: one grapheme after the caret.
    pub fn delete_forward(&mut self) {
        if self.is_composing() {
            return;
        }
        if self.selection.start != self.selection.end {
            let r = self.selection.clone();
            self.delete_range(r);
            return;
        }
        let caret = self.selection.start;
        if let Some(next) = self.next_boundary(caret) {
            self.delete_range(caret..next);
        }
    }

    pub fn move_left(&mut self) {
        let to = if self.selection.start != self.selection.end {
            self.selection.start
        } else {
            self.prev_boundary(self.selection.start)
                .unwrap_or(self.selection.start)
        };
        self.selection = to..to;
    }

    pub fn move_right(&mut self) {
        let to = if self.selection.start != self.selection.end {
            self.selection.end
        } else {
            self.next_boundary(self.selection.end)
                .unwrap_or(self.selection.end)
        };
        self.selection = to..to;
    }

    pub fn select_all(&mut self) {
        self.selection = 0..self.text.len();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn delete_range(&mut self, r: Range<usize>) {
        self.text.replace_range(r.clone(), "");
        self.selection = r.start..r.start;
    }

    fn prev_boundary(&self, from: usize) -> Option<usize> {
        self.text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .take_while(|&i| i < from)
            .last()
    }

    fn next_boundary(&self, from: usize) -> Option<usize> {
        self.text
            .grapheme_indices(true)
            .map(|(i, g)| i + g.len())
            .find(|&e| e > from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_count_surrogate_pairs() {
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "a𠮷b"); // 𠮷 = U+20BB7, two UTF-16 units
        assert_eq!(m.len_utf16(), 4);
        assert_eq!(m.utf8_of(1), 1);
        assert_eq!(m.utf8_of(3), 5);
        // Inside the pair: clamped to the character start, not a panic.
        assert_eq!(m.utf8_of(2), 1);
        assert_eq!(m.utf16_of(5), 3);
        let (t, got) = m.text_for_range_utf16(1..2);
        assert_eq!((t.as_str(), got), ("", 1..1));
    }

    #[test]
    fn commit_replaces_composition_not_selection() {
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "前");
        m.replace_and_mark_text_in_range(None, "き", None);
        m.replace_and_mark_text_in_range(None, "きょ", None);
        m.replace_and_mark_text_in_range(None, "きょう", None);
        assert_eq!(m.marked_text(), Some("きょう"));
        assert_eq!(m.marked_range_utf16(), Some(1..4));
        m.replace_text_in_range(None, "今日");
        assert_eq!(m.text(), "前今日");
        assert!(!m.is_composing());
        assert_eq!(m.selected_range_utf16(), 3..3);
    }

    #[test]
    fn empty_preedit_cancels_the_composition() {
        let mut m = TextModel::new();
        m.replace_and_mark_text_in_range(None, "nihao", None);
        m.replace_and_mark_text_in_range(None, "", None);
        assert_eq!(m.text(), "");
        assert!(!m.is_composing());
    }

    #[test]
    fn unmark_commits_the_preedit_in_place() {
        let mut m = TextModel::new();
        m.replace_and_mark_text_in_range(None, "ありがとう", None);
        m.unmark_text();
        assert_eq!(m.text(), "ありがとう");
        assert!(!m.is_composing());
    }

    #[test]
    fn inner_caret_inside_the_preedit() {
        let mut m = TextModel::new();
        // Pinyin IMEs keep the caret inside the preedit while the user edits "ni|hao".
        m.replace_and_mark_text_in_range(None, "nihao", Some(2..2));
        assert_eq!(m.selected_range_utf16(), 2..2);
        assert_eq!(m.marked_range_utf16(), Some(0..5));
    }

    #[test]
    fn explicit_range_replaces_that_range() {
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "Merhaba dünya");
        m.replace_text_in_range(Some(8..13), "world");
        assert_eq!(m.text(), "Merhaba world");
    }

    #[test]
    fn backspace_removes_a_whole_grapheme() {
        // ğ as g + combining breve, か as か + combining voiced mark: one press each.
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "dag\u{306}");
        m.backspace();
        assert_eq!(m.text(), "da");
        m.clear();
        m.replace_text_in_range(None, "か\u{3099}");
        m.backspace();
        assert_eq!(m.text(), "");
        // Precomposed ğ and a surrogate-pair kanji are one scalar / grapheme as well.
        m.replace_text_in_range(None, "ğ𠮷");
        m.backspace();
        assert_eq!(m.text(), "ğ");
    }

    #[test]
    fn backspace_does_not_touch_the_composition() {
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "a");
        m.replace_and_mark_text_in_range(None, "ni", None);
        m.backspace();
        assert_eq!(m.text(), "ani");
    }

    #[test]
    fn arrows_move_by_grapheme_and_delete_forward_works() {
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "İşğ\u{306}");
        m.move_left();
        assert_eq!(m.selection(), "İş".len()..("İş".len()));
        m.move_left();
        m.move_left();
        assert_eq!(m.selection(), 0..0);
        m.delete_forward();
        assert_eq!(m.text(), "şğ\u{306}");
        m.move_right();
        m.move_right();
        m.move_right();
        assert_eq!(m.selection().start, m.text().len());
    }

    #[test]
    fn bad_utf16_ranges_never_panic() {
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "a𠮷");
        m.replace_text_in_range(Some(2..9), "x");
        assert_eq!(m.text(), "ax");
        m.replace_and_mark_text_in_range(Some(50..60), "y", Some(0..30));
        assert_eq!(m.text(), "axy");
    }

    #[test]
    fn windows_empty_result_message_deletes_a_selection_when_nothing_is_composing() {
        // gpui_platform_windows forwards a WM_IME_COMPOSITION with lparam == 0 as
        // replace_text_in_range(None, ""). With a caret that is a no-op (the trial relies on
        // it); with a selection and no composition it would delete the selection. Recorded
        // here so a change in either side shows up.
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "merhaba");
        m.select_all();
        m.replace_text_in_range(None, "");
        assert_eq!(m.text(), "");
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "merhaba");
        m.replace_text_in_range(None, "");
        assert_eq!(m.text(), "merhaba");
    }

    #[test]
    fn preedit_replaces_a_selection_like_typing_over_it() {
        let mut m = TextModel::new();
        m.replace_text_in_range(None, "eski metin");
        m.select_all();
        m.replace_and_mark_text_in_range(None, "しん", None);
        assert_eq!(m.text(), "しん");
        assert_eq!(m.marked_range_utf16(), Some(0..2));
    }
}
