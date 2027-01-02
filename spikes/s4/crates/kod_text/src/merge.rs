//! `apply_at`: edits written against an older snapshot, merged into the buffer as it is now
//! (ED-S4-06, plan/04-editor-core-deep.md §3.3).
//!
//! An agent writes a file, or the file changes on disk, while the buffer has unsaved edits. The
//! new file content is diffed against `S`, the last snapshot that equalled the disk, so the edits
//! arrive in `S`'s coordinates. [`Buffer::apply_at`] turns each range into anchors in `S` and
//! applies it where those anchors are now.
//!
//! # When an edit overlaps
//!
//! An incoming edit *overlaps* when a change made since `S` by **another author** touches its
//! range. "Touches" means one of:
//!
//! 1. it deleted (or an undo hid) text of the range;
//! 2. it put text between two characters of the range;
//! 3. it put text right at an edge of the range, on a row of the range: before the first
//!    character without ending in a line break, or after the last character when that character
//!    is not a line break;
//! 4. for a pure insertion (an empty range): it put text at that very point without ending in a
//!    line break, or the characters on both sides of the point are gone.
//!
//! Text that was inserted and deleted again since `S` touches nothing. Changes by the incoming
//! author itself do not count (an agent's second write lands on its first).
//!
//! With [`OverlapPolicy::HoldOverlapping`] an overlapping edit is not applied; it comes back as a
//! [`HeldEdit`] and the caller shows a conflict. The user's text is never overwritten silently.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use kod_rope::Bias;

use crate::anchor::Anchor;
use crate::author::AuthorId;
use crate::buffer::{Buffer, BufferSnapshot};
use crate::clock::OpId;
use crate::fragment::{ByFull, FragPos, Fragment};
use crate::history::{Cause, TransactionId};
use crate::operation::EditError;

/// What [`Buffer::apply_at`] does with an edit that overlaps a change made since the base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlapPolicy {
    /// Apply it anyway: the incoming text replaces whatever is in its range now.
    Apply,
    /// Leave it out and report it as a [`HeldEdit`].
    HoldOverlapping,
}

/// What [`Buffer::apply_at`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeOutcome {
    /// The transaction with every applied edit; `None` if none was applied.
    pub applied: Option<TransactionId>,
    /// For each incoming edit, in order: the operation that applied it. `None` for a held edit
    /// and for one that changes nothing. Each edit is its own operation, so that a review can
    /// reject one hunk without the others.
    pub ops: Vec<Option<OpId>>,
    /// The overlapping edits that were not applied (only with
    /// [`OverlapPolicy::HoldOverlapping`]), in order.
    pub held: Vec<HeldEdit>,
}

/// An incoming edit that was not applied because it overlaps a change made since the base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldEdit {
    /// Which of the incoming edits this is.
    pub index: usize,
    /// Where the edit's range is in the buffer: from before its first character to after its
    /// last one; for a pure insertion, the point twice.
    pub range: Range<Anchor>,
    /// The edit's new text.
    pub new_text: Arc<str>,
    /// The operations made since the base that touch the range, sorted: edits by other authors,
    /// and edits whose undo state changed.
    pub overlaps: Vec<OpId>,
}

/// Why [`Buffer::apply_at`] refused. The buffer is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MergeError {
    /// `base` is not an earlier state of this buffer.
    ForeignBase,
    /// Edit `index` is reversed, out of order, past the end of the base text or inside a
    /// character of it.
    BadRange {
        /// The edit's place in the list.
        index: usize,
    },
    /// A transaction is open; it must end first.
    TransactionOpen,
    /// The author id is not in the buffer's author table.
    UnknownAuthor {
        /// The author id given.
        author: AuthorId,
    },
    /// The new text of edit `index` is 4 GiB or more.
    TooLarge {
        /// The edit's place in the list.
        index: usize,
    },
    /// Edit `index` was refused by [`Buffer::edit`] (the clock is used up, or the buffer's
    /// structures disagree). Unlike every other error this one comes after the start: the edits
    /// before `index` stay applied, in the transaction, which is ended.
    Edit {
        /// The edit's place in the list.
        index: usize,
        /// Why it was refused.
        error: EditError,
    },
}

impl fmt::Display for MergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MergeError::ForeignBase => {
                f.write_str("the base is not an earlier state of this buffer")
            }
            MergeError::BadRange { index } => write!(f, "the range of edit {index} is malformed"),
            MergeError::TransactionOpen => f.write_str("a transaction is open"),
            MergeError::UnknownAuthor { author } => {
                write!(f, "{author:?} is not an author of this buffer")
            }
            MergeError::TooLarge { index } => {
                write!(f, "the text of edit {index} is 4 GiB or more")
            }
            MergeError::Edit { index, error } => write!(f, "edit {index}: {error}"),
        }
    }
}

