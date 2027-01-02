//! A rope leaf: up to `CHUNK_MAX` bytes of UTF-8 inline, plus bitmaps that answer
//! in-chunk conversions with popcounts instead of a scan.

use std::cmp::min;

use kod_sum_tree::{Bias, Item};

use crate::summary::{OffsetUtf16, Point, PointUtf16, TextSummary};

/// No chunk holds more bytes than this. A chunk never splits a char.
///
/// 1024 by default (z10zfo; 256 before, see plan/p0/s4-editor-cekirdegi.md §5.2). ED-S4-03
/// measures other sizes by building with the environment variable `KOD_ROPE_CHUNK_MAX` set (a
/// multiple of 64, 64..=4096); cargo rebuilds when it changes.
// A wrong `KOD_ROPE_CHUNK_MAX` stops the build (const evaluation), never a running program.
#[allow(clippy::panic)]
pub const CHUNK_MAX: usize = match option_env!("KOD_ROPE_CHUNK_MAX") {
    None => 1024,
    Some(text) => match usize::from_str_radix(text, 10) {
        Ok(n) => n,
        Err(_) => panic!("KOD_ROPE_CHUNK_MAX must be a decimal number"),
    },
};
/// The rope tries to keep chunks at least this full (except at the edges of the text).
pub const CHUNK_MIN: usize = CHUNK_MAX / 2;

const WORDS: usize = CHUNK_MAX / 64;
const _: () = assert!(
    CHUNK_MAX.is_multiple_of(64) && CHUNK_MAX >= 64 && CHUNK_MAX <= 4096,
    "KOD_ROPE_CHUNK_MAX must be a multiple of 64 in 64..=4096"
);

/// One bit per byte of a chunk. Positions are below `CHUNK_MAX`; reads past it find no bit and
/// writes past it are dropped, so no position can panic.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Bits([u64; WORDS]);

impl Bits {
    /// Word `w`, or no bits past the end.
    fn word(&self, w: usize) -> u64 {
        self.0.get(w).copied().unwrap_or(0)
    }

    fn set(&mut self, i: usize) {
        if let Some(word) = self.0.get_mut(i / 64) {
            *word |= 1 << (i % 64);
        }
    }

    fn get(&self, i: usize) -> bool {
        (self.word(i / 64) >> (i % 64)) & 1 == 1
    }

    #[cfg_attr(not(feature = "wide-bits"), allow(dead_code))]
    fn is_empty(&self) -> bool {
        self.0 == [0; WORDS]
    }

    /// Number of set bits strictly below `i` (`i <= CHUNK_MAX`).
    fn rank(&self, i: usize) -> usize {
        let (w, b) = (i / 64, i % 64);
        let mut n: u32 = self.0.iter().take(w).map(|x| x.count_ones()).sum();
        if b > 0 {
            n += (self.word(w) & ((1u64 << b) - 1)).count_ones();
        }
        n as usize
    }

    /// Position of the `n`-th set bit, counting from 0.
    fn select(&self, mut n: usize) -> Option<usize> {
        for (k, &word) in self.0.iter().enumerate() {
            let ones = word.count_ones() as usize;
            if n < ones {
                let mut w = word;
                for _ in 0..n {
                    w &= w - 1;
                }
                return Some(k * 64 + w.trailing_zeros() as usize);
            }
            n -= ones;
        }
        None
    }

    /// Highest set bit strictly below `i`.
    fn prev(&self, i: usize) -> Option<usize> {
        let (mut w, b) = (i / 64, i % 64);
        if b > 0 {
            let m = self.word(w) & ((1u64 << b) - 1);
            if m != 0 {
                return Some(w * 64 + 63 - m.leading_zeros() as usize);
            }
        }
        while w > 0 {
            w -= 1;
            let word = self.word(w);
            if word != 0 {
                return Some(w * 64 + 63 - word.leading_zeros() as usize);
            }
        }
        None
    }

    /// Lowest set bit at or above `i`.
    fn next(&self, i: usize) -> Option<usize> {
        if i >= CHUNK_MAX {
            return None;
        }
        let w = i / 64;
        let m = self.word(w) & (!0u64 << (i % 64));
        if m != 0 {
            return Some(w * 64 + m.trailing_zeros() as usize);
        }
        (w + 1..WORDS)
            .find(|&k| self.word(k) != 0)
            .map(|k| k * 64 + self.word(k).trailing_zeros() as usize)
    }
}

