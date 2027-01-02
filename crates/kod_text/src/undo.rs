//! Selective undo by visibility counters, the dependency rule and [`RejectMode`] (ED-S4-05,
//! plan/04-editor-core-deep.md §3.4).
//!
//! # The model
//!
//! Every edit has an *undo count*; odd means undone. A piece of text is visible when
//! - the edit that inserted it is not undone, and
//! - every edit that deleted it is undone.
//!
//! Undoing an edit therefore hides the text it wrote and brings back the text it removed, and
//! touches nothing else: text another author typed inside it is a different edit and stays.
//! Nothing is taken out of the buffer, so an undo can itself be undone (redo) at any time.
//!
//! # Dependants
//!
//! A later edit L *depends on* an edit A when L deleted text that A inserted, or L put text
//! between two bytes of text that A inserted. (The second part is judged by where L's text is
//! now: everything that sits between two pieces of one run of A's text got there after A, on top
//! of A. That includes text typed inside text that was typed inside A.)
//!
//! Undoing A under a dependant that is in force leaves that dependant standing on text that is no
//! longer there. For the user's own edits that is what the user wants (K3, K4). For another
//! agent's edit it needs a decision, which is the [`RejectMode`].

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

use kod_rope::{Bias, Rope};
use kod_sum_tree::SumTree;

use crate::anchor::Anchor;
use crate::author::{Author, AuthorId};
use crate::buffer::{Buffer, BufferSnapshot};
use crate::clock::{OpId, Version};
use crate::fragment::{ByBase, ByKey, FragPos, Fragment, PieceKey};
use crate::history::{EditRecord, TransactionId};
use crate::operation::{Applied, ApplyError, Edit, Operation, Patch};
use crate::order_key::OrderKey;

/// How often each edit was undone; an edit that is not in the map was never undone.
pub(crate) type UndoCounts = HashMap<OpId, u32>;

/// What to do when the edits to undo have dependants by someone other than the user that are
/// still in force (§3.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RejectMode {
    /// Change nothing and report the dependants ([`UndoError::Conflict`]).
    #[default]
    Refuse,
    /// Undo the dependants too, and theirs, and so on. They are reported in
    /// [`UndoReport::cascaded`].
    Cascade,
    /// Never touch a dependant. An edit with dependants is undone only if some of its own text is
    /// still visible: that text goes and what the edit deleted comes back, next to whatever the
    /// dependants wrote. An edit whose text is all gone already (a later edit replaced it) is left
    /// as it is and reported in [`UndoReport::kept`]: undoing it would bring back the text it
    /// deleted beside the newer text that replaced it.
    KeepLater,
}

/// What an undo did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UndoReport {
    /// The `Undo` operation that was logged; `None` if nothing had to change.
    pub id: Option<OpId>,
    /// The requested edits that were undone now, sorted. Edits that were undone already are not
    /// listed.
    pub undone: Vec<OpId>,
    /// [`RejectMode::Cascade`]: the dependants that were undone with them, sorted.
    pub cascaded: Vec<OpId>,
    /// [`RejectMode::KeepLater`]: the requested edits that were left in force, sorted.
    pub kept: Vec<OpId>,
    /// The change to the visible text.
    pub patch: Patch,
}

/// What a redo did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RedoReport {
    /// The `Undo` operation that was logged; `None` if nothing had to change.
    pub id: Option<OpId>,
    /// The edits that are in force again, sorted.
    pub redone: Vec<OpId>,
    /// The change to the visible text.
    pub patch: Patch,
}

/// The edits that stand on the edits someone tried to undo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoConflict {
    /// Sorted by operation.
    pub dependants: Vec<(OpId, AuthorId)>,
}

/// Why an undo or redo was refused. The buffer is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum UndoError {
    /// Not an edit operation of this buffer.
    UnknownOperation(OpId),
    /// Not a finished transaction of this buffer.
    UnknownTransaction(TransactionId),
    /// [`RejectMode::Refuse`]: another author's edits depend on these.
    Conflict(UndoConflict),
    /// A transaction is open; it must end first.
    TransactionOpen,
    /// The author id is not in the buffer's author table.
    UnknownAuthor(AuthorId),
    /// The buffer's operation clock, or an edit's undo count, is used up (about 4 billion).
    Exhausted,
    /// The buffer's own structures disagree with each other (a bug in this crate). Nothing was
    /// changed.
    Inconsistent,
}

