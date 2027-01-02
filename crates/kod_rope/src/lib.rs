//! `kod_rope`: chunked rope, `TextSummary`, offset/point/UTF-16/char conversions.
//!
//! Design: plan/04-editor-core-deep.md §2.1. No GPUI here (§1). Written for spike S4 (ED-S4-02);
//! the tree is the vendored `gpui_sum_tree` reached through `kod_sum_tree`.
//!
//! Text is UTF-8 with `\n` line endings. A [`Rope`] is a [`SumTree`] of [`Chunk`]s; each node keeps
//! the [`TextSummary`] of its subtree, so every conversion is one O(log n) seek plus O(1) work
//! inside one chunk (bitmaps and popcounts; a scan of at most `CHUNK_MAX` bytes only for UTF-16
//! targets in chunks that hold 4-byte chars).
//!
//! # Out-of-range and mid-char inputs
//!
//! Conversions never panic:
//! - an offset past the end means the end; a row past the last row means the end of the text;
//!   a column past the end of its row means the end of that row (before its `\n`);
//! - byte coordinates (`usize` offsets, [`Point`] columns) may fall inside a char and are kept as is;
//!   anything that converts **to** chars or UTF-16 first moves a mid-char offset to the start of its
//!   char, and a UTF-16 position inside a surrogate pair maps to the start of that char.
//!
//! Edits refuse a wrong range instead of guessing: [`Rope::replace`] returns a [`RangeError`]
//! when its range is reversed, goes past the end or cuts a char, and then leaves the rope as it
//! was. An edit from an agent or a language server with a wrong range must not land somewhere
//! else in the text.
//!
//! Reads clip: [`Rope::slice`], [`Rope::chunks_in_range`] and [`Rope::reversed_chunks_in_range`]
//! first pass their range through [`Rope::clip_range`]: a bound past the end means the end, a
//! reversed range is empty at its start, and a bound inside a char moves out of it (the start to
//! the start of its char, the end to the end of its char), so a range that cuts a char covers
//! that char whole. [`Rope::bytes_in_range`] reads bytes, not chars, and keeps mid-char bounds.
//!
//! The crate is checked for this: outside its tests, `unwrap`, `expect`, `panic!`,
//! `unreachable!` and indexing that may panic are lint errors (ED-M1-01).

#![deny(missing_docs, clippy::missing_panics_doc)]
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::todo,
        clippy::unimplemented,
        clippy::indexing_slicing
    )
)]

mod chunk;
mod iter;
mod load;
mod summary;

#[cfg(test)]
mod tests;

use std::fmt;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub use chunk::{CHUNK_MAX, CHUNK_MIN, Chunk, ChunkData};
pub use iter::{Bytes, Chunks};
pub use kod_sum_tree as sum_tree;
pub use kod_sum_tree::Bias;
pub use load::BLOCK;
pub use summary::{OffsetUtf16, Point, PointUtf16, TextSummary};

use kod_sum_tree::{Dimensions, SumTree};
use summary::CharCount;

/// An immutable-by-sharing rope: `clone` is O(1) and edits copy only the touched path.
#[derive(Clone, Default)]
pub struct Rope {
    chunks: SumTree<Chunk>,
}

