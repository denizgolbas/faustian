//! `kod_select`: selections and multi-cursor editing as plain functions over a buffer.
//!
//! Design: plan/04-editor-core-deep.md §2.3. Written for spike S4, ED-S4-07. No GPUI here (§1).
//!
//! # The model
//!
//! - A [`SelectionSet`] holds one or more selections, sorted and not overlapping, stored as
//!   [`Anchor`]s. Because they are anchors, edits by others (agents, the disk) move them.
//! - A command at N cursors ([`insert_at_selections`], [`delete_backward`], [`delete_forward`]) is
//!   **one** [`kod_text::Operation::Edit`] with up to N ranges. So a 100-cursor keystroke is one
//!   entry in the buffer's log and one undo step. The command returns an [`EditStep`]: the op id
//!   and the selections before and after it, which is what an undo step needs to put the cursors
//!   back. The undo machinery itself (transactions, `Buffer::undo`) is `kod_text`'s (ED-S4-05);
//!   the step names the transaction its op belongs to, so one keystroke is one `undo`.
//! - After a command every cursor sits after the text it typed (or where the deleted text was),
//!   and cursors that land on the same place are merged into one.
//!
//! # Anchor sides
//!
//! - A cursor (an empty selection) is one `Bias::Left` anchor: text that someone else inserts
//!   exactly at the cursor goes after it, so the cursor does not jump.
//! - A non-empty selection starts with a `Bias::Right` anchor and ends with a `Bias::Left` one:
//!   text that someone else inserts exactly at either edge stays outside the selection.
//!
//! An anchor whose character is deleted by someone else stays on the tombstone. If text is then
//! typed at that place, `kod_text` puts the anchor after that text (see its crate docs). Call
//! [`SelectionSet::refresh`] after applying edits by others to tie the selections to visible text
//! again; the editor does this once per batch of incoming edits.
//!
//! # Limits of the spike
//!
//! - "One character" is one Unicode scalar value, not one grapheme cluster (graphemes are M1).
//! - Only typing and deleting by character. Paste distribution, auto-indent, adding cursors above
//!   and below and the other commands of §2.3 are ED-M1-11/12.

use std::cmp::Ordering;
use std::ops::Range;
use std::sync::Arc;

pub use kod_text as text;
use kod_text::{Anchor, AuthorId, Bias, Buffer, BufferSnapshot, OpId, Patch, TransactionId};

/// Identifies a selection across edits. Merged selections keep the newest id.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SelectionId(pub u32);

/// The column a cursor wants to keep when it moves up and down. Not used by the spike's commands;
/// kept so the type has the shape §2.3 gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SelectionGoal {
    #[default]
    None,
    Column(u32),
}

/// One selection. `start <= end` always; `reversed` says the cursor (head) is at `start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection<T> {
    pub id: SelectionId,
    pub start: T,
    pub end: T,
    pub reversed: bool,
    pub goal: SelectionGoal,
}

impl Selection<usize> {
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    /// Where the cursor blinks.
    pub fn head(&self) -> usize {
        if self.reversed { self.start } else { self.end }
    }
}

/// One or more selections, sorted and not overlapping, stored as anchors. Cloning is O(1).
#[derive(Clone, Debug)]
pub struct SelectionSet {
    selections: Arc<[Selection<Anchor>]>,
    next_id: u32,
}

impl SelectionSet {
    /// One cursor at `at`.
    pub fn single(at: Anchor) -> Self {
        SelectionSet {
            selections: Arc::new([Selection {
                id: SelectionId(0),
                start: at,
                end: at,
                reversed: false,
                goal: SelectionGoal::None,
            }]),
            next_id: 1,
        }
    }

    /// Selections over `ranges` (byte offsets, clipped to char boundaries). A range with
    /// `start > end` gives a reversed selection. Overlapping ranges are merged. No ranges gives
    /// one cursor at the start of the text.
    pub fn from_offsets(
        snapshot: &BufferSnapshot,
        ranges: impl IntoIterator<Item = Range<usize>>,
    ) -> Self {
        let mut next_id = 0;
        let selections: Vec<Selection<usize>> = ranges
            .into_iter()
            .map(|range| {
                let clip = |o: usize| {
                    snapshot
                        .rope()
                        .clip_offset(o.min(snapshot.len()), Bias::Left)
                };
                let (a, b) = (clip(range.start), clip(range.end));
                let id = SelectionId(next_id);
                next_id += 1;
                Selection {
                    id,
                    start: a.min(b),
                    end: a.max(b),
                    reversed: a > b,
                    goal: SelectionGoal::None,
                }
            })
            .collect();
        let mut set = SelectionSet {
            selections: Arc::new([]),
            next_id,
        };
        set.store(snapshot, selections);
        set
    }