impl fmt::Display for UndoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UndoError::UnknownOperation(op) => write!(f, "{op:?} is not an edit of this buffer"),
            UndoError::UnknownTransaction(tx) => {
                write!(f, "{tx:?} is not a transaction of this buffer")
            }
            UndoError::Conflict(conflict) => write!(
                f,
                "{} later edit(s) depend on these",
                conflict.dependants.len()
            ),
            UndoError::TransactionOpen => f.write_str("a transaction is open"),
            UndoError::UnknownAuthor(author) => {
                write!(f, "{author:?} is not an author of this buffer")
            }
            UndoError::Exhausted => f.write_str("the operation clock or an undo count is used up"),
            UndoError::Inconsistent => f.write_str("the buffer's structures disagree"),
        }
    }
}

impl std::error::Error for UndoError {}

/// What stands on one edit, and how much of the edit's own text is still to be seen.
struct Standing {
    /// Edits in force that depend on it, sorted, each once.
    dependants: Vec<OpId>,
    /// Bytes of its text that are visible.
    visible: usize,
}

impl Buffer {
    /// Undoes a whole transaction: rejects an agent change set (or one file of it).
    pub fn undo_transaction(
        &mut self,
        by: AuthorId,
        transaction: TransactionId,
        mode: RejectMode,
    ) -> Result<UndoReport, UndoError> {
        let ops = self
            .transaction(transaction)
            .ok_or(UndoError::UnknownTransaction(transaction))?
            .ops
            .clone();
        self.undo_ops(by, &ops, mode)
    }

    /// Undoes the given edits, whoever made them and whatever happened since: rejects one hunk.
    ///
    /// `by` is who asks; it is written into the log. Edits that are undone already are skipped.
    /// Dependants by [`Author::User`] never stand in the way: the user's text stays, and a
    /// deletion by the user of text that now goes anyway no longer matters. For dependants by
    /// anyone else `mode` decides.
    ///
    /// Either everything asked for happens as one logged operation, or nothing changes.
    pub fn undo_ops(
        &mut self,
        by: AuthorId,
        ops: &[OpId],
        mode: RejectMode,
    ) -> Result<UndoReport, UndoError> {
        let requested = self.known_edits(by, ops)?;
        let mut report = UndoReport::default();

        // The dependants that need a decision: in force, not the user's, not asked for.
        let user = |buffer: &Buffer, op: OpId| {
            buffer
                .history
                .edits
                .get(&op)
                .and_then(|record| buffer.author(record.author))
                == Some(&Author::User)
        };
        let mut flips: BTreeSet<OpId> = BTreeSet::new();
        let mut blocking: BTreeSet<OpId> = BTreeSet::new();
        let mut queue: Vec<OpId> = Vec::new();
        for &op in &requested {
            if self.is_undone(op) {
                continue;
            }
            let standing = self.standing(op);
            let blockers: Vec<OpId> = standing
                .dependants
                .into_iter()
                .filter(|d| !requested.contains(d) && !user(self, *d))
                .collect();
            if mode == RejectMode::KeepLater && !blockers.is_empty() && standing.visible == 0 {
                report.kept.push(op);
                continue;
            }
            flips.insert(op);
            report.undone.push(op);
            queue.extend(blockers.iter().copied());
            blocking.extend(blockers);
        }

        match mode {
            RejectMode::Refuse if !blocking.is_empty() => {
                return Err(UndoError::Conflict(UndoConflict {
                    dependants: blocking
                        .into_iter()
                        .filter_map(|op| Some((op, self.history.edits.get(&op)?.author)))
                        .collect(),
                }));
            }
            RejectMode::Cascade => {
                while let Some(op) = queue.pop() {
                    if !flips.insert(op) {
                        continue;
                    }
                    report.cascaded.push(op);
                    queue.extend(
                        self.standing(op)
                            .dependants
                            .into_iter()
                            .filter(|d| !flips.contains(d) && !user(self, *d)),
                    );
                }
                report.cascaded.sort_unstable();
            }
            RejectMode::Refuse | RejectMode::KeepLater => {}
        }

        if !flips.is_empty() {
            let flips: Vec<OpId> = flips.into_iter().collect();
            let (id, patch) = self.flip(by, &flips)?;
            report.id = Some(id);
            report.patch = patch;
        }
        Ok(report)
    }

