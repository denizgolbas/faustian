//! Operations (the buffer's log) and the visible-coordinate edits they cause.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use kod_rope::RangeError;

use crate::author::AuthorId;
use crate::clock::{OpId, Version};

/// An offset into the buffer's **full** text: visible text and tombstones together, in document
/// order. Unlike a visible offset it names one exact slot between fragments, deleted or not, so an
/// operation recorded in full offsets replays to the same fragments.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct FullOffset(pub usize);

/// One entry of a buffer's log. Applying a buffer's operations in order to another buffer with the
/// same base text rebuilds the same text, tombstones, authors and anchors ([`crate::Buffer::apply`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Operation {
    /// Replaces each of `ranges` with the matching entry of `new_text`, as one operation by one
    /// author. A keystroke with 100 cursors is one `Edit` with 100 ranges.
    Edit {
        /// The operation's id.
        id: OpId,
        /// Who made it.
        author: AuthorId,
        /// The state the edit was made on. `ranges` are in that state's full offsets.
        version: Version,
        /// Sorted, not overlapping. The visible text inside a range is deleted; text that was
        /// already deleted stays as it is. The new text goes at the end of the range.
        ranges: Vec<Range<FullOffset>>,
        /// One entry per range. Anchors address the entries joined together, in order.
        new_text: Vec<Arc<str>>,
    },
    /// Undoes or redoes earlier `Edit` operations by setting their *undo counts* (ED-S4-05).
    ///
    /// An edit with an odd count is undone: the text it inserted is hidden and the text it
    /// deleted is no longer deleted by it. An even count means the edit is in force. Nothing is
    /// removed from the buffer, so any edit can be undone or redone at any time, whatever other
    /// authors did in between.
    Undo {
        /// The operation's id.
        id: OpId,
        /// Who asked for it (the user for Cmd-Z, the reviewer for a rejected hunk).
        author: AuthorId,
        /// The state the undo was made on.
        version: Version,
        /// The new count of each edit, sorted by id, no id twice. Each count is one more than the
        /// edit's count before this operation.
        counts: Vec<(OpId, u32)>,
    },
}

impl Operation {
    /// The operation's id.
    pub fn id(&self) -> OpId {
        match self {
            Operation::Edit { id, .. } | Operation::Undo { id, .. } => *id,
        }
    }

    /// Who made the operation.
    pub fn author(&self) -> AuthorId {
        match self {
            Operation::Edit { author, .. } | Operation::Undo { author, .. } => *author,
        }
    }

    /// The state the operation was made on.
    pub fn version(&self) -> Version {
        match self {
            Operation::Edit { version, .. } | Operation::Undo { version, .. } => *version,
        }
    }
}

/// One replaced range in visible byte offsets: `old` in the text before the operation, `new` in
/// the text after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit<D> {
    /// The range in the text before the operation.
    pub old: Range<D>,
    /// The range in the text after the operation.
    pub new: Range<D>,
}

/// The visible effect of one operation: its edits in document order. (Composing and inverting
/// patches is ED-M1-02.)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Patch(pub(crate) Vec<Edit<usize>>);

impl Patch {
    /// The edits, in document order.
    pub fn edits(&self) -> &[Edit<usize>] {
        &self.0
    }

    /// Whether the operation changed no visible text.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What [`crate::Buffer::edit`] and [`crate::Buffer::apply`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The operation's id.
    pub id: OpId,
    /// The change to the visible text.
    pub patch: Patch,
}

