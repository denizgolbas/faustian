//! The fragment tree and the insertion index.
//!
//! A buffer is a sequence of [`Fragment`]s in document order. A fragment is a run of bytes from
//! one insertion (one edit operation's new text): `insertion` names the operation, `start..start +
//! len` is the run's place inside that operation's text. Deleting text hides a fragment instead of
//! removing it (a tombstone), so a position inside deleted text still has a place in the document.
//!
//! Two trees:
//! - `SumTree<Fragment>`, in document order. Its summary adds up visible and deleted bytes and
//!   keeps the last [`OrderKey`], so it can be searched by visible offset, by full offset
//!   (tombstones included) or by key. It also keeps how far into the **base text** the fragments
//!   reach: pieces of one insertion stay in document order, so for that one insertion the tree can
//!   be searched by "byte `n` of the base text" directly.
//! - `SumTree<InsertionPiece>`, sorted by `(insertion, end)`, for every insertion but the base
//!   text. It answers "which fragment holds byte `n` of insertion `X`" for anchors, and yields
//!   that fragment's [`OrderKey`], which the fragment tree is then searched by.
//!
//! Most anchors in a file point into its base text, so most anchors are found with one search
//! in one tree.

use std::cmp::Ordering;
use std::sync::Arc;

use kod_sum_tree::{Bias, ContextLessSummary, Dimension, Item, KeyedItem, SeekTarget};

use crate::anchor::Anchor;
use crate::author::AuthorId;
use crate::clock::OpId;
use crate::order_key::OrderKey;

/// The operations that deleted a fragment. Almost always none or one; several once ED-S4-05 adds
/// undo (delete, undo, delete again by someone else).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Deletions {
    #[default]
    None,
    One(OpId),
    Many(Arc<[OpId]>),
}

impl Deletions {
    pub(crate) fn push(&mut self, id: OpId) {
        *self = match self {
            Deletions::None => Deletions::One(id),
            Deletions::One(first) => Deletions::Many([*first, id].into()),
            Deletions::Many(ids) => {
                Deletions::Many(ids.iter().copied().chain([id]).collect::<Vec<_>>().into())
            }
        };
    }

    pub(crate) fn as_slice(&self) -> &[OpId] {
        match self {
            Deletions::None => &[],
            Deletions::One(id) => std::slice::from_ref(id),
            Deletions::Many(ids) => ids,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Fragment {
    /// Fixes this fragment's place in the document; unique, and increasing in document order.
    pub(crate) key: OrderKey,
    /// The edit operation whose new text these bytes come from.
    pub(crate) insertion: OpId,
    /// Where this run starts inside the insertion's text.
    pub(crate) start: u32,
    /// Bytes; never 0.
    pub(crate) len: u32,
    /// Who made `insertion`.
    pub(crate) author: AuthorId,
    /// `false` for a tombstone. Its bytes then live in the deleted rope, not the visible one.
    pub(crate) visible: bool,
    pub(crate) deletions: Deletions,
}

impl Fragment {
    pub(crate) fn end(&self) -> u32 {
        self.start + self.len
    }

    /// Whether `anchor` is tied to a byte of this fragment: the byte before the anchor's offset
    /// for `Left`, the byte at it for `Right`. (An anchor at the outer edge of its whole
    /// insertion is tied to the nearest byte instead; this says `false` for those.)
    pub(crate) fn holds(&self, anchor: &Anchor) -> bool {
        self.insertion == anchor.insertion
            && match anchor.bias {
                Bias::Left => self.start < anchor.offset && anchor.offset <= self.end(),
                Bias::Right => self.start <= anchor.offset && anchor.offset < self.end(),
            }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct FragmentSummary {
    /// Bytes of visible text.
    pub(crate) visible: usize,
    /// Bytes held by tombstones.
    pub(crate) deleted: usize,
    /// Key of the last fragment ([`OrderKey::MIN`] for no fragments).
    pub(crate) max_key: OrderKey,
    /// Where the last piece of the base text ends inside the base text, deleted or not (0 for no
    /// piece of it). Pieces of the base text stay in document order, so this is also the largest
    /// such end.
    pub(crate) base_end: u32,
    /// Number of fragments.
    pub(crate) count: u32,
}

impl ContextLessSummary for FragmentSummary {
    fn zero() -> Self {
        FragmentSummary::default()
    }

    fn add_summary(&mut self, other: &Self) {
        self.visible += other.visible;
        self.deleted += other.deleted;
        if !other.max_key.is_min() {
            self.max_key = other.max_key.clone();
        }
        self.base_end = self.base_end.max(other.base_end);
        self.count += other.count;
    }
}

impl Item for Fragment {
    type Summary = FragmentSummary;

    fn summary(&self, _: ()) -> FragmentSummary {
        let len = self.len as usize;
        FragmentSummary {
            visible: if self.visible { len } else { 0 },
            deleted: if self.visible { 0 } else { len },
            max_key: self.key.clone(),
            base_end: if self.insertion == OpId::BASE {
                self.end()
            } else {
                0
            },
            count: 1,
        }
    }
}

/// Where a cursor stands in the fragment tree, in every coordinate at once.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FragPos<'a> {
    /// Key of the last fragment before this position; `None` at the start.
    pub(crate) key: Option<&'a OrderKey>,
    /// Visible bytes before this position.
    pub(crate) visible: usize,
    /// Visible and deleted bytes before this position.
    pub(crate) full: usize,
    /// Bytes of the base text (deleted or not) that lie before this position.
    pub(crate) base_end: u32,
}

impl<'a> Dimension<'a, FragmentSummary> for FragPos<'a> {
    fn zero(_: ()) -> Self {
        FragPos::default()
    }

    fn add_summary(&mut self, summary: &'a FragmentSummary, _: ()) {
        if !summary.max_key.is_min() {
            self.key = Some(&summary.max_key);
        }
        self.visible += summary.visible;
        self.full += summary.visible + summary.deleted;
        self.base_end = self.base_end.max(summary.base_end);
    }
}

/// Seek by visible byte offset.
pub(crate) struct ByVisible(pub(crate) usize);
/// Seek by offset in the full text (tombstones included).
pub(crate) struct ByFull(pub(crate) usize);
/// Seek by byte offset inside the base text (the insertion [`OpId::BASE`]).
pub(crate) struct ByBase(pub(crate) u32);
/// Seek to the fragment with this key.
pub(crate) struct ByKey<'k>(pub(crate) &'k OrderKey);

impl<'a> SeekTarget<'a, FragmentSummary, FragPos<'a>> for ByVisible {
    fn cmp(&self, at: &FragPos<'a>, _: ()) -> Ordering {
        Ord::cmp(&self.0, &at.visible)
    }
}

impl<'a> SeekTarget<'a, FragmentSummary, FragPos<'a>> for ByFull {
    fn cmp(&self, at: &FragPos<'a>, _: ()) -> Ordering {
        Ord::cmp(&self.0, &at.full)
    }
}