    /// Puts undone edits back in force ("un-reject"). Edits that are in force already are
    /// skipped. Nothing else is redone with them: dependants that a cascade undone stay undone
    /// until they are named here too.
    pub fn redo_ops(&mut self, by: AuthorId, ops: &[OpId]) -> Result<RedoReport, UndoError> {
        let requested = self.known_edits(by, ops)?;
        let redone: Vec<OpId> = requested
            .into_iter()
            .filter(|op| self.is_undone(*op))
            .collect();
        let mut report = RedoReport::default();
        if !redone.is_empty() {
            let (id, patch) = self.flip(by, &redone)?;
            report.id = Some(id);
            report.patch = patch;
            report.redone = redone;
        }
        Ok(report)
    }

    /// Checks the arguments of an undo or redo and returns the edits sorted, each once.
    fn known_edits(&self, by: AuthorId, ops: &[OpId]) -> Result<BTreeSet<OpId>, UndoError> {
        if by.0 as usize >= self.authors().len() {
            return Err(UndoError::UnknownAuthor(by));
        }
        if self.in_transaction() {
            return Err(UndoError::TransactionOpen);
        }
        ops.iter()
            .map(|op| {
                self.history
                    .edits
                    .contains_key(op)
                    .then_some(*op)
                    .ok_or(UndoError::UnknownOperation(*op))
            })
            .collect()
    }

    /// What stands on edit `op` (see the module docs).
    fn standing(&self, op: OpId) -> Standing {
        let mut dependants = BTreeSet::new();
        let mut visible = 0;
        let mut start = 0;
        let chunk_ends = self
            .history
            .edits
            .get(&op)
            .map_or(&[][..], |record| &record.chunk_ends[..]);
        for &end in chunk_ends {
            // Every byte of a recorded edit has a fragment.
            if end > start
                && let Some(first) = self.key_at(op, start, Bias::Right)
                && let Some(last) = self.key_at(op, end, Bias::Left)
            {
                // Walk from the fragment with the run's first byte to the one with its last.
                let mut cursor = self.fragments.cursor::<FragPos>(());
                cursor.seek(&ByKey(first), Bias::Left);
                while let Some(fragment) = cursor.item() {
                    if fragment.insertion == op {
                        if fragment.visible {
                            visible += fragment.len as usize;
                        }
                        dependants.extend(
                            fragment
                                .deletions
                                .as_slice()
                                .iter()
                                .filter(|d| !self.is_undone(**d)),
                        );
                    } else if !self.is_undone(fragment.insertion) {
                        dependants.insert(fragment.insertion);
                    }
                    if fragment.key == *last {
                        break;
                    }
                    cursor.next();
                }
            }
            start = end;
        }
        Standing {
            dependants: dependants.into_iter().collect(),
            visible,
        }
    }

    /// Flips the undo state of `ops` (sorted edits of this buffer, each once) as one logged
    /// operation by `by`. On an error nothing is changed.
    pub(crate) fn flip(&mut self, by: AuthorId, ops: &[OpId]) -> Result<(OpId, Patch), UndoError> {
        debug_assert!(!ops.is_empty() && ops.is_sorted());
        let counts: Vec<(OpId, u32)> = ops
            .iter()
            .map(|op| {
                // 4 billion undos of one edit; `apply` refuses a log that claims more.
                let count = self.undo_count(*op).checked_add(1);
                count.map(|count| (*op, count)).ok_or(UndoError::Exhausted)
            })
            .collect::<Result<_, _>>()?;
        let id = self.clock.peek().ok_or(UndoError::Exhausted)?;
        let version = self.snapshot.version;
        let patch = self
            .snapshot
            .set_undo_counts(id, &counts, &self.history.edits)
            .ok_or(UndoError::Inconsistent)?;
        self.clock.observe(id);
        self.operations.push(Operation::Undo {
            id,
            author: by,
            version,
            counts,
        });
        Ok((id, patch))
    }

