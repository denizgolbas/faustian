//! Operations (the buffer's log) and the visible-coordinate edits they cause.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use crate::author::AuthorId;
use crate::clock::{OpId, Version};

/// An offset into the buffer's **full** text: visible text and tombstones together, in document
/// order. Unlike a visible offset it names one exact slot between fragments, deleted or not, so an
/// operation recorded in full offsets replays to the same fragments.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct FullOffset(pub usize);

/// One entry of a buffer's log. Applying a buffer's operations in order to another buffer with the
/// same base text rebuilds the same text, tombstones, authors and anchors ([`crate::Buffer::apply`]).
///
/// ED-S4-05 adds `Undo`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Operation {
    /// Replaces each of `ranges` with the matching entry of `new_text`, as one operation by one
    /// author. A keystroke with 100 cursors is one `Edit` with 100 ranges.
    Edit {
        id: OpId,
        author: AuthorId,
        /// The state the edit was made on. `ranges` are in that state's full offsets.
        version: Version,
        /// Sorted, not overlapping. The visible text inside a range is deleted; text that was
        /// already deleted stays as it is. The new text goes at the end of the range.
        ranges: Vec<Range<FullOffset>>,
        /// One entry per range. Anchors address the entries joined together, in order.
        new_text: Vec<Arc<str>>,
    },
}

impl Operation {
    pub fn id(&self) -> OpId {
        match self {
            Operation::Edit { id, .. } => *id,
        }
    }

    pub fn author(&self) -> AuthorId {
        match self {
            Operation::Edit { author, .. } => *author,
        }
    }

    /// The state the operation was made on.
    pub fn version(&self) -> Version {
        match self {
            Operation::Edit { version, .. } => *version,
        }
    }
}

/// One replaced range in visible byte offsets: `old` in the text before the operation, `new` in
/// the text after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit<D> {
    pub old: Range<D>,
    pub new: Range<D>,
}

/// The visible effect of one operation: its edits in document order. (Composing and inverting
/// patches is ED-M1-02.)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Patch(pub(crate) Vec<Edit<usize>>);

impl Patch {
    pub fn edits(&self) -> &[Edit<usize>] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// What [`crate::Buffer::edit`] and [`crate::Buffer::apply`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub id: OpId,
    pub patch: Patch,
}

/// Why [`crate::Buffer::apply`] refused an operation. The buffer is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplyError {
    /// The operation was made on another state than the buffer's current one. The spike applies
    /// a log only in order; merging concurrent operations is out of scope.
    VersionMismatch { buffer: Version, operation: Version },
    /// The operation's id is not newer than what the buffer already holds.
    StaleId { id: OpId },
    /// The operation's author id is not in the buffer's author table.
    UnknownAuthor { author: AuthorId },
    /// The ranges are not sorted, overlap, run past the end of the full text, or do not match
    /// `new_text` in number.
    BadRanges,
    /// The operation changes nothing (no visible text in its ranges and no new text).
    Empty,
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
            ApplyError::BadRanges => f.write_str("operation ranges are malformed"),
            ApplyError::Empty => f.write_str("operation changes nothing"),
        }
    }
}

impl std::error::Error for ApplyError {}
