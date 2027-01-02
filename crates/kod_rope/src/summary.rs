//! `TextSummary` and the coordinate types the rope is measured in.
//!
//! Every coordinate type is also a sum-tree [`Dimension`] of [`TextSummary`], so the rope can seek by
//! any of them in O(log n).

use std::ops::AddAssign;

use kod_sum_tree::{ContextLessSummary, Dimension};

/// A position as (row, column). The column counts **bytes** (UTF-8) from the start of the row.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Point {
    /// Row, counting `\n` from 0.
    pub row: u32,
    /// Bytes from the start of the row.
    pub column: u32,
}

/// A position as (row, column). The column counts **UTF-16 code units**, the LSP default encoding.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct PointUtf16 {
    /// Row, counting `\n` from 0.
    pub row: u32,
    /// UTF-16 code units from the start of the row.
    pub column: u32,
}

/// An offset in UTF-16 code units from the start of the text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct OffsetUtf16(pub usize);

/// Number of chars (Unicode scalar values) from the start of the text. Private seek dimension.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub(crate) struct CharCount(pub usize);

impl Point {
    /// The point at `row`, `column`.
    pub const fn new(row: u32, column: u32) -> Self {
        Self { row, column }
    }

    /// `self` followed by a span whose extent is `span` (rows and the column of its last row).
    pub(crate) fn advance(self, span: Point) -> Point {
        if span.row == 0 {
            Point::new(self.row, self.column + span.column)
        } else {
            Point::new(self.row + span.row, span.column)
        }
    }

    /// The extent from `start` to `self`. Requires `start <= self`.
    pub(crate) fn since(self, start: Point) -> Point {
        if self.row == start.row {
            Point::new(0, self.column - start.column)
        } else {
            Point::new(self.row - start.row, self.column)
        }
    }
}

impl PointUtf16 {
    /// The point at `row`, `column`.
    pub const fn new(row: u32, column: u32) -> Self {
        Self { row, column }
    }

    pub(crate) fn advance(self, span: PointUtf16) -> PointUtf16 {
        if span.row == 0 {
            PointUtf16::new(self.row, self.column + span.column)
        } else {
            PointUtf16::new(self.row + span.row, span.column)
        }
    }

    pub(crate) fn since(self, start: PointUtf16) -> PointUtf16 {
        if self.row == start.row {
            PointUtf16::new(0, self.column - start.column)
        } else {
            PointUtf16::new(self.row - start.row, self.column)
        }
    }
}

/// What the rope knows about any span of text without reading it.
///
/// Combining two summaries (`+=`) is associative, so the sum-tree can keep one per node.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TextSummary {
    /// Bytes (UTF-8).
    pub len: usize,
    /// Chars (Unicode scalar values).
    pub chars: usize,
    /// UTF-16 code units.
    pub len_utf16: OffsetUtf16,
    /// Number of `\n` as rows, and the byte length of the last row as column.
    pub lines: Point,
    /// Chars in the first row, without its `\n`.
    pub first_line_chars: u32,
    /// Chars in the last row (after the last `\n`).
    pub last_line_chars: u32,
    /// UTF-16 code units in the last row.
    pub last_line_len_utf16: u32,
    /// The row with the most chars; the first such row on a tie.
    pub longest_row: u32,
    /// Chars in [`TextSummary::longest_row`], without its `\n`.
    pub longest_row_chars: u32,
}

impl TextSummary {
    /// Summary of `text`, computed by reading it once.
    pub fn from_text(text: &str) -> Self {
        let mut s = TextSummary {
            len: text.len(),
            ..TextSummary::default()
        };
        let mut row_chars: u32 = 0;
        let mut row_utf16: u32 = 0;
        let mut row_start = 0usize;
        for (i, ch) in text.char_indices() {
            s.chars += 1;
            s.len_utf16.0 += ch.len_utf16();
            if ch == '\n' {
                if s.lines.row == 0 {
                    s.first_line_chars = row_chars;
                }
                if row_chars > s.longest_row_chars {
                    s.longest_row = s.lines.row;
                    s.longest_row_chars = row_chars;
                }
                s.lines.row += 1;
                row_chars = 0;
                row_utf16 = 0;
                row_start = i + 1;
            } else {
                row_chars += 1;
                row_utf16 += ch.len_utf16() as u32;
            }
        }
        if s.lines.row == 0 {
            s.first_line_chars = row_chars;
        }
        if row_chars > s.longest_row_chars {
            s.longest_row = s.lines.row;
            s.longest_row_chars = row_chars;
        }
        s.lines.column = (text.len() - row_start) as u32;
        s.last_line_chars = row_chars;
        s.last_line_len_utf16 = row_utf16;
        s
    }

    /// [`TextSummary::lines`] with the last row measured in UTF-16: the end of the span as a
    /// [`PointUtf16`].
    pub fn lines_utf16(&self) -> PointUtf16 {
        PointUtf16::new(self.lines.row, self.last_line_len_utf16)
    }
}

impl AddAssign<&TextSummary> for TextSummary {
    fn add_assign(&mut self, other: &TextSummary) {
        let row = self.lines.row;
        // The last row of `self` and the first row of `other` join into one row.
        let joined = self.last_line_chars + other.first_line_chars;
        let mut best = (self.longest_row_chars, self.longest_row);
        for candidate in [
            (joined, row),
            (other.longest_row_chars, row + other.longest_row),
        ] {
            if candidate.0 > best.0 || (candidate.0 == best.0 && candidate.1 < best.1) {
                best = candidate;
            }
        }
        (self.longest_row_chars, self.longest_row) = best;

        if row == 0 {
            self.first_line_chars += other.first_line_chars;
        }
        if other.lines.row == 0 {
            self.last_line_chars += other.first_line_chars;
            self.last_line_len_utf16 += other.last_line_len_utf16;
        } else {
            self.last_line_chars = other.last_line_chars;
            self.last_line_len_utf16 = other.last_line_len_utf16;
        }
        self.lines = self.lines.advance(other.lines);
        self.len += other.len;
        self.chars += other.chars;
        self.len_utf16.0 += other.len_utf16.0;
    }
}

impl ContextLessSummary for TextSummary {
    fn zero() -> Self {
        TextSummary::default()
    }

    fn add_summary(&mut self, summary: &Self) {
        *self += summary;
    }
}

impl<'a> Dimension<'a, TextSummary> for usize {
    fn zero(_: ()) -> Self {
        0
    }
    fn add_summary(&mut self, summary: &'a TextSummary, _: ()) {
        *self += summary.len;
    }
}

impl<'a> Dimension<'a, TextSummary> for Point {
    fn zero(_: ()) -> Self {
        Point::default()
    }
    fn add_summary(&mut self, summary: &'a TextSummary, _: ()) {
        *self = self.advance(summary.lines);
    }
}

impl<'a> Dimension<'a, TextSummary> for PointUtf16 {
    fn zero(_: ()) -> Self {
        PointUtf16::default()
    }
    fn add_summary(&mut self, summary: &'a TextSummary, _: ()) {
        *self = self.advance(summary.lines_utf16());
    }
}

impl<'a> Dimension<'a, TextSummary> for OffsetUtf16 {
    fn zero(_: ()) -> Self {
        OffsetUtf16::default()
    }
    fn add_summary(&mut self, summary: &'a TextSummary, _: ()) {
        self.0 += summary.len_utf16.0;
    }
}

impl<'a> Dimension<'a, TextSummary> for CharCount {
    fn zero(_: ()) -> Self {
        CharCount::default()
    }
    fn add_summary(&mut self, summary: &'a TextSummary, _: ()) {
        self.0 += summary.chars;
    }
}