impl<'a> SeekTarget<'a, FragmentSummary, FragPos<'a>> for ByBase {
    fn cmp(&self, at: &FragPos<'a>, _: ()) -> Ordering {
        Ord::cmp(&self.0, &at.base_end)
    }
}

impl<'a> SeekTarget<'a, FragmentSummary, FragPos<'a>> for ByKey<'_> {
    fn cmp(&self, at: &FragPos<'a>, _: ()) -> Ordering {
        match at.key {
            Some(key) => Ord::cmp(self.0, key),
            None => Ordering::Greater,
        }
    }
}

/// One entry of the insertion index: the fragment that ends at byte `end` of `insertion`. The
/// base text has no entries; see the module docs.
///
/// Keyed by the fragment's end, not its start: the fragment holding byte `n` is then the first
/// entry with `end > n`, which the tree finds in one descent.
#[derive(Clone, Debug)]
pub(crate) struct InsertionPiece {
    pub(crate) insertion: OpId,
    pub(crate) end: u32,
    pub(crate) key: OrderKey,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct PieceKey {
    pub(crate) insertion: OpId,
    pub(crate) end: u32,
}

impl ContextLessSummary for PieceKey {
    fn zero() -> Self {
        PieceKey {
            insertion: OpId::MIN,
            end: 0,
        }
    }

    fn add_summary(&mut self, other: &Self) {
        // Entries are sorted, so the sum is the last (largest) key.
        if *other > *self {
            *self = *other;
        }
    }
}

impl Item for InsertionPiece {
    type Summary = PieceKey;

    fn summary(&self, _: ()) -> PieceKey {
        self.key()
    }
}

impl KeyedItem for InsertionPiece {
    type Key = PieceKey;

    fn key(&self) -> PieceKey {
        PieceKey {
            insertion: self.insertion,
            end: self.end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::ReplicaId;

    #[test]
    fn deletions_grow_from_none_to_many() {
        let id = |lamport| OpId {
            lamport,
            replica: ReplicaId(0),
        };
        let mut d = Deletions::None;
        assert!(d.as_slice().is_empty());
        d.push(id(4));
        assert_eq!(d.as_slice(), &[id(4)]);
        d.push(id(9));
        d.push(id(12));
        assert_eq!(d.as_slice(), &[id(4), id(9), id(12)]);
    }
}