impl std::error::Error for MergeError {}

/// One incoming edit, tied to the base text by anchors.
struct Incoming {
    /// The range was empty in the base (a pure insertion).
    point: bool,
    /// After the character before the range; before the character after it. Everything that got
    /// between these two since the base is at or inside the range.
    outer: Range<Anchor>,
    /// Before the first character of the range; after its last one. For a point both are the
    /// place right before the character after it.
    inner: Range<Anchor>,
    /// The last character of the range is a line break.
    ends_with_newline: bool,
    text: Arc<str>,
}

impl Buffer {
    /// Applies edits that were written against `base`, an earlier snapshot of this buffer, to the
    /// buffer as it is now, as one transaction by `author` with one operation per edit.
    ///
    /// `edits` are sorted, disjoint byte ranges of `base`'s text, on char boundaries, each with
    /// its replacement. Edits that overlap a change made since `base` by another author are
    /// handled by `policy`; see the module docs for what overlaps.
    ///
    /// If nothing was changed since `base`, nothing can overlap and the buffer's text afterwards
    /// is `base`'s text with all edits applied.
    ///
    /// On an error the buffer is unchanged, except for [`MergeError::Edit`].
    pub fn apply_at(
        &mut self,
        base: &BufferSnapshot,
        edits: Vec<(Range<usize>, Arc<str>)>,
        author: AuthorId,
        cause: Cause,
        policy: OverlapPolicy,
    ) -> Result<MergeOutcome, MergeError> {
        if author.0 as usize >= self.authors().len() {
            return Err(MergeError::UnknownAuthor { author });
        }
        if self.in_transaction() {
            return Err(MergeError::TransactionOpen);
        }
        if base.id() != self.id() || !self.version().observed(base.version().last_op()) {
            return Err(MergeError::ForeignBase);
        }

        // Tie every edit to the base text before anything changes.
        let mut incoming = Vec::with_capacity(edits.len());
        let mut floor = 0;
        for (index, (range, text)) in edits.into_iter().enumerate() {
            let rope = base.rope();
            let ok = range.start <= range.end
                && range.start >= floor
                && range.end <= rope.len()
                && rope.is_char_boundary(range.start)
                && rope.is_char_boundary(range.end);
            if !ok {
                return Err(MergeError::BadRange { index });
            }
            if u32::try_from(text.len()).is_err() {
                return Err(MergeError::TooLarge { index });
            }
            floor = range.end;
            let point = range.is_empty();
            let after = base.anchor_at(range.end, Bias::Right);
            incoming.push(Incoming {
                point,
                outer: base.anchor_at(range.start, Bias::Left)..after,
                inner: if point {
                    after..after
                } else {
                    base.anchor_at(range.start, Bias::Right)..base.anchor_at(range.end, Bias::Left)
                },
                ends_with_newline: rope.reversed_chars_at(range.end).next() == Some('\n'),
                text,
            });
        }
        for edit in &incoming {
            for anchor in [
                &edit.outer.start,
                &edit.outer.end,
                &edit.inner.start,
                &edit.inner.end,
            ] {
                if self.try_resolve(anchor).is_none() {
                    return Err(MergeError::ForeignBase);
                }
            }
        }

        let mut outcome = MergeOutcome {
            applied: None,
            ops: Vec::with_capacity(incoming.len()),
            held: Vec::new(),
        };
        // The author is known and no transaction is open, so this cannot be refused.
        self.start_transaction(author, cause)
            .map_err(|error| MergeError::Edit { index: 0, error })?;
        for (index, edit) in incoming.into_iter().enumerate() {
            if edit.point && edit.text.is_empty() {
                outcome.ops.push(None);
                continue;
            }
            if policy == OverlapPolicy::HoldOverlapping {
                let overlaps = self.overlaps(base, &edit, author);
                if !overlaps.is_empty() {
                    outcome.ops.push(None);
                    outcome.held.push(HeldEdit {
                        index,
                        range: edit.inner,
                        new_text: edit.text,
                        overlaps,
                    });
                    continue;
                }
            }
            let range = self.resolve(&edit.inner.start)..self.resolve(&edit.inner.end);
            match self.edit(author, [(range, edit.text)]) {
                Ok(applied) => outcome.ops.push(applied.map(|applied| applied.id)),
                Err(error) => {
                    self.end_transaction();
                    return Err(MergeError::Edit { index, error });
                }
            }
        }
        outcome.applied = self.end_transaction();
        Ok(outcome)
    }