/// A leaf of the rope, as the tree stores it: the [`ChunkData`] inline (default), or behind a
/// `Box` with the `boxed-chunks` feature (ED-S4-03 measures both). Derefs to [`ChunkData`].
#[derive(Clone)]
pub struct Chunk(
    #[cfg(not(feature = "boxed-chunks"))] ChunkData,
    #[cfg(feature = "boxed-chunks")] Box<ChunkData>,
);

impl Chunk {
    pub(crate) fn new(text: &str) -> Self {
        // `into` is the identity inline and boxes with `boxed-chunks`.
        #[allow(clippy::useless_conversion)]
        Chunk(ChunkData::new(text).into())
    }
}

impl std::ops::Deref for Chunk {
    type Target = ChunkData;

    fn deref(&self) -> &ChunkData {
        &self.0
    }
}

impl std::fmt::Debug for Chunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Chunk").field(&self.as_str()).finish()
    }
}

/// The bytes and bitmaps of one chunk. All offsets in its methods are local to it (`0..=len`).
#[derive(Clone)]
pub struct ChunkData {
    bytes: [u8; CHUNK_MAX],
    len: u16,
    /// Bit i: byte i starts a char.
    chars: Bits,
    /// Bit i: byte i is `\n`.
    newlines: Bits,
    /// Bit i: byte i starts a 4-byte char (two UTF-16 code units). Feature `wide-bits` only.
    #[cfg(feature = "wide-bits")]
    wide: Bits,
    /// Number of 4-byte chars; their positions are found by a scan. The default since z10zfo: it
    /// saves `CHUNK_MAX / 8` bytes per chunk (ED-S4-03's memory box, plan/p0/s4-editor-cekirdegi.md §5.2).
    #[cfg(not(feature = "wide-bits"))]
    wide: u16,
}

impl ChunkData {
    fn new(text: &str) -> Self {
        // Not an input path: every caller cuts its text with `split_with_max` first. A longer text
        // is a bug in this crate, and keeping only a prefix could cut a char, which `as_str`
        // trusts not to happen; so it stops here.
        assert!(
            text.len() <= CHUNK_MAX,
            "chunk overflow: {} bytes",
            text.len()
        );
        let mut chunk = ChunkData {
            bytes: [0; CHUNK_MAX],
            len: text.len() as u16,
            chars: Bits::default(),
            newlines: Bits::default(),
            wide: Default::default(),
        };
        if let Some(bytes) = chunk.bytes.get_mut(..text.len()) {
            bytes.copy_from_slice(text.as_bytes());
        }
        for (i, &b) in text.as_bytes().iter().enumerate() {
            // UTF-8 continuation bytes are 0b10xx_xxxx; everything else starts a char.
            if (b as i8) >= -0x40 {
                chunk.chars.set(i);
            }
            if b == b'\n' {
                chunk.newlines.set(i);
            }
            if b >= 0xF0 {
                #[cfg(feature = "wide-bits")]
                chunk.wide.set(i);
                #[cfg(not(feature = "wide-bits"))]
                {
                    chunk.wide += 1;
                }
            }
        }
        chunk
    }