    /// [`Buffer::apply`] for an `Undo` from a log, after the checks every operation gets.
    pub(crate) fn apply_undo(
        &mut self,
        operation: &Operation,
        id: OpId,
        counts: &[(OpId, u32)],
    ) -> Result<Applied, ApplyError> {
        if counts.is_empty() {
            return Err(ApplyError::Empty);
        }
        let mut previous: Option<OpId> = None;
        for &(target, count) in counts {
            let known = self.history.edits.contains_key(&target);
            let in_order = previous.is_none_or(|previous| previous < target);
            if !known || !in_order || self.undo_count(target).checked_add(1) != Some(count) {
                return Err(ApplyError::BadUndo { target });
            }
            previous = Some(target);
        }
        let patch = self
            .snapshot
            .set_undo_counts(id, counts, &self.history.edits)
            .ok_or(ApplyError::Inconsistent)?;
        self.clock.observe(id);
        self.operations.push(operation.clone());
        Ok(Applied { id, patch })
    }
}

impl BufferSnapshot {
    /// How often edit `op` was undone. Odd means it is undone now.
    pub fn undo_count(&self, op: OpId) -> u32 {
        self.undo.get(&op).copied().unwrap_or(0)
    }

    /// Whether edit `op` is undone in this snapshot.
    pub fn is_undone(&self, op: OpId) -> bool {
        self.undo_count(op) % 2 == 1
    }

    /// The rule of the whole module: text is visible when its insertion is in force and every
    /// deletion of it is undone.
    pub(crate) fn should_be_visible(&self, fragment: &Fragment) -> bool {
        !self.is_undone(fragment.insertion)
            && fragment
                .deletions
                .as_slice()
                .iter()
                .all(|deletion| self.is_undone(*deletion))
    }

    /// The key of the fragment that holds a byte of insertion `op` (not the base text): the byte
    /// at `offset` for `Right`, the byte before it for `Left`.
    fn key_at(&self, op: OpId, offset: u32, bias: Bias) -> Option<&OrderKey> {
        let anchor = Anchor {
            insertion: op,
            offset,
            bias,
        };
        self.piece_for(&anchor).map(|piece| &piece.key)
    }

    /// Adds the keys of the fragments that hold bytes `range` of `insertion`.
    fn keys_of(&self, insertion: OpId, range: std::ops::Range<u32>, keys: &mut Vec<OrderKey>) {
        if range.is_empty() {
            return;
        }
        if insertion == OpId::BASE {
            // Pieces of the base text are found in the fragment tree itself.
            let mut cursor = self.fragments.cursor::<FragPos>(());
            cursor.seek(&ByBase(range.start), Bias::Right);
            let mut at = range.start;
            while at < range.end {
                cursor.seek_forward(&ByBase(at), Bias::Right);
                // Every base byte has a fragment.
                let Some(fragment) = cursor.item() else {
                    break;
                };
                debug_assert!(fragment.insertion == OpId::BASE && fragment.start <= at);
                keys.push(fragment.key.clone());
                at = fragment.end();
            }
        } else {
            let mut cursor = self.insertions.cursor::<PieceKey>(());
            cursor.seek(
                &PieceKey {
                    insertion,
                    end: range.start,
                },
                Bias::Right,
            );
            while let Some(piece) = cursor.item() {
                debug_assert_eq!(piece.insertion, insertion);
                keys.push(piece.key.clone());
                if piece.end >= range.end {
                    break;
                }
                cursor.next();
            }
        }
    }

    /// Sets the undo counts of the edits in `counts` and shows or hides the text they inserted
    /// and deleted, as operation `id`. Returns the change to the visible text.
    ///
    /// Only the fragments of those edits are visited: found through the insertion index and the
    /// deleted ranges kept in `records`, then rewritten in one left-to-right pass. The cost is
    /// O(k · log n) for k fragments touched; the rest of the tree is moved in whole subtrees.
    ///
    /// `None`, with the snapshot unchanged, if an edit has no record or the trees and ropes turn
    /// out not to agree.
    pub(crate) fn set_undo_counts(
        &mut self,
        id: OpId,
        counts: &[(OpId, u32)],
        records: &HashMap<OpId, EditRecord>,
    ) -> Option<Patch> {
        let mut keys = Vec::new();
        for (op, _) in counts {
            let record = records.get(op)?;
            self.keys_of(
                *op,
                0..record.chunk_ends.last().copied().unwrap_or(0),
                &mut keys,
            );
            for (insertion, range) in &record.deleted {
                self.keys_of(*insertion, range.clone(), &mut keys);
            }
        }
        keys.sort_unstable();
        keys.dedup();

        let before: Vec<(OpId, Option<u32>)> = counts
            .iter()
            .map(|(op, _)| (*op, self.undo.get(op).copied()))
            .collect();
        let undo = Arc::make_mut(&mut self.undo);
        for &(op, count) in counts {
            undo.insert(op, count);
        }
        let patch = self.show_and_hide(id, &keys);
        if patch.is_none() {
            let undo = Arc::make_mut(&mut self.undo);
            for (op, count) in before {
                match count {
                    Some(count) => undo.insert(op, count),
                    None => undo.remove(&op),
                };
            }
        }
        patch
    }