/// A flag long work polls to stop early. Cloning shares the flag.
#[derive(Clone, Default, Debug)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    /// Asks the work that polls this flag to stop. It stays set.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether [`CancelFlag::cancel`] was called on this flag or a clone of it.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl Rope {
    /// An empty rope.
    pub fn new() -> Self {
        Self::default()
    }

    /// A rope holding `text`, cut into chunks of `CHUNK_MIN..=CHUNK_MAX` bytes (a short text makes
    /// one shorter chunk).
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(text: &str) -> Self {
        Rope {
            chunks: SumTree::from_iter(chunk::split_into_chunks(text).map(Chunk::new), ()),
        }
    }

    /// Builds a rope whose chunks hold at most `max` bytes (clamped to 4..=`CHUNK_MAX`). Small
    /// chunks make deep trees from short texts; tests use this to reach every tree shape cheaply.
    #[cfg(test)]
    pub(crate) fn from_str_with_chunk_max(text: &str, max: usize) -> Self {
        let max = max.clamp(4, CHUNK_MAX);
        Rope {
            chunks: SumTree::from_iter(chunk::split_with_max(text, max).map(Chunk::new), ()),
        }
    }

    /// Length in bytes (UTF-8).
    pub fn len(&self) -> usize {
        self.chunks.summary().len
    }

    /// Whether the rope holds no text.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The [`TextSummary`] of the whole text, kept at the root: O(1).
    pub fn summary(&self) -> TextSummary {
        *self.chunks.summary()
    }

    /// The [`Point`] at the end of the text: the last row and its byte length.
    pub fn max_point(&self) -> Point {
        self.chunks.summary().lines
    }

    /// The [`PointUtf16`] at the end of the text: the last row and its UTF-16 length.
    pub fn max_point_utf16(&self) -> PointUtf16 {
        self.chunks.summary().lines_utf16()
    }

    /// Number of chunks (for tests and measurements).
    pub fn chunk_count(&self) -> usize {
        self.chunks.iter().count()
    }

    /// The chunks in order (for tests and measurements).
    pub fn raw_chunks(&self) -> impl Iterator<Item = &Chunk> {
        self.chunks.iter()
    }

    /// Replaces the bytes in `range` with `text`.
    ///
    /// The range must be in order, within the text and on char boundaries
    /// ([`Rope::check_range`]); otherwise the rope is left as it was and the error says why.
    ///
    /// The chunk holding `range.start` and the chunk after `range.end` are rebuilt together with
    /// `text`, so typing merges into its neighbour instead of leaving tiny chunks behind.
    pub fn replace(&mut self, range: Range<usize>, text: &str) -> Result<(), RangeError> {
        self.check_range(range.clone())?;
        self.replace_checked(range, text);
        Ok(())
    }

    /// [`Rope::replace`] with a range already checked.
    fn replace_checked(&mut self, range: Range<usize>, text: &str) {
        if range.is_empty() && text.is_empty() {
            return;
        }

        let mut middle = String::with_capacity(text.len() + 2 * CHUNK_MAX);
        let (mut new, suffix) = {
            let mut cursor = self.chunks.cursor::<usize>(());
            // Bias::Left: when `start` sits on a chunk boundary, take the chunk that ends there.
            let prefix = cursor.slice(&range.start, Bias::Left);
            if let Some(chunk) = cursor.item() {
                middle.push_str(
                    chunk
                        .as_str()
                        .get(..range.start - *cursor.start())
                        .unwrap_or(""),
                );
            }
            middle.push_str(text);
            // Bias::Right: when `end` sits on a chunk boundary, take the chunk that starts there.
            cursor.seek_forward(&range.end, Bias::Right);
            if let Some(chunk) = cursor.item() {
                middle.push_str(
                    chunk
                        .as_str()
                        .get(range.end - *cursor.start()..)
                        .unwrap_or(""),
                );
                cursor.next();
            }
            (prefix, cursor.suffix())
        };
        new.extend(chunk::split_into_chunks(&middle).map(Chunk::new), ());
        new.append(suffix, ());
        self.chunks = new;
    }

    /// Adds `text` at the end, merged into the last chunk as [`Rope::replace`] does.
    pub fn push(&mut self, text: &str) {
        let len = self.len();
        // `len..len` is always a valid range.
        self.replace_checked(len..len, text);
    }

    /// Appends `other` by linking trees (O(log n)); the two edge chunks are not merged.
    pub fn append(&mut self, other: Rope) {
        self.chunks.append(other.chunks, ());
    }

    /// The text of `range` as a new rope. The range is first clipped ([`Rope::clip_range`]).
    pub fn slice(&self, range: Range<usize>) -> Rope {
        let range = self.clip_range(range);
        let mut chunks = SumTree::new(());
        let mut cursor = self.chunks.cursor::<usize>(());
        cursor.seek(&range.start, Bias::Right);
        if let Some(chunk) = cursor.item() {
            let start = *cursor.start();
            let piece = chunk
                .as_str()
                .get(range.start - start..(range.end - start).min(chunk.len()))
                .unwrap_or("");
            if !piece.is_empty() {
                chunks.push(Chunk::new(piece), ());
            }
            if range.end > cursor.end() {
                cursor.next();
                chunks.append(cursor.slice(&range.end, Bias::Right), ());
                if let Some(chunk) = cursor.item() {
                    let piece = chunk
                        .as_str()
                        .get(..range.end - *cursor.start())
                        .unwrap_or("");
                    if !piece.is_empty() {
                        chunks.push(Chunk::new(piece), ());
                    }
                }
            }
        }
        Rope { chunks }
    }

    /// The text of `range` as `&str` pieces, in order, none empty. The range is first clipped
    /// ([`Rope::clip_range`]).
    pub fn chunks_in_range(&self, range: Range<usize>) -> Chunks<'_> {
        Chunks::new(&self.chunks, self.clip_range(range), false)
    }

    /// The pieces of [`Rope::chunks_in_range`], last first.
    pub fn reversed_chunks_in_range(&self, range: Range<usize>) -> Chunks<'_> {
        Chunks::new(&self.chunks, self.clip_range(range), true)
    }

    /// The whole text as `&str` pieces, in order.
    pub fn chunks(&self) -> Chunks<'_> {
        self.chunks_in_range(0..self.len())
    }

    /// Bytes of `range`; unlike the `str` views, the bounds may fall inside a char. A bound past
    /// the end means the end, and a reversed range is empty.
    pub fn bytes_in_range(&self, range: Range<usize>) -> Bytes<'_> {
        let end = range.end.min(self.len());
        Bytes::new(&self.chunks, range.start.min(end)..end)
    }

    /// Chars from `offset` to the end; a mid-char offset counts as the start of its char.
    pub fn chars_at(&self, offset: usize) -> impl Iterator<Item = char> + '_ {
        let offset = self.clip_offset(offset, Bias::Left);
        self.chunks_in_range(offset..self.len())
            .flat_map(str::chars)
    }

    /// Chars before `offset`, nearest first; a mid-char offset counts as the start of its char.
    pub fn reversed_chars_at(&self, offset: usize) -> impl Iterator<Item = char> + '_ {
        let offset = self.clip_offset(offset, Bias::Left);
        self.reversed_chunks_in_range(0..offset)
            .flat_map(|chunk| chunk.chars().rev())
    }

    /// Byte length of `row` without its `\n`; 0 past the last row.
    pub fn line_len(&self, row: u32) -> u32 {
        let start = self.point_to_offset(Point::new(row, 0));
        let end = self.point_to_offset(Point::new(row, u32::MAX));
        u32::try_from(end.saturating_sub(start)).unwrap_or(u32::MAX)
    }

    /// UTF-16 length of `row` without its `\n`; 0 past the last row.
    pub fn line_len_utf16(&self, row: u32) -> u32 {
        if row > self.max_point().row {
            return 0;
        }
        let end = self.point_to_offset(Point::new(row, u32::MAX));
        self.offset_to_point_utf16(end).column
    }

    /// Whether `offset` is within the text and not inside a char (`len` is a boundary).
    pub fn is_char_boundary(&self, offset: usize) -> bool {
        offset <= self.len() && self.clip_offset(offset, Bias::Left) == offset
    }

    // ---- conversions: each is one seek on the summary, O(log n) ----

    /// The [`Point`] of a byte offset; past the end gives [`Rope::max_point`]. A mid-char offset
    /// keeps its byte column.
    pub fn offset_to_point(&self, offset: usize) -> Point {
        let mut cursor = self.chunks.cursor::<Dimensions<usize, Point>>(());
        cursor.seek(&offset, Bias::Right);
        let Dimensions(start, point, ()) = *cursor.start();
        match cursor.item() {
            Some(chunk) => point.advance(chunk.offset_to_point(offset - start)),
            None => point,
        }
    }

    /// The byte offset of a [`Point`]. A column past its row's end means the row's end (before
    /// its `\n`); a row past the last means the end of the text.
    pub fn point_to_offset(&self, point: Point) -> usize {
        let mut cursor = self.chunks.cursor::<Dimensions<Point, usize>>(());
        cursor.seek(&point, Bias::Right);
        let Dimensions(start, offset, ()) = *cursor.start();
        match cursor.item() {
            Some(chunk) => offset + chunk.point_to_offset(point.since(start)),
            None => offset,
        }
    }

    /// The [`PointUtf16`] of a byte offset; a mid-char offset counts as the start of its char.
    pub fn offset_to_point_utf16(&self, offset: usize) -> PointUtf16 {
        let mut cursor = self.chunks.cursor::<Dimensions<usize, PointUtf16>>(());
        cursor.seek(&offset, Bias::Right);
        let Dimensions(start, point, ()) = *cursor.start();
        match cursor.item() {
            Some(chunk) => point.advance(chunk.offset_to_point_utf16(offset - start)),
            None => point,
        }
    }

    /// The byte offset of a [`PointUtf16`], clamped as [`Rope::point_to_offset`] clamps. A column
    /// inside a surrogate pair maps to the start of that char (clips left).
    pub fn point_utf16_to_offset(&self, point: PointUtf16) -> usize {
        let mut cursor = self.chunks.cursor::<Dimensions<PointUtf16, usize>>(());
        cursor.seek(&point, Bias::Right);
        let Dimensions(start, offset, ()) = *cursor.start();
        match cursor.item() {
            Some(chunk) => offset + chunk.point_utf16_to_offset(point.since(start)),
            None => offset,
        }
    }

    /// UTF-16 code units before a byte offset; a mid-char offset counts as the start of its char.
    pub fn offset_to_offset_utf16(&self, offset: usize) -> OffsetUtf16 {
        let mut cursor = self.chunks.cursor::<Dimensions<usize, OffsetUtf16>>(());
        cursor.seek(&offset, Bias::Right);
        let Dimensions(start, utf16, ()) = *cursor.start();
        match cursor.item() {
            Some(chunk) => OffsetUtf16(utf16.0 + chunk.offset_to_offset_utf16(offset - start).0),
            None => utf16,
        }
    }

    /// The byte offset after `target` UTF-16 code units (the end if there are fewer). A target
    /// inside a surrogate pair maps to the start of that char.
    pub fn offset_utf16_to_offset(&self, target: OffsetUtf16) -> usize {
        let mut cursor = self.chunks.cursor::<Dimensions<OffsetUtf16, usize>>(());
        cursor.seek(&target, Bias::Right);
        let Dimensions(start, offset, ()) = *cursor.start();
        match cursor.item() {
            Some(chunk) => offset + chunk.offset_utf16_to_offset(OffsetUtf16(target.0 - start.0)),
            None => offset,
        }
    }

    /// Number of chars before `offset`; a mid-char offset counts as the start of its char.
    pub fn offset_to_chars(&self, offset: usize) -> usize {
        let mut cursor = self.chunks.cursor::<Dimensions<usize, CharCount>>(());
        cursor.seek(&offset, Bias::Right);
        let Dimensions(start, chars, ()) = *cursor.start();
        match cursor.item() {
            Some(chunk) => chars.0 + chunk.offset_to_chars(offset - start),
            None => chars.0,
        }
    }

    /// Byte offset of the `n`-th char (the end if there are fewer).
    pub fn chars_to_offset(&self, n: usize) -> usize {
        let mut cursor = self.chunks.cursor::<Dimensions<CharCount, usize>>(());
        cursor.seek(&CharCount(n), Bias::Right);
        let Dimensions(start, offset, ()) = *cursor.start();
        match cursor.item() {
            Some(chunk) => offset + chunk.chars_to_offset(n - start.0),
            None => offset,
        }
    }

    /// [`Rope::point_to_offset`], then [`Rope::offset_to_point_utf16`].
    pub fn point_to_point_utf16(&self, point: Point) -> PointUtf16 {
        self.offset_to_point_utf16(self.point_to_offset(point))
    }

    /// [`Rope::point_utf16_to_offset`], then [`Rope::offset_to_point`].
    pub fn point_utf16_to_point(&self, point: PointUtf16) -> Point {
        self.offset_to_point(self.point_utf16_to_offset(point))
    }

    /// Moves `offset` to a char boundary: the start of its char (`Left`) or the end (`Right`); past
    /// the end gives `len`.
    pub fn clip_offset(&self, offset: usize, bias: Bias) -> usize {
        let mut cursor = self.chunks.cursor::<usize>(());
        cursor.seek(&offset, Bias::Right);
        match cursor.item() {
            Some(chunk) => {
                let start = *cursor.start();
                start + chunk.clip(offset - start, bias)
            }
            None => self.len(),
        }
    }

    /// Whether `range` may be edited: in order, within the text, both bounds on char boundaries.
    pub fn check_range(&self, range: Range<usize>) -> Result<(), RangeError> {
        let len = self.len();
        if range.start > range.end {
            return Err(RangeError::Reversed {
                start: range.start,
                end: range.end,
            });
        }
        if range.end > len {
            return Err(RangeError::PastEnd {
                end: range.end,
                len,
            });
        }
        for offset in [range.start, range.end] {
            if !self.is_char_boundary(offset) {
                return Err(RangeError::InsideChar { offset });
            }
        }
        Ok(())
    }

    /// `range` made safe for the rope's reads (`str` views and slices): both bounds within the text,
    /// `start <= end`, and both on char boundaries. A bound past the end means the end; a reversed
    /// range is empty at its (clipped) start; a start inside a char moves to the start of its
    /// char and an end inside a char to the end of its char, so a range that cuts a char covers
    /// it whole. Every read that takes a byte range of chars uses this first; edits do not
    /// ([`Rope::replace`] refuses such a range).
    pub fn clip_range(&self, range: Range<usize>) -> Range<usize> {
        let start = self.clip_offset(range.start, Bias::Left);
        if range.end <= range.start {
            return start..start;
        }
        // `end > range.start >= start`, so the range stays in order.
        start..self.clip_offset(range.end, Bias::Right)
    }

    /// Clamps to the text and to the row, then moves the column to a char boundary.
    pub fn clip_point(&self, point: Point, bias: Bias) -> Point {
        if point.row > self.max_point().row {
            return self.max_point();
        }
        let offset = self.clip_offset(self.point_to_offset(point), bias);
        self.offset_to_point(offset)
    }

    /// Clamps to the text and to the row; a column inside a surrogate pair goes to the start
    /// (`Left`) or the end (`Right`) of that char.
    pub fn clip_point_utf16(&self, point: PointUtf16, bias: Bias) -> PointUtf16 {
        if point.row > self.max_point().row {
            return self.max_point_utf16();
        }
        let offset = self.point_utf16_to_offset(point);
        let found = self.offset_to_point_utf16(offset);
        if bias == Bias::Right && found.column < point.column {
            let row_end = self.point_to_offset(Point::new(point.row, u32::MAX));
            if offset < row_end {
                return self.offset_to_point_utf16(self.clip_offset(offset + 1, Bias::Right));
            }
        }
        found
    }
}