/// Why [`crate::Buffer::apply`] refused an operation. The buffer is unchanged.
///
/// `apply` takes logs that may come from disk or from another process, so every way an operation
/// can be wrong for this buffer is an error here and never a panic.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ApplyError {
    /// The operation was made on another state than the buffer's current one. The spike applies
    /// a log only in order; merging concurrent operations is out of scope.
    VersionMismatch {
        /// The buffer's state.
        buffer: Version,
        /// The state the operation was made on.
        operation: Version,
    },
    /// The operation's id is not newer than what the buffer already holds.
    StaleId {
        /// The operation's id.
        id: OpId,
    },
    /// The operation's id skips ahead. A log is one line of history, so the next operation always
    /// has the timestamp right after the buffer's last one (`expected`). Without this check one
    /// forged id near `u32::MAX` would use up the clock and make every later local edit fail.
    IdGap {
        /// The operation's id.
        id: OpId,
        /// The timestamp the next operation must have.
        expected: u32,
    },
    /// The operation's author id is not in the buffer's author table.
    UnknownAuthor {
        /// The operation's author.
        author: AuthorId,
    },
    /// The ranges are not sorted, overlap, run past the end of the full text, or do not match
    /// `new_text` in number.
    BadRanges,
    /// A range starts or ends inside a character.
    NotCharBoundary {
        /// The bound inside a character.
        offset: FullOffset,
    },
    /// The operation's new text is 4 GiB or more.
    TooLarge,
    /// The operation changes nothing: no new text, and no visible text in its ranges (ranges that
    /// cover only text that is already deleted count as nothing).
    Empty,
    /// An `Undo` names something that is not an edit of this buffer, names an edit twice or out
    /// of order, or gives a count that is not the edit's current count plus one.
    BadUndo {
        /// The first entry that does not fit.
        target: OpId,
    },
    /// A transaction is open on the buffer; it must end before a log entry can be applied.
    TransactionOpen,
    /// The buffer's own structures disagree with each other (a bug in this crate). Nothing was
    /// changed.
    Inconsistent,
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApplyError::VersionMismatch { buffer, operation } => write!(
                f,
                "operation was made on {operation:?} but the buffer is at {buffer:?}"
            ),
            ApplyError::StaleId { id } => write!(f, "operation id {id:?} is not new"),
            ApplyError::UnknownAuthor { author } => {
                write!(f, "{author:?} is not an author of this buffer")
            }
            ApplyError::IdGap { id, expected } => write!(
                f,
                "operation id {id:?} skips ahead; the next timestamp is {expected}"
            ),
            ApplyError::BadRanges => f.write_str("operation ranges are malformed"),
            ApplyError::NotCharBoundary { offset } => {
                write!(f, "full offset {} is inside a character", offset.0)
            }
            ApplyError::TooLarge => f.write_str("operation text is 4 GiB or more"),
            ApplyError::Empty => f.write_str("operation changes nothing"),
            ApplyError::BadUndo { target } => {
                write!(f, "undo of {target:?} does not fit this buffer")
            }
            ApplyError::TransactionOpen => f.write_str("a transaction is open"),
            ApplyError::Inconsistent => f.write_str("the buffer's structures disagree"),
        }
    }
}

impl std::error::Error for ApplyError {}

/// Why [`crate::Buffer::edit`] (or another call that changes the buffer) refused. The buffer is
/// unchanged.
///
/// Edits come from the user, from agents, from the language server and from disk, so every way
/// they can be wrong for this buffer is an error here and never a panic. Positions are not
/// clipped: a range past the end of the text is refused, not moved to the end.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditError {
    /// The author id is not in the buffer's author table (it did not come from
    /// [`crate::Buffer::intern_author`] of this buffer).
    UnknownAuthor {
        /// The author id given.
        author: AuthorId,
    },
    /// A transaction by another author is open.
    AnotherAuthorsTransaction {
        /// The author of the open transaction.
        open: AuthorId,
        /// The author id given.
        author: AuthorId,
    },
    /// A bound of range `index` names no position of this text: a [`kod_rope::Point`] past the
    /// end of its row or of the text, a [`kod_rope::PointUtf16`] inside a surrogate pair, or an
    /// [`crate::Anchor`] of another buffer.
    NoSuchPosition {
        /// The range's place in the list of edits.
        index: usize,
    },
    /// Range `index` is reversed, ends past the end of the text, or has a bound inside a char.
    BadRange {
        /// The range's place in the list of edits.
        index: usize,
        /// What is wrong with it.
        error: RangeError,
    },
    /// Range `index` starts before the end of the range before it: the ranges are not sorted,
    /// or they overlap.
    Unsorted {
        /// The range's place in the list of edits.
        index: usize,
    },
    /// The new text of one operation (or a buffer's base text) is 4 GiB or more.
    TooLarge,
    /// The buffer has 65,536 authors already.
    TooManyAuthors,
    /// The buffer's 32-bit operation clock is used up (about 4 billion operations).
    ClockExhausted,
    /// The buffer's own structures disagree with each other (a bug in this crate). Nothing was
    /// changed.
    Inconsistent,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::UnknownAuthor { author } => {
                write!(f, "{author:?} is not an author of this buffer")
            }
            EditError::AnotherAuthorsTransaction { open, author } => write!(
                f,
                "the open transaction belongs to {open:?}, not to {author:?}"
            ),
            EditError::NoSuchPosition { index } => {
                write!(f, "edit {index} names a position this text does not have")
            }
            EditError::BadRange { index, error } => write!(f, "edit {index}: {error}"),
            EditError::Unsorted { index } => write!(
                f,
                "edit {index} starts before the previous one ends (ranges must be sorted and \
                 must not overlap)"
            ),
            EditError::TooLarge => f.write_str("the text is 4 GiB or more"),
            EditError::TooManyAuthors => f.write_str("the buffer has 65,536 authors already"),
            EditError::ClockExhausted => f.write_str("the buffer's operation clock is used up"),
            EditError::Inconsistent => f.write_str("the buffer's structures disagree"),
        }
    }
}

impl std::error::Error for EditError {}
