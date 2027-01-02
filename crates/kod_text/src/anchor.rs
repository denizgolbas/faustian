//! `Anchor`: a position that survives edits.

use kod_rope::{Bias, Point, PointUtf16};

use crate::buffer::BufferSnapshot;
use crate::clock::OpId;

/// A position tied to a character instead of a number.
///
/// An anchor names one byte of one insertion (`insertion`, `offset`) and a side:
/// - `Bias::Left`: the anchor sits right **after** the character that ends at `offset`. Text
///   inserted at the anchor's position lands after the anchor.
/// - `Bias::Right`: the anchor sits right **before** the character that starts at `offset`. Text
///   inserted at the anchor's position lands before the anchor.
///
/// When its character is deleted the anchor stays at the place where the character was (the
/// tombstone keeps it). Anchors are plain data: they stay valid in every later snapshot of the
/// buffer, and in any buffer that replays the same operations.
///
/// **An anchor does not know which buffer it belongs to.** That is what lets it work in a replayed
/// copy, and it is also a trap: an anchor resolved in an unrelated buffer is caught only if that
/// buffer has no text at the anchor's insertion and offset. Anchors into the base text of one
/// file resolve "successfully" in any other file that is long enough. Keep anchors next to their
/// buffer, and use [`BufferSnapshot::try_resolve`] for any anchor that was stored or sent.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Anchor {
    pub(crate) insertion: OpId,
    pub(crate) offset: u32,
    pub(crate) bias: Bias,
}

impl Anchor {
    /// The start of the text, whatever is inserted there.
    pub const MIN: Anchor = Anchor {
        insertion: OpId::MIN,
        offset: 0,
        bias: Bias::Left,
    };

    /// The end of the text, whatever is inserted there.
    pub const MAX: Anchor = Anchor {
        insertion: OpId::MAX,
        offset: u32::MAX,
        bias: Bias::Right,
    };

    /// The operation whose text the anchor is tied to.
    pub fn insertion(&self) -> OpId {
        self.insertion
    }

    /// The byte offset inside that operation's text.
    pub fn offset(&self) -> u32 {
        self.offset
    }

    /// Which side of the position the anchor keeps to (see [`Anchor`]).
    pub fn bias(&self) -> Bias {
        self.bias
    }
}

/// Anything that names a byte offset in a snapshot.
pub trait ToOffset {
    /// The byte offset, for reading: a position the text does not have is clipped to one it has
    /// (past the end means the end; a foreign anchor, see [`BufferSnapshot::resolve`]).
    fn to_offset(&self, snapshot: &BufferSnapshot) -> usize;

    /// The byte offset, for writing: nothing is clipped. `None` when the position does not name
    /// a place in this text as it is: a [`Point`] past the end of its row or of the text, a
    /// [`PointUtf16`] inside a surrogate pair, an [`Anchor`] this buffer has no text for.
    ///
    /// A plain offset is given back as it is, also past the end or inside a char; the edit that
    /// uses it checks the range ([`kod_rope::Rope::check_range`]).
    fn to_edit_offset(&self, snapshot: &BufferSnapshot) -> Option<usize>;
}

/// Anything that names a (row, byte column) in a snapshot.
pub trait ToPoint {
    /// The point; a position the text does not have is clipped to one it has.
    fn to_point(&self, snapshot: &BufferSnapshot) -> Point;
}

impl ToOffset for usize {
    fn to_offset(&self, snapshot: &BufferSnapshot) -> usize {
        (*self).min(snapshot.len())
    }

    fn to_edit_offset(&self, _: &BufferSnapshot) -> Option<usize> {
        Some(*self)
    }
}

impl ToOffset for Point {
    fn to_offset(&self, snapshot: &BufferSnapshot) -> usize {
        snapshot.rope().point_to_offset(*self)
    }

    /// A column inside a char gives that (mid-char) offset, which the edit then refuses.
    fn to_edit_offset(&self, snapshot: &BufferSnapshot) -> Option<usize> {
        let rope = snapshot.rope();
        let offset = rope.point_to_offset(*self);
        (rope.offset_to_point(offset) == *self).then_some(offset)
    }
}

impl ToOffset for PointUtf16 {
    fn to_offset(&self, snapshot: &BufferSnapshot) -> usize {
        snapshot.rope().point_utf16_to_offset(*self)
    }

    fn to_edit_offset(&self, snapshot: &BufferSnapshot) -> Option<usize> {
        let rope = snapshot.rope();
        let offset = rope.point_utf16_to_offset(*self);
        (rope.offset_to_point_utf16(offset) == *self).then_some(offset)
    }
}

impl ToOffset for Anchor {
    fn to_offset(&self, snapshot: &BufferSnapshot) -> usize {
        snapshot.resolve(self)
    }

    fn to_edit_offset(&self, snapshot: &BufferSnapshot) -> Option<usize> {
        snapshot.try_resolve(self)
    }
}

impl<T: ToOffset> ToOffset for &T {
    fn to_offset(&self, snapshot: &BufferSnapshot) -> usize {
        (*self).to_offset(snapshot)
    }

    fn to_edit_offset(&self, snapshot: &BufferSnapshot) -> Option<usize> {
        (*self).to_edit_offset(snapshot)
    }
}

impl ToPoint for usize {
    fn to_point(&self, snapshot: &BufferSnapshot) -> Point {
        snapshot.rope().offset_to_point(*self)
    }
}

impl ToPoint for Point {
    fn to_point(&self, snapshot: &BufferSnapshot) -> Point {
        snapshot.rope().clip_point(*self, Bias::Left)
    }
}

impl ToPoint for Anchor {
    fn to_point(&self, snapshot: &BufferSnapshot) -> Point {
        snapshot.rope().offset_to_point(snapshot.resolve(self))
    }
}