/// Why [`Rope::replace`] refused a range. The rope is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeError {
    /// `start > end`.
    Reversed {
        /// The range's start.
        start: usize,
        /// The range's end, before its start.
        end: usize,
    },
    /// The range ends past the end of the text.
    PastEnd {
        /// The range's end.
        end: usize,
        /// The text's length in bytes.
        len: usize,
    },
    /// A bound falls inside a char.
    InsideChar {
        /// The bound, a byte offset.
        offset: usize,
    },
}

impl fmt::Display for RangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RangeError::Reversed { start, end } => {
                write!(f, "the range {start}..{end} ends before it starts")
            }
            RangeError::PastEnd { end, len } => {
                write!(
                    f,
                    "the range ends at {end}, past the end of the text ({len} bytes)"
                )
            }
            RangeError::InsideChar { offset } => {
                write!(f, "the range's bound {offset} falls inside a char")
            }
        }
    }
}

impl std::error::Error for RangeError {}

impl From<&str> for Rope {
    fn from(text: &str) -> Self {
        Rope::from_str(text)
    }
}

impl fmt::Display for Rope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.chunks().try_for_each(|chunk| f.write_str(chunk))
    }
}

impl fmt::Debug for Rope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.to_string(), f)
    }
}

impl PartialEq for Rope {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .bytes_in_range(0..self.len())
                .eq(other.bytes_in_range(0..other.len()))
    }
}

impl Eq for Rope {}

// §1: every public core type is Send + Sync.
const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Rope>();
    assert_send_sync::<CancelFlag>();
    assert_send_sync::<TextSummary>();
};
