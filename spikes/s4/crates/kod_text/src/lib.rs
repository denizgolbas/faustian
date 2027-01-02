//! `kod_text`: a text buffer as a tree of fragments, with anchors, author-tagged operations and a
//! Lamport clock.
//!
//! Design: plan/04-editor-core-deep.md §2.2. No GPUI here (§1). Written for spike S4 on top of
//! `kod_rope`: the buffer and anchors are ED-S4-04, transactions and selective undo ED-S4-05,
//! `apply_at` ED-S4-06.
//!
//! # The model
//!
//! - Every edit is one [`Operation`] with an [`OpId`] from the buffer's [`LamportClock`] and an
//!   [`AuthorId`]. One operation can replace many ranges (multi-cursor typing is one operation).
//! - The buffer is a sequence of *fragments*. A fragment is a run of bytes from one operation's
//!   new text, and remembers that operation and its author. Deleting text does not remove the
//!   fragment; it becomes a *tombstone* that is hidden but keeps its place. The visible text is
//!   kept beside the fragments as a [`kod_rope::Rope`], so reading never walks tombstones; the
//!   bytes of the tombstones are kept in a second rope.
//! - An [`Anchor`] names a byte of an operation's text plus a side. Because fragments are never
//!   removed, an anchor can always be found again, however the text around it changed.
//!
//! # What "the same place" means for an anchor
//!
//! - A `Left` anchor follows the character before it, a `Right` anchor the character after it. As
//!   long as that character is visible the anchor resolves right next to it.
//! - If the character is deleted, the anchor resolves to the place the character had: after the
//!   nearest earlier text that is still visible. Text typed at exactly that place lands *before*
//!   the deleted text, so such an anchor ends up after what was typed there.
//! - [`Anchor::MIN`] and [`Anchor::MAX`] are the start and the end of the text.
//!
//! # Where new text goes
//!
//! New text is put right after the character before the *end* of the replaced range (for a plain
//! insertion: right after the character on the left of the cursor), before any tombstones at that
//! spot. A replacement therefore sits right after the text it replaced.
//!
//! # Undo
//!
//! Undo never removes anything either. Each edit has an *undo count*, and text is visible when the
//! edit that inserted it is in force (even count) and every edit that deleted it is undone (odd
//! count). So any edit can be undone or redone at any time, in any order, whoever else edited in
//! between: rejecting an agent's hunk hides the agent's text and brings back what it replaced,
//! and leaves what the user typed inside it. An undo is itself an [`Operation`] in the log.
//!
//! - [`Buffer::start_transaction`] / [`Buffer::end_transaction`] group edits into one step.
//! - [`Buffer::undo`] / [`Buffer::redo`] are the user's Cmd-Z: only [`Author::User`] transactions.
//! - [`Buffer::undo_ops`], [`Buffer::undo_transaction`] and [`Buffer::redo_ops`] are review:
//!   reject and un-reject. What happens when another agent's edit stands on the rejected one is
//!   the [`RejectMode`].
//!
//! # Edits against an older snapshot
//!
//! A write from an agent or from disk is diffed against the last snapshot that equalled the disk,
//! not against the buffer, which may hold unsaved edits. [`Buffer::apply_at`] takes such edits:
//! it ties each range to the old snapshot with anchors and applies it where they are now, one
//! operation per edit. An edit that overlaps a change made since that snapshot by someone else
//! is, with [`OverlapPolicy::HoldOverlapping`], left out and returned as a [`HeldEdit`].
//!
//! # Limits of the spike
//!
//! - History is one line: [`Buffer::apply`] takes operations only in the order they were made.
//!   Merging concurrent operations from two writers is out of scope (the app has one writer).
//! - Transactions are not in the log: a buffer that replays a log sees one transaction per edit.
//!   The user's undo has no time grouping yet (the 300 ms rule is ED-M1-03).
//! - Tombstones are never dropped (`compact` is later work), so memory grows with deletions.
//! - A buffer's base text and the new text of one operation must each be under 4 GiB.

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

mod anchor;
mod author;
mod buffer;
mod clock;
mod fragment;
#[doc(hidden)]
pub mod fuzzing;
mod history;
mod merge;
mod operation;
mod order_key;
mod undo;

#[cfg(test)]
mod merge_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod undo_tests;

pub use anchor::{Anchor, ToOffset, ToPoint};
pub use author::{AgentRef, Author, AuthorId, ChangeSetId, ChatId, LspEditKind};
#[doc(hidden)]
pub use buffer::FragmentInfo;
pub use buffer::{Buffer, BufferId, BufferSnapshot, BufferStats, Span};
pub use clock::{LamportClock, OpId, ReplicaId, Version};
pub use history::{Cause, TransactionId, TransactionInfo};
pub use kod_rope as rope;
pub use kod_rope::{Bias, Point, PointUtf16, Rope};
pub use merge::{HeldEdit, MergeError, MergeOutcome, OverlapPolicy};
pub use operation::{Applied, ApplyError, Edit, EditError, FullOffset, Operation, Patch};
pub use undo::{RedoReport, RejectMode, UndoConflict, UndoError, UndoReport};

// §1: every public core type is Send + Sync, except `Buffer`, which is Send only by contract (it
// has one owner thread). Nothing in it stops it from being Sync, so only Send is asserted.
const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    const fn assert_send<T: Send>() {}
    assert_send_sync::<BufferSnapshot>();
    assert_send_sync::<Anchor>();
    assert_send_sync::<Operation>();
    assert_send_sync::<Author>();
    assert_send_sync::<Version>();
    assert_send::<Buffer>();
};