    /// Rewrites the fragments with `keys` (sorted, each once) to the visibility the undo counts
    /// now give them, moving their text between the ropes, as operation `id`. Works on copies;
    /// `None` and nothing changed if a key names no fragment or a move fails.
    fn show_and_hide(&mut self, id: OpId, keys: &[OrderKey]) -> Option<Patch> {
        let mut visible_text = self.visible.clone();
        let mut deleted_text = self.deleted.clone();
        let old = self.fragments.clone();
        let mut cursor = old.cursor::<FragPos>(());
        let mut new: SumTree<Fragment> = SumTree::new(());
        let mut edits: Vec<Edit<usize>> = Vec::new();
        for key in keys {
            new.append(cursor.slice(&ByKey(key), Bias::Left), ());
            // A key from the trees names a fragment.
            let fragment = cursor.item()?;
            debug_assert_eq!(fragment.key, *key);
            let visible = self.should_be_visible(fragment);
            if visible != fragment.visible {
                let len = fragment.len as usize;
                // Everything before this fragment is final in both ropes; everything after it is
                // as it was.
                let old_at = cursor.start().visible;
                let new_at = new.summary().visible;
                let buried_at = new.summary().deleted;
                let edit = if visible {
                    move_text(
                        &mut deleted_text,
                        buried_at..buried_at + len,
                        &mut visible_text,
                        new_at,
                    )?;
                    Edit {
                        old: old_at..old_at,
                        new: new_at..new_at + len,
                    }
                } else {
                    move_text(
                        &mut visible_text,
                        new_at..new_at + len,
                        &mut deleted_text,
                        buried_at,
                    )?;
                    Edit {
                        old: old_at..old_at + len,
                        new: new_at..new_at,
                    }
                };
                match edits.last_mut() {
                    // Neighbouring fragments that changed together are one edit.
                    Some(last)
                        if last.old.end == edit.old.start && last.new.end == edit.new.start =>
                    {
                        last.old.end = edit.old.end;
                        last.new.end = edit.new.end;
                    }
                    _ => edits.push(edit),
                }
            }
            new.push(
                Fragment {
                    visible,
                    ..fragment.clone()
                },
                (),
            );
            cursor.next();
        }
        new.append(cursor.suffix(), ());
        drop(cursor);
        self.fragments = new;
        self.visible = visible_text;
        self.deleted = deleted_text;
        self.version = Version(id);
        Some(Patch(edits))
    }
}

/// Runs up to this size are copied; larger ones move as shared rope slices.
const COPY_UP_TO: usize = 1024;

/// Moves `range` of `from` into `to` at offset `at`. `None` if `range` is not a run of whole chars
/// of `from` or `at` is not a char boundary of `to`; the ropes may then be half changed, so the
/// caller works on copies.
fn move_text(
    from: &mut Rope,
    range: std::ops::Range<usize>,
    to: &mut Rope,
    at: usize,
) -> Option<()> {
    from.check_range(range.clone()).ok()?;
    if range.len() <= COPY_UP_TO {
        let text: String = from.chunks_in_range(range.clone()).collect();
        to.replace(at..at, &text).ok()?;
    } else {
        to.check_range(at..at).ok()?;
        let mut rope = to.slice(0..at);
        rope.append(from.slice(range.clone()));
        rope.append(to.slice(at..to.len()));
        *to = rope;
    }
    from.replace(range, "").ok()
}