    /// How many selections there are (at least one).
    pub fn len(&self) -> usize {
        self.selections.len()
    }

    /// Always false: a set has at least one selection.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The anchors as stored.
    pub fn anchors(&self) -> &[Selection<Anchor>] {
        &self.selections
    }

    /// The selection added last.
    pub fn newest(&self) -> &Selection<Anchor> {
        self.selections
            .iter()
            .max_by_key(|s| s.id)
            .expect("a selection set is never empty")
    }

    /// The selections as byte offsets in `snapshot`, sorted, with the ones that edits made overlap
    /// merged.
    pub fn all(&self, snapshot: &BufferSnapshot) -> Vec<Selection<usize>> {
        let offsets =
            snapshot.resolve_many(self.selections.iter().flat_map(|s| [&s.start, &s.end]));
        let mut resolved: Vec<Selection<usize>> = self
            .selections
            .iter()
            .zip(offsets.as_chunks::<2>().0)
            .map(|(s, [a, b])| Selection {
                id: s.id,
                start: *a.min(b),
                end: *a.max(b),
                reversed: s.reversed,
                goal: s.goal,
            })
            .collect();
        normalize(&mut resolved);
        resolved
    }

    /// Replaces the selections with `selections` (offsets in `snapshot`). They are sorted and
    /// merged; an empty list keeps the newest selection as a cursor at its head.
    pub fn select(&mut self, snapshot: &BufferSnapshot, selections: Vec<Selection<usize>>) {
        if selections.is_empty() {
            let newest = *self.newest();
            let head = if newest.reversed {
                snapshot.resolve(&newest.start)
            } else {
                snapshot.resolve(&newest.end)
            };
            let cursor = Selection {
                id: newest.id,
                start: head,
                end: head,
                reversed: false,
                goal: newest.goal,
            };
            self.store(snapshot, vec![cursor]);
        } else {
            self.store(snapshot, selections);
        }
    }

    /// Adds a selection with a new id.
    pub fn add(&mut self, snapshot: &BufferSnapshot, range: Range<usize>) -> SelectionId {
        let id = SelectionId(self.next_id);
        self.next_id += 1;
        let mut all = self.all(snapshot);
        all.push(Selection {
            id,
            start: range.start.min(range.end),
            end: range.start.max(range.end),
            reversed: range.start > range.end,
            goal: SelectionGoal::None,
        });
        self.store(snapshot, all);
        id
    }

    /// Ties every selection to visible text again, where it is now. See the crate docs.
    pub fn refresh(&mut self, snapshot: &BufferSnapshot) {
        let all = self.all(snapshot);
        self.store(snapshot, all);
    }

    /// Sorts, merges, clips and anchors `selections` (offsets in `snapshot`).
    fn store(&mut self, snapshot: &BufferSnapshot, mut selections: Vec<Selection<usize>>) {
        let clip = |o: usize| {
            snapshot
                .rope()
                .clip_offset(o.min(snapshot.len()), Bias::Left)
        };
        for s in &mut selections {
            s.start = clip(s.start);
            s.end = clip(s.end);
        }
        normalize(&mut selections);
        if selections.is_empty() {
            selections.push(Selection {
                id: SelectionId(self.next_id),
                start: 0,
                end: 0,
                reversed: false,
                goal: SelectionGoal::None,
            });
            self.next_id += 1;
        }
        self.selections = selections
            .into_iter()
            .map(|s| anchored(snapshot, s))
            .collect();
    }
}

fn anchored(snapshot: &BufferSnapshot, s: Selection<usize>) -> Selection<Anchor> {
    let (start, end) = if s.is_empty() {
        let a = snapshot.anchor_at(s.start, Bias::Left);
        (a, a)
    } else {
        (
            snapshot.anchor_at(s.start, Bias::Right),
            snapshot.anchor_at(s.end, Bias::Left),
        )
    };
    Selection {
        id: s.id,
        start,
        end,
        reversed: s.reversed && !s.is_empty(),
        goal: s.goal,
    }
}

/// Sorts by start and merges selections that overlap. Two selections that only touch are merged
/// when one of them is a cursor (a cursor at the edge of a selection would edit the same place);
/// two non-empty selections that touch stay apart. A merged selection keeps the newest id.
fn normalize(selections: &mut Vec<Selection<usize>>) {
    let sorted = selections
        .windows(2)
        .all(|w| w[0].start < w[1].start || (w[0].start == w[1].start && w[0].end <= w[1].end));
    if !sorted {
        selections.sort_by(|a, b| a.start.cmp(&b.start).then(a.end.cmp(&b.end)));
    }
    let mut out: Vec<Selection<usize>> = Vec::with_capacity(selections.len());
    for s in selections.drain(..) {
        if let Some(last) = out.last_mut() {
            let joins = match s.start.cmp(&last.end) {
                Ordering::Less => true,
                Ordering::Equal => s.is_empty() || last.is_empty(),
                Ordering::Greater => false,
            };
            if joins {
                last.end = last.end.max(s.end);
                if s.id > last.id {
                    last.id = s.id;
                    last.reversed = s.reversed;
                    last.goal = s.goal;
                }
                continue;
            }
        }
        out.push(s);
    }
    *selections = out;
}