    /// The operations since `base` that touch `edit`'s range (module docs), sorted, each once.
    /// Empty means the edit can be applied.
    fn overlaps(&self, base: &BufferSnapshot, edit: &Incoming, author: AuthorId) -> Vec<OpId> {
        let from = self.full_offset(&edit.outer.start).0;
        let to = self.full_offset(&edit.outer.end).0;
        let mut culprits: Vec<OpId> = Vec::new();

        // New text before the first character of the range, and after its last one: (the
        // operations behind it, whether it ends in a line break). For a point everything is
        // "before".
        let mut before: Vec<(Vec<OpId>, bool)> = Vec::new();
        let mut after: Vec<(Vec<OpId>, bool)> = Vec::new();
        let mut seen_range = false;

        let mut cursor = self.fragments.cursor::<FragPos>(());
        cursor.seek(&ByFull(from), Bias::Right);
        while let Some(fragment) = cursor.item() {
            let start = cursor.start().full;
            // The part of the fragment between the two anchors; the first fragment may begin
            // before them and the last one may reach past them.
            let part = start.max(from)..(start + fragment.len as usize).min(to);
            if part.is_empty() {
                break;
            }
            let was_visible = was_visible_in(fragment, base);
            if was_visible {
                // A character of the range. Whatever was collected as "after" lies between two
                // characters of the range.
                seen_range = true;
                for (ops, _) in after.drain(..) {
                    culprits.extend(ops);
                }
                if !fragment.visible {
                    culprits.extend(self.changed_by(fragment, base, author));
                }
            } else if fragment.visible {
                let ops = self.changed_by(fragment, base, author);
                if !ops.is_empty() {
                    let end = cursor.start().visible + (part.end - start);
                    let newline = self.visible.reversed_chars_at(end).next() == Some('\n');
                    if seen_range {
                        after.push((ops, newline));
                    } else {
                        before.push((ops, newline));
                    }
                }
            }
            cursor.next();
        }

        // Text at the leading edge shares a row with the range unless it ends in a line break.
        if before.last().is_some_and(|(_, newline)| !newline) {
            for (ops, _) in before {
                culprits.extend(ops);
            }
        }
        // Text at the trailing edge shares a row with the range unless the range ends in one.
        if !edit.ends_with_newline {
            for (ops, _) in after {
                culprits.extend(ops);
            }
        }
        if edit.point {
            // A point between two characters that are both gone lies inside a rewritten stretch.
            let gone = |anchor: &Anchor| -> Option<Vec<OpId>> {
                if *anchor == Anchor::MIN || *anchor == Anchor::MAX {
                    return None;
                }
                let (_, fragment) = self.locate(anchor)?;
                let ops = self.changed_by(fragment, base, author);
                (!fragment.visible && !ops.is_empty()).then_some(ops)
            };
            if let (Some(left), Some(right)) = (gone(&edit.outer.start), gone(&edit.outer.end)) {
                culprits.extend(left);
                culprits.extend(right);
            }
        }
        culprits.sort_unstable();
        culprits.dedup();
        culprits
    }

    /// Why `fragment` is visible now but was not in `base`, or the other way round: the
    /// operations behind the change that count against an incoming edit by `author`. Empty when
    /// only `author`'s own edits since `base` are behind it.
    fn changed_by(
        &self,
        fragment: &Fragment,
        base: &BufferSnapshot,
        author: AuthorId,
    ) -> Vec<OpId> {
        let known = |op: OpId| base.version().observed(op);
        let flipped = |op: OpId| known(op) && base.is_undone(op) != self.is_undone(op);
        let mut ops = Vec::new();
        // An edit made since the base counts if someone else made it and it is in force.
        let counts = |op: OpId, by: AuthorId| !known(op) && by != author && !self.is_undone(op);
        if counts(fragment.insertion, fragment.author) || flipped(fragment.insertion) {
            ops.push(fragment.insertion);
        }
        for &deletion in fragment.deletions.as_slice() {
            let by = self.author_of(deletion).unwrap_or(author);
            if counts(deletion, by) || flipped(deletion) {
                ops.push(deletion);
            }
        }
        ops
    }
}

/// Whether the text of `fragment` was visible in `base`, an earlier snapshot of the same buffer.
/// A fragment keeps all that is needed to tell: `base` had the text if it knew the insertion, and
/// had it deleted if it knew one of the deletions and had not undone it.
fn was_visible_in(fragment: &Fragment, base: &BufferSnapshot) -> bool {
    let known = |op: OpId| base.version().observed(op);
    known(fragment.insertion)
        && !base.is_undone(fragment.insertion)
        && fragment
            .deletions
            .as_slice()
            .iter()
            .all(|deletion| !known(*deletion) || base.is_undone(*deletion))
}
