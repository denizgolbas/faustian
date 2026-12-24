//! Text model behind the probe's text field and editor, and its AccessKit text nodes.
//!
//! AccessKit's text support (what screen readers use to read "the current line" and to follow
//! the caret) needs the text split into `TextRun` children with per-character lengths, and the
//! caret as a `TextSelection` on the text node. GPUI 0.3.0 does not build these for us, so this
//! module does; the view pushes the runs as synthetic children (`a11y_synthetic_children`).
//!
//! AccessKit stores character lengths and word starts as `u8`, so one run holds at most
//! [`MAX_RUN_CHARS`] characters. Longer lines are split into several runs linked with
//! `previous_on_line` / `next_on_line`, which keeps them one line for the adapters.

use gpui::accesskit::{Node, NodeId, Role, TextPosition, TextSelection};

/// Most characters one `TextRun` can hold (`word_starts` indices are `u8`).
pub const MAX_RUN_CHARS: usize = 255;

/// Plain text with one caret. Columns count Unicode scalar values (`char`s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextModel {
    lines: Vec<String>,
    line: usize,
    col: usize,
}

/// One AccessKit text run: which line it belongs to and which characters of that line it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RunKey {
    pub line: usize,
    pub chunk: usize,
}

impl TextModel {
    /// Caret at the start of the text.
    pub fn new(text: &str) -> Self {
        Self {
            lines: text.split('\n').map(str::to_string).collect(),
            line: 0,
            col: 0,
        }
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    /// `(line, column)`, both 0-based.
    pub fn caret(&self) -> (usize, usize) {
        (self.line, self.col)
    }

    pub fn current_line(&self) -> &str {
        &self.lines[self.line]
    }

    fn line_len(&self, line: usize) -> usize {
        self.lines[line].chars().count()
    }

    fn byte_at(&self, line: usize, col: usize) -> usize {
        self.lines[line]
            .char_indices()
            .nth(col)
            .map_or(self.lines[line].len(), |(b, _)| b)
    }

    /// Replace everything; the caret goes to the end (what a field does after SetValue).
    pub fn set_text(&mut self, text: &str) {
        *self = Self::new(text);
        self.line = self.lines.len() - 1;
        self.col = self.line_len(self.line);
    }

    pub fn set_caret(&mut self, line: usize, col: usize) {
        self.line = line.min(self.lines.len() - 1);
        self.col = col.min(self.line_len(self.line));
    }

    pub fn move_left(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.line > 0 {
            self.line -= 1;
            self.col = self.line_len(self.line);
        }
    }

    pub fn move_right(&mut self) {
        if self.col < self.line_len(self.line) {
            self.col += 1;
        } else if self.line + 1 < self.lines.len() {
            self.line += 1;
            self.col = 0;
        }
    }

    pub fn move_up(&mut self) {
        if self.line > 0 {
            self.line -= 1;
            self.col = self.col.min(self.line_len(self.line));
        }
    }

    pub fn move_down(&mut self) {
        if self.line + 1 < self.lines.len() {
            self.line += 1;
            self.col = self.col.min(self.line_len(self.line));
        }
    }

    pub fn home(&mut self) {
        self.col = 0;
    }

    pub fn end(&mut self) {
        self.col = self.line_len(self.line);
    }

    /// Insert text without line breaks at the caret.
    pub fn insert(&mut self, s: &str) {
        let s: String = s.chars().filter(|c| *c != '\n' && *c != '\r').collect();
        let at = self.byte_at(self.line, self.col);
        self.lines[self.line].insert_str(at, &s);
        self.col += s.chars().count();
    }

    pub fn newline(&mut self) {
        let at = self.byte_at(self.line, self.col);
        let rest = self.lines[self.line].split_off(at);
        self.lines.insert(self.line + 1, rest);
        self.line += 1;
        self.col = 0;
    }

    pub fn backspace(&mut self) {
        if self.col > 0 {
            let start = self.byte_at(self.line, self.col - 1);
            let end = self.byte_at(self.line, self.col);
            self.lines[self.line].replace_range(start..end, "");
            self.col -= 1;
        } else if self.line > 0 {
            let rest = self.lines.remove(self.line);
            self.line -= 1;
            self.col = self.line_len(self.line);
            self.lines[self.line].push_str(&rest);
        }
    }

    /// The runs this text needs, in document order.
    pub fn run_keys(&self) -> Vec<RunKey> {
        let mut keys = Vec::new();
        for (line, text) in self.lines.iter().enumerate() {
            let chunks = text.chars().count().div_ceil(MAX_RUN_CHARS).max(1);
            keys.extend((0..chunks).map(|chunk| RunKey { line, chunk }));
        }
        keys
    }

    /// AccessKit `TextRun` nodes for [`Self::run_keys`]; `ids[i]` is the node id of key `i`.
    pub fn run_nodes(&self, ids: &[NodeId]) -> Vec<(NodeId, Node)> {
        let keys = self.run_keys();
        assert_eq!(keys.len(), ids.len(), "one node id per run key");
        let last_line = self.lines.len() - 1;
        let mut out = Vec::with_capacity(keys.len());
        for (i, key) in keys.iter().enumerate() {
            let chars: Vec<char> = self.lines[key.line]
                .chars()
                .skip(key.chunk * MAX_RUN_CHARS)
                .take(MAX_RUN_CHARS)
                .collect();
            let next_same_line = keys.get(i + 1).is_some_and(|k| k.line == key.line);
            let prev_same_line = i > 0 && keys[i - 1].line == key.line;
            let mut value: String = chars.iter().collect();
            let mut lengths: Vec<u8> = chars.iter().map(|c| c.len_utf8() as u8).collect();
            // A hard line break belongs to the last run of its line and counts as one character.
            if !next_same_line && key.line < last_line {
                value.push('\n');
                lengths.push(1);
            }
            let mut node = Node::new(Role::TextRun);
            node.set_word_starts(word_starts(&chars));
            node.set_character_lengths(lengths);
            node.set_value(value);
            if next_same_line {
                node.set_next_on_line(ids[i + 1]);
            }
            if prev_same_line {
                node.set_previous_on_line(ids[i - 1]);
            }
            out.push((ids[i], node));
        }
        out
    }

    /// The caret as a degenerate AccessKit selection over the runs of [`Self::run_nodes`].
    pub fn selection(&self, ids: &[NodeId]) -> TextSelection {
        let pos = self.position(ids);
        TextSelection {
            anchor: pos,
            focus: pos,
        }
    }

    fn position(&self, ids: &[NodeId]) -> TextPosition {
        let keys = self.run_keys();
        let len = self.line_len(self.line);
        // At a chunk boundary the caret sits at the start of the next chunk, except at the
        // very end of the line, where it stays at the end of the last chunk.
        let chunk = if self.col == len {
            len.div_ceil(MAX_RUN_CHARS).max(1) - 1
        } else {
            self.col / MAX_RUN_CHARS
        };
        let index = keys
            .iter()
            .position(|k| k.line == self.line && k.chunk == chunk)
            .expect("caret line has runs");
        TextPosition {
            node: ids[index],
            character_index: self.col - chunk * MAX_RUN_CHARS,
        }
    }

    /// Map an AccessKit position (from a SetTextSelection request) back to `(line, column)`.
    pub fn caret_for(&self, ids: &[NodeId], pos: &TextPosition) -> Option<(usize, usize)> {
        let keys = self.run_keys();
        let i = ids.iter().position(|id| *id == pos.node)?;
        let key = keys.get(i)?;
        let col = key.chunk * MAX_RUN_CHARS + pos.character_index;
        Some((key.line, col.min(self.line_len(key.line))))
    }
}

/// Word starts in characters: every non-space character that follows a space starts a word.
/// Index 0 is implicit for the first run of a line, so it is left out.
fn word_starts(chars: &[char]) -> Vec<u8> {
    (1..chars.len())
        .filter(|&i| !chars[i].is_whitespace() && chars[i - 1].is_whitespace())
        .map(|i| i as u8)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<NodeId> {
        (0..n as u64).map(|i| NodeId(100 + i)).collect()
    }

    #[test]
    fn editing_moves_the_caret() {
        let mut t = TextModel::new("ab\ncd");
        t.move_down();
        t.end();
        assert_eq!(t.caret(), (1, 2));
        t.insert("ç");
        assert_eq!(t.current_line(), "cdç");
        t.move_right(); // already at the end of the last line
        assert_eq!(t.caret(), (1, 3));
        t.home();
        t.move_left();
        assert_eq!(t.caret(), (0, 2));
        t.newline();
        assert_eq!(t.lines(), ["ab", "", "cdç"]);
        t.backspace();
        t.backspace();
        assert_eq!(t.text(), "a\ncdç");
        assert_eq!(t.caret(), (0, 1));
    }

    #[test]
    fn runs_carry_line_breaks_and_utf8_lengths() {
        let t = TextModel::new("fn ağ()\n}");
        let ids = ids(t.run_keys().len());
        let nodes = t.run_nodes(&ids);
        assert_eq!(nodes.len(), 2);
        let first = &nodes[0].1;
        assert_eq!(first.role(), Role::TextRun);
        assert_eq!(first.value(), Some("fn ağ()\n"));
        assert_eq!(first.character_lengths(), &[1, 1, 1, 1, 2, 1, 1, 1]);
        assert_eq!(first.word_starts(), &[3]);
        assert_eq!(nodes[1].1.value(), Some("}"));
    }

    #[test]
    fn long_lines_split_into_linked_runs() {
        let long = "x".repeat(MAX_RUN_CHARS + 10);
        let mut t = TextModel::new(&format!("{long}\nend"));
        let keys = t.run_keys();
        assert_eq!(keys.len(), 3);
        let ids = ids(keys.len());
        let nodes = t.run_nodes(&ids);
        assert_eq!(nodes[0].1.next_on_line(), Some(ids[1]));
        assert_eq!(nodes[1].1.previous_on_line(), Some(ids[0]));
        assert_eq!(nodes[0].1.character_lengths().len(), MAX_RUN_CHARS);
        assert!(nodes[1].1.value().unwrap().ends_with('\n'));

        t.set_caret(0, MAX_RUN_CHARS + 3);
        let sel = t.selection(&ids);
        assert_eq!(sel.focus.node, ids[1]);
        assert_eq!(sel.focus.character_index, 3);
        assert_eq!(t.caret_for(&ids, &sel.focus), Some((0, MAX_RUN_CHARS + 3)));
    }

    #[test]
    fn caret_round_trips_through_text_positions() {
        let mut t = TextModel::new("one\ntwo three\n");
        let ids = ids(t.run_keys().len());
        for (line, col) in [(0, 0), (0, 3), (1, 4), (1, 9), (2, 0)] {
            t.set_caret(line, col);
            let sel = t.selection(&ids);
            assert_eq!(sel.anchor, sel.focus);
            assert_eq!(t.caret_for(&ids, &sel.focus), Some((line, col)));
        }
    }

    #[test]
    fn set_text_puts_the_caret_at_the_end() {
        let mut t = TextModel::new("");
        t.set_text("merhaba");
        assert_eq!(t.caret(), (0, 7));
        assert_eq!(t.text(), "merhaba");
    }
}