/// What one command did: one operation, and the selections around it. An undo step restores
/// `before`; a redo step restores `after`.
#[derive(Clone, Debug)]
pub struct EditStep {
    /// The one operation the command added to the buffer's log.
    pub op: OpId,
    /// The transaction the operation belongs to: outside an open transaction the edit is a
    /// transaction of its own (`TransactionId(op)`), so one [`Buffer::undo`] takes the whole
    /// keystroke back. Inside an open transaction it is that transaction.
    pub transaction: TransactionId,
    /// How many ranges the operation has.
    pub ranges: usize,
    pub patch: Patch,
    pub before: SelectionSet,
    pub after: SelectionSet,
}

/// Types `text` at every selection, replacing what is selected, as one operation by `author`.
/// Each cursor ends up after the text it typed. `None` if nothing changed (empty text and only
/// cursors).
pub fn insert_at_selections(
    buffer: &mut Buffer,
    selections: &mut SelectionSet,
    text: &str,
    author: AuthorId,
) -> Option<EditStep> {
    let text: Arc<str> = text.into();
    let current = selections.all(buffer);
    let edits: Vec<(Range<usize>, Arc<str>)> =
        current.iter().map(|s| (s.range(), text.clone())).collect();
    run(buffer, selections, current, edits, author)
}

/// Backspace at every selection, as one operation: a cursor deletes the character before it, a
/// non-empty selection deletes itself. `None` if nothing changed (all cursors at the start).
pub fn delete_backward(
    buffer: &mut Buffer,
    selections: &mut SelectionSet,
    author: AuthorId,
) -> Option<EditStep> {
    let current = selections.all(buffer);
    let rope = buffer.rope();
    let empty: Arc<str> = "".into();
    let edits: Vec<(Range<usize>, Arc<str>)> = current
        .iter()
        .map(|s| {
            let start = if s.is_empty() && s.start > 0 {
                rope.clip_offset(s.start - 1, Bias::Left)
            } else {
                s.start
            };
            (start..s.end, empty.clone())
        })
        .collect();
    run(buffer, selections, current, edits, author)
}

/// Delete at every selection, as one operation: a cursor deletes the character after it, a
/// non-empty selection deletes itself. `None` if nothing changed (all cursors at the end).
pub fn delete_forward(
    buffer: &mut Buffer,
    selections: &mut SelectionSet,
    author: AuthorId,
) -> Option<EditStep> {
    let current = selections.all(buffer);
    let rope = buffer.rope();
    let len = buffer.len();
    let empty: Arc<str> = "".into();
    let edits: Vec<(Range<usize>, Arc<str>)> = current
        .iter()
        .map(|s| {
            let end = if s.is_empty() && s.end < len {
                rope.clip_offset(s.end + 1, Bias::Right)
            } else {
                s.end
            };
            (s.start..end, empty.clone())
        })
        .collect();
    run(buffer, selections, current, edits, author)
}

/// Applies `edits` (one per selection in `current`, sorted, not overlapping) as one operation and
/// puts a cursor after each edit's new text.
fn run(
    buffer: &mut Buffer,
    selections: &mut SelectionSet,
    current: Vec<Selection<usize>>,
    edits: Vec<(Range<usize>, Arc<str>)>,
    author: AuthorId,
) -> Option<EditStep> {
    // Where each cursor goes, in the text after the edit.
    let mut shift: isize = 0;
    let after: Vec<Selection<usize>> = current
        .iter()
        .zip(&edits)
        .map(|(s, (range, text))| {
            let head = (range.start as isize + shift) as usize + text.len();
            shift += text.len() as isize - range.len() as isize;
            Selection {
                id: s.id,
                start: head,
                end: head,
                reversed: false,
                goal: SelectionGoal::None,
            }
        })
        .collect();
    let ranges = edits
        .iter()
        .filter(|(r, t)| !r.is_empty() || !t.is_empty())
        .count();

    let before = selections.clone();
    // Ranges from resolved selections are always right; a refusal would change nothing.
    let applied = buffer.edit(author, edits).ok()??;
    selections.store(buffer, after);
    let transaction = buffer
        .transaction_of(applied.id)
        .expect("every edit of this buffer belongs to a transaction");
    Some(EditStep {
        op: applied.id,
        transaction,
        ranges,
        patch: applied.patch,
        before,
        after: selections.clone(),
    })
}

#[cfg(test)]
mod tests;