    /// Length in bytes, at most `CHUNK_MAX`.
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether the chunk holds no text (only an empty rope's edge can be empty).
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The chunk's text.
    pub fn as_str(&self) -> &str {
        // SAFETY: `bytes[..len]` is copied from a `&str` in `Chunk::new` and never mutated after.
        unsafe { std::str::from_utf8_unchecked(self.as_bytes()) }
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        // `len <= CHUNK_MAX` since `new`, so this is never the empty fallback.
        self.bytes.get(..self.len()).unwrap_or_default()
    }

    pub(crate) fn is_char_boundary(&self, o: usize) -> bool {
        o == self.len() || (o < self.len() && self.chars.get(o))
    }

    pub(crate) fn clip(&self, o: usize, bias: Bias) -> usize {
        let o = min(o, self.len());
        if self.is_char_boundary(o) {
            return o;
        }
        match bias {
            Bias::Left => self.chars.prev(o).unwrap_or(0),
            Bias::Right => self.chars.next(o).unwrap_or(self.len()),
        }
    }

    /// Whether the chunk holds a 4-byte char.
    fn has_wide(&self) -> bool {
        #[cfg(feature = "wide-bits")]
        return !self.wide.is_empty();
        #[cfg(not(feature = "wide-bits"))]
        return self.wide != 0;
    }

    /// Number of 4-byte chars starting below `i`.
    fn wide_rank(&self, i: usize) -> usize {
        #[cfg(feature = "wide-bits")]
        return self.wide.rank(i);
        #[cfg(not(feature = "wide-bits"))]
        return if self.wide == 0 {
            0
        } else {
            self.as_bytes()
                .iter()
                .take(i)
                .filter(|&&b| b >= 0xF0)
                .count()
        };
    }

    /// UTF-16 code units in `a..b`; both are char boundaries.
    fn utf16_between(&self, a: usize, b: usize) -> usize {
        (self.chars.rank(b) - self.chars.rank(a)) + (self.wide_rank(b) - self.wide_rank(a))
    }

    /// Start of local row `row`, or `None` if the chunk has fewer rows.
    fn row_start(&self, row: u32) -> Option<usize> {
        if row == 0 {
            Some(0)
        } else {
            self.newlines.select(row as usize - 1).map(|nl| nl + 1)
        }
    }

    /// End of the row that starts at `start` (the `\n`, or the chunk end).
    fn row_end(&self, start: usize) -> usize {
        self.newlines.next(start).unwrap_or(self.len())
    }

    fn row_start_of(&self, o: usize) -> usize {
        self.newlines.prev(o).map_or(0, |nl| nl + 1)
    }

    pub(crate) fn offset_to_point(&self, o: usize) -> Point {
        let o = min(o, self.len());
        Point::new(
            self.newlines.rank(o) as u32,
            (o - self.row_start_of(o)) as u32,
        )
    }

    /// Clamps the column to the row end; past the last row gives the chunk end.
    pub(crate) fn point_to_offset(&self, p: Point) -> usize {
        match self.row_start(p.row) {
            Some(start) => min(start + p.column as usize, self.row_end(start)),
            None => self.len(),
        }
    }

    /// A mid-char offset counts as the start of its char.
    pub(crate) fn offset_to_point_utf16(&self, o: usize) -> PointUtf16 {
        let o = self.clip(o, Bias::Left);
        let start = self.row_start_of(o);
        PointUtf16::new(
            self.newlines.rank(o) as u32,
            self.utf16_between(start, o) as u32,
        )
    }

    /// Clamps to the row end; a column inside a surrogate pair gives the start of that char.
    pub(crate) fn point_utf16_to_offset(&self, p: PointUtf16) -> usize {
        let Some(start) = self.row_start(p.row) else {
            return self.len();
        };
        let end = self.row_end(start);
        let column = p.column as usize;
        if !self.has_wide() {
            // No surrogate pairs: UTF-16 units are chars.
            let target = self.chars.rank(start) + column;
            if target >= self.chars.rank(end) {
                end
            } else {
                self.chars.select(target).unwrap_or(end)
            }
        } else {
            let mut offset = start;
            let mut units = 0;
            for ch in self.as_str().get(start..end).unwrap_or("").chars() {
                units += ch.len_utf16();
                if units > column {
                    break;
                }
                offset += ch.len_utf8();
            }
            offset
        }
    }

    pub(crate) fn offset_to_offset_utf16(&self, o: usize) -> OffsetUtf16 {
        let o = self.clip(o, Bias::Left);
        OffsetUtf16(self.chars.rank(o) + self.wide_rank(o))
    }

    /// A target inside a surrogate pair gives the start of that char.
    pub(crate) fn offset_utf16_to_offset(&self, target: OffsetUtf16) -> usize {
        if !self.has_wide() {
            return self.chars_to_offset(target.0);
        }
        let mut offset = 0;
        let mut units = 0;
        for ch in self.as_str().chars() {
            units += ch.len_utf16();
            if units > target.0 {
                break;
            }
            offset += ch.len_utf8();
        }
        offset
    }

    /// Chars before `o`; a mid-char offset counts as the start of its char.
    pub(crate) fn offset_to_chars(&self, o: usize) -> usize {
        self.chars.rank(self.clip(o, Bias::Left))
    }

    pub(crate) fn chars_to_offset(&self, n: usize) -> usize {
        self.chars.select(n).unwrap_or(self.len())
    }

    pub(crate) fn compute_summary(&self) -> TextSummary {
        let len = self.len();
        let chars = self.chars.rank(len);
        let first_end = self.row_end(0);
        let last_start = self.row_start_of(len);
        let mut s = TextSummary {
            len,
            chars,
            len_utf16: OffsetUtf16(chars + self.wide_rank(len)),
            lines: self.offset_to_point(len),
            first_line_chars: self.chars.rank(first_end) as u32,
            last_line_chars: (chars - self.chars.rank(last_start)) as u32,
            last_line_len_utf16: self.utf16_between(last_start, len) as u32,
            longest_row: 0,
            longest_row_chars: 0,
        };
        let mut start = 0;
        let mut row = 0;
        loop {
            let end = self.row_end(start);
            let row_chars = (self.chars.rank(end) - self.chars.rank(start)) as u32;
            if row_chars > s.longest_row_chars {
                s.longest_row = row;
                s.longest_row_chars = row_chars;
            }
            if end >= len {
                break;
            }
            start = end + 1;
            row += 1;
        }
        s
    }
}

impl Item for Chunk {
    type Summary = TextSummary;

