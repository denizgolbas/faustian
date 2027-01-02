//! Iterators over a byte range of a rope.

use std::ops::Range;

use kod_sum_tree::{Bias, Cursor, SumTree};

use crate::chunk::Chunk;

/// Walks the chunks overlapping a byte range, forwards or backwards, and yields each chunk with
/// the local byte range inside it (never empty).
struct RawChunks<'a> {
    cursor: Cursor<'a, 'static, Chunk, usize>,
    range: Range<usize>,
    reversed: bool,
    done: bool,
}

impl<'a> RawChunks<'a> {
    fn new(tree: &'a SumTree<Chunk>, range: Range<usize>, reversed: bool) -> Self {
        // The rope clips its ranges before they get here; clamp again so no range can panic.
        let end = range.end.min(tree.summary().len);
        let range = range.start.min(end)..end;
        let mut cursor = tree.cursor::<usize>(());
        if reversed {
            cursor.seek(&range.end, Bias::Left);
        } else {
            cursor.seek(&range.start, Bias::Right);
        }
        RawChunks {
            cursor,
            range,
            reversed,
            done: false,
        }
    }
}

impl<'a> Iterator for RawChunks<'a> {
    type Item = (&'a Chunk, Range<usize>);

    fn next(&mut self) -> Option<Self::Item> {
        while !self.done {
            let chunk = self.cursor.item()?;
            let start = *self.cursor.start();
            let end = start + chunk.len();
            if self.reversed {
                if end <= self.range.start {
                    return None;
                }
                if start == 0 {
                    self.done = true;
                } else {
                    self.cursor.prev();
                }
            } else {
                if start >= self.range.end {
                    return None;
                }
                self.cursor.next();
            }
            let local = self.range.start.saturating_sub(start)..self.range.end.min(end) - start;
            if !local.is_empty() {
                return Some((chunk, local));
            }
        }
        None
    }
}

/// `&str` pieces of a byte range, none empty ([`crate::Rope::chunks_in_range`]). The rope gives it a
/// range on char boundaries ([`crate::Rope::clip_range`]).
pub struct Chunks<'a>(RawChunks<'a>);

impl<'a> Chunks<'a> {
    pub(crate) fn new(tree: &'a SumTree<Chunk>, range: Range<usize>, reversed: bool) -> Self {
        Chunks(RawChunks::new(tree, range, reversed))
    }
}

impl<'a> Iterator for Chunks<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        loop {
            let (chunk, local) = self.0.next()?;
            // Always `Some`: the range is on char boundaries and inside the chunk.
            if let Some(piece) = chunk.as_str().get(local) {
                return Some(piece);
            }
        }
    }
}

/// Bytes of a byte range, whose bounds may fall inside a char ([`crate::Rope::bytes_in_range`]).
pub struct Bytes<'a> {
    chunks: RawChunks<'a>,
    current: std::slice::Iter<'a, u8>,
}

impl<'a> Bytes<'a> {
    pub(crate) fn new(tree: &'a SumTree<Chunk>, range: Range<usize>) -> Self {
        Bytes {
            chunks: RawChunks::new(tree, range, false),
            current: [].iter(),
        }
    }
}

impl Iterator for Bytes<'_> {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        loop {
            if let Some(&b) = self.current.next() {
                return Some(b);
            }
            let (chunk, local) = self.chunks.next()?;
            self.current = chunk.as_bytes().get(local).unwrap_or_default().iter();
        }
    }
}