    fn summary(&self, _: ()) -> TextSummary {
        self.compute_summary()
    }
}

/// Splits `text` into pieces of at most `CHUNK_MAX` bytes at char boundaries, as even as possible,
/// so that every piece of a long text is at least about `CHUNK_MAX / 2` bytes.
pub(crate) fn split_into_chunks(text: &str) -> impl Iterator<Item = &str> {
    split_with_max(text, CHUNK_MAX)
}

pub(crate) fn split_with_max(text: &str, max: usize) -> impl Iterator<Item = &str> {
    debug_assert!((4..=CHUNK_MAX).contains(&max));
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut cut = if rest.len() <= max {
            rest.len()
        } else {
            let pieces = rest.len().div_ceil(max);
            rest.len().div_ceil(pieces)
        };
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        if cut == 0 {
            // The first char straddles the cut (only possible for tiny `max`): take it whole.
            // It fits, since `max >= 4`.
            cut = rest.chars().next().map_or(rest.len(), char::len_utf8);
        }
        let (piece, tail) = rest.split_at(cut);
        rest = tail;
        Some(piece)
    })
}

#[cfg(test)]
mod split_tests {
    use super::split_with_max;

    #[test]
    fn never_yields_empty_pieces() {
        // max 4, "😀a": the even cut (3) backs up to 0; the first char must still be taken.
        let pieces: Vec<&str> = split_with_max("😀a", 4).collect();
        assert_eq!(pieces, ["😀", "a"]);
        for max in 4..=32 {
            let text = "😀€éa\n".repeat(50);
            let pieces: Vec<&str> = split_with_max(&text, max).collect();
            assert!(pieces.iter().all(|p| !p.is_empty() && p.len() <= max));
            assert_eq!(pieces.concat(), text);
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{Bits, CHUNK_MAX, ChunkData};

    #[test]
    fn the_default_is_1024_bytes_without_the_4_byte_char_bitmap() {
        // z10zfo: 1024 unless a build sets KOD_ROPE_CHUNK_MAX (s4-kod's per-size jobs do).
        if option_env!("KOD_ROPE_CHUNK_MAX").is_none() {
            assert_eq!(CHUNK_MAX, 1024);
        }
        // The bytes and two bitmaps (chars, newlines) always; the third (4-byte chars) only with
        // wide-bits. Without it the chunk is at least CHUNK_MAX / 8 bytes smaller.
        let bitmaps = if cfg!(feature = "wide-bits") { 3 } else { 2 };
        let floor = CHUNK_MAX + bitmaps * std::mem::size_of::<Bits>();
        let size = std::mem::size_of::<ChunkData>();
        assert!(
            (floor..floor + 16).contains(&size),
            "ChunkData is {size} B; {bitmaps} bitmaps at CHUNK_MAX {CHUNK_MAX} need {floor} B"
        );
    }
}
