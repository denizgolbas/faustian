//! `Buffer` and `BufferSnapshot`: the fragment tree, edits, the operation log and anchors.

use std::ops::{Deref, Range};
use std::sync::Arc;

use kod_rope::{Bias, Rope};
use kod_sum_tree::{Cursor, Edit as TreeEdit, SumTree};

use crate::anchor::{Anchor, ToOffset};
use crate::author::{Author, AuthorId, Authors};
use crate::clock::{LamportClock, OpId, ReplicaId, Version};
use crate::fragment::{
    ByBase, ByFull, ByKey, ByVisible, Deletions, FragPos, Fragment, InsertionPiece, PieceKey,
};
use crate::history::History;
use crate::operation::{Applied, ApplyError, Edit, EditError, FullOffset, Operation, Patch};
use crate::order_key::{Near, OrderKey};
use crate::undo::UndoCounts;

/// Names a buffer; chosen by whoever makes it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct BufferId(pub u64);

/// An immutable view of a buffer. `clone` is O(1) (it shares the trees), and a snapshot can go to
/// any thread.
#[derive(Clone)]
pub struct BufferSnapshot {
    id: BufferId,
    /// The text the user sees.
    pub(crate) visible: Rope,
    /// The bytes of all tombstones, in document order.
    pub(crate) deleted: Rope,
    pub(crate) fragments: SumTree<Fragment>,
    pub(crate) insertions: SumTree<InsertionPiece>,
    /// Number of entries in `insertions`.
    index_len: usize,
    authors: Arc<Vec<Author>>,
    pub(crate) version: Version,
    /// How often each edit was undone (ED-S4-05). Shared with the buffer until the next undo.
    pub(crate) undo: Arc<UndoCounts>,
    /// How often the order keys were renumbered.
    rekeys: u32,
}

/// A text buffer with one writer. Dereferences to its current [`BufferSnapshot`].
pub struct Buffer {
    pub(crate) snapshot: BufferSnapshot,
    pub(crate) clock: LamportClock,
    authors: Authors,
    pub(crate) operations: Vec<Operation>,
    /// Transactions and what selective undo needs to know about each edit.
    pub(crate) history: History,
}

/// A run of visible text that came from one insertion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// Visible byte range.
    pub range: Range<usize>,
    /// The operation that inserted the text.
    pub insertion: OpId,
    /// Who made that operation.
    pub author: AuthorId,
}

/// One fragment, as tests see it.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FragmentInfo {
    /// The operation whose text the fragment is.
    pub insertion: OpId,
    /// The fragment's bytes inside the insertion's text.
    pub range: Range<u32>,
    /// Who made that operation.
    pub author: AuthorId,
    /// Whether the text is visible (not a tombstone).
    pub visible: bool,
    /// The operations that deleted it.
    pub deleted_by: Vec<OpId>,
}

/// Sizes of a snapshot's internals, for measurements.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BufferStats {
    /// Fragments, tombstones included.
    pub fragments: usize,
    /// Fragments that are deleted.
    pub tombstones: usize,
    /// Bytes of visible text.
    pub visible_bytes: usize,
    /// Bytes of deleted text still kept.
    pub deleted_bytes: usize,
    /// Digits of the longest order key, and of all keys together.
    pub max_key_digits: usize,
    /// Digits of all keys together.
    pub total_key_digits: usize,
    /// How often the order keys were renumbered since the buffer was made.
    pub rekeys: u32,
}

impl Buffer {
    /// A buffer holding `base`, written by replica 0.
    ///
    /// [`EditError::TooLarge`] if `base` is 4 GiB or larger (such files go to the big-file
    /// viewer).
    pub fn new(id: BufferId, base: Rope, base_author: Author) -> Result<Self, EditError> {
        Self::with_replica(id, ReplicaId(0), base, base_author)
    }

    /// Like [`Buffer::new`], for another replica. The base text is insertion [`OpId::BASE`] on
    /// every replica.
    pub fn with_replica(
        id: BufferId,
        replica: ReplicaId,
        base: Rope,
        base_author: Author,
    ) -> Result<Self, EditError> {
        let len = u32::try_from(base.len()).map_err(|_| EditError::TooLarge)?;
        let mut authors = Authors::default();
        // The first author of an empty table is always 0.
        let author = authors.intern(base_author).unwrap_or(AuthorId(0));
        let mut clock = LamportClock::new(replica);
        clock.observe(OpId::BASE);

        let mut fragments = SumTree::new(());
        if len > 0 {
            fragments.push(
                Fragment {
                    key: OrderKey::spaced(0, 1),
                    insertion: OpId::BASE,
                    start: 0,
                    len,
                    author,
                    visible: true,
                    deletions: Deletions::None,
                },
                (),
            );
        }

        Ok(Buffer {
            snapshot: BufferSnapshot {
                id,
                visible: base,
                deleted: Rope::new(),
                fragments,
                insertions: SumTree::new(()),
                index_len: 0,
                authors: authors.list().clone(),
                version: Version(OpId::BASE),
                undo: Arc::default(),
                rekeys: 0,
            },
            clock,
            authors,
            operations: Vec::new(),
            history: History::default(),
        })
    }

    /// The current state; O(1).
    pub fn snapshot(&self) -> BufferSnapshot {
        self.snapshot.clone()
    }

    /// The replica this buffer makes operations as.
    pub fn replica(&self) -> ReplicaId {
        self.clock.replica()
    }

    /// The buffer's Lamport clock.
    pub fn clock(&self) -> &LamportClock {
        &self.clock
    }

    /// Every operation made on or applied to this buffer after the base text, in order.
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }

    /// The id of `author` in this buffer; the same author always gets the same id.
    ///
    /// [`EditError::TooManyAuthors`] when `author` is new and the buffer has 65,536 authors
    /// already.
    pub fn intern_author(&mut self, author: Author) -> Result<AuthorId, EditError> {
        let id = self
            .authors
            .intern(author)
            .ok_or(EditError::TooManyAuthors)?;
        if !Arc::ptr_eq(&self.snapshot.authors, self.authors.list()) {
            self.snapshot.authors = self.authors.list().clone();
        }
        Ok(id)
    }

    /// Whether edits by `author` may be made now: it is an author of this buffer, and no
    /// transaction by someone else is open.
    pub(crate) fn check_author(&self, author: AuthorId) -> Result<(), EditError> {
        if author.0 as usize >= self.snapshot.authors.len() {
            return Err(EditError::UnknownAuthor { author });
        }
        match self.history.open_author() {
            Some(open) if open != author => {
                Err(EditError::AnotherAuthorsTransaction { open, author })
            }
            _ => Ok(()),
        }
    }

    /// Replaces each range with its text, as **one** operation by `author`.
    ///
    /// Ranges are positions in the current text ([`usize`], [`kod_rope::Point`], [`Anchor`], …),
    /// sorted and not overlapping. Entries that change nothing (empty range, empty text) are
    /// dropped; if none is left there is no operation and the result is `None`.
    ///
    /// Where the new text goes among tombstones: right after the character before the end of the
    /// range. So a replacement sits right after the text it replaced, and plain inserted text sits
    /// right after the visible character on its left, before any deleted text at that spot.
    ///
    /// The operation joins the open transaction ([`Buffer::start_transaction`]); outside one it is
    /// a transaction of its own, so one call is one undo step whatever the number of ranges.
    ///
    /// Nothing is clipped. Every range is checked before anything changes; on an error
    /// ([`EditError`]: an unknown author, another author's open transaction, a position the text
    /// does not have, a range that is reversed, past the end, inside a char or out of order, new
    /// text of 4 GiB or more) the buffer is unchanged.
    pub fn edit<I, S, T>(
        &mut self,
        author: AuthorId,
        edits: I,
    ) -> Result<Option<Applied>, EditError>
    where
        I: IntoIterator<Item = (Range<S>, T)>,
        S: ToOffset,
        T: Into<Arc<str>>,
    {
        self.check_author(author)?;
        let mut resolved: Vec<(Range<usize>, Arc<str>)> = Vec::new();
        let mut floor = 0;
        let mut inserted: usize = 0;
        for (index, (range, text)) in edits.into_iter().enumerate() {
            let (Some(start), Some(end)) = (
                range.start.to_edit_offset(&self.snapshot),
                range.end.to_edit_offset(&self.snapshot),
            ) else {
                return Err(EditError::NoSuchPosition { index });
            };
            self.snapshot
                .visible
                .check_range(start..end)
                .map_err(|error| EditError::BadRange { index, error })?;
            if start < floor {
                return Err(EditError::Unsorted { index });
            }
            floor = end;
            let text: Arc<str> = text.into();
            inserted = inserted.saturating_add(text.len());
            if start < end || !text.is_empty() {
                resolved.push((start..end, text));
            }
        }
        if u32::try_from(inserted).is_err() {
            return Err(EditError::TooLarge);
        }
        if resolved.is_empty() {
            return Ok(None);
        }

        let id = self.clock.peek().ok_or(EditError::ClockExhausted)?;
        let version = self.snapshot.version;
        let (ranges, patch, deleted) = self
            .snapshot
            .apply_edits(id, author, Coord::Visible, &resolved)
            .ok_or(EditError::Inconsistent)?;
        self.clock.observe(id);
        self.record_edit(id, author, chunk_ends(&resolved), deleted, true);
        self.operations.push(Operation::Edit {
            id,
            author,
            version,
            ranges,
            new_text: resolved.into_iter().map(|(_, text)| text).collect(),
        });
        Ok(Some(Applied { id, patch }))
    }

    /// Applies an operation taken from another buffer's log.
    ///
    /// The operation must be the next one in line: made on exactly this buffer's current state.
    /// Applying a whole log in order to a buffer with the same base text and the same authors
    /// (interned in the same order) rebuilds the same text, tombstones, undo state and anchors.
    ///
    /// The log is not trusted: it may come from disk or from another process. An operation that
    /// does not fit this buffer (wrong state, an id that is not the next one, an unknown author,
    /// ranges that are out of order, out of bounds or inside a character, an undo of something
    /// that is not an edit here) is refused with an [`ApplyError`] and changes nothing.
    pub fn apply(&mut self, operation: &Operation) -> Result<Applied, ApplyError> {
        if self.history.is_open() {
            return Err(ApplyError::TransactionOpen);
        }
        let (id, author, version) = (operation.id(), operation.author(), operation.version());
        if version != self.snapshot.version {
            return Err(ApplyError::VersionMismatch {
                buffer: self.snapshot.version,
                operation: version,
            });
        }
        if self.snapshot.version.observed(id) {
            return Err(ApplyError::StaleId { id });
        }
        // One line of history: the next operation has the next timestamp. This also keeps a forged
        // id from using up the clock (`OpId::MAX` and the last timestamp are never given out).
        let expected = self.snapshot.version.last_op().lamport + 1;
        if id.lamport != expected || id >= OpId::MAX || id.lamport >= u32::MAX - 1 {
            return Err(ApplyError::IdGap { id, expected });
        }
        if author.0 as usize >= self.snapshot.authors.len() {
            return Err(ApplyError::UnknownAuthor { author });
        }
        let (ranges, new_text) = match operation {
            Operation::Edit {
                ranges, new_text, ..
            } => (ranges, new_text),
            Operation::Undo { counts, .. } => return self.apply_undo(operation, id, counts),
        };
        if ranges.len() != new_text.len() {
            return Err(ApplyError::BadRanges);
        }
        let full_len = self.snapshot.full_len();
        let mut floor = 0;
        let mut inserted: usize = 0;
        let mut removed = 0;
        let mut edits = Vec::with_capacity(ranges.len());
        for (range, text) in ranges.iter().zip(new_text) {
            let range = range.start.0..range.end.0;
            if range.start > range.end || range.end > full_len || range.start < floor {
                return Err(ApplyError::BadRanges);
            }
            for end in [range.start, range.end] {
                if !self.snapshot.full_is_char_boundary(end) {
                    return Err(ApplyError::NotCharBoundary {
                        offset: FullOffset(end),
                    });
                }
            }
            inserted = inserted.saturating_add(text.len());
            removed += self.snapshot.visible_before_full(range.end)
                - self.snapshot.visible_before_full(range.start);
            floor = range.end;
            edits.push((range, text.clone()));
        }
        if u32::try_from(inserted).is_err() {
            return Err(ApplyError::TooLarge);
        }
        if inserted == 0 && removed == 0 {
            return Err(ApplyError::Empty);
        }

        let (_, patch, deleted) = self
            .snapshot
            .apply_edits(id, author, Coord::Full, &edits)
            .ok_or(ApplyError::Inconsistent)?;
        self.clock.observe(id);
        self.record_edit(id, author, chunk_ends(&edits), deleted, false);
        self.operations.push(operation.clone());
        Ok(Applied { id, patch })
    }
}

/// Where each range's new text ends inside the operation's joined text.
/// The caller has checked that the texts together are under 4 GiB.
fn chunk_ends(edits: &[(Range<usize>, Arc<str>)]) -> Vec<u32> {
    let mut end: u32 = 0;
    edits
        .iter()
        .map(|(_, text)| {
            end = end.saturating_add(u32::try_from(text.len()).unwrap_or(u32::MAX));
            end
        })
        .collect()
}

impl Deref for Buffer {
    type Target = BufferSnapshot;

    fn deref(&self) -> &BufferSnapshot {
        &self.snapshot
    }
}

impl BufferSnapshot {
    /// The buffer's id.
    pub fn id(&self) -> BufferId {
        self.id
    }

    /// The visible text.
    pub fn rope(&self) -> &Rope {
        &self.visible
    }

    /// The bytes of all deleted text still kept, in document order.
    pub fn deleted_rope(&self) -> &Rope {
        &self.deleted
    }

    /// The visible text as a `String`.
    pub fn text(&self) -> String {
        self.visible.to_string()
    }

    /// Bytes of visible text.
    pub fn len(&self) -> usize {
        self.visible.len()
    }

    /// Whether there is no visible text.
    pub fn is_empty(&self) -> bool {
        self.visible.is_empty()
    }

    /// Bytes of visible and deleted text together.
    pub fn full_len(&self) -> usize {
        self.visible.len() + self.deleted.len()
    }

    /// Which operations this state contains.
    pub fn version(&self) -> Version {
        self.version
    }

    /// The author behind `id`; `None` if `id` is not an author of this buffer.
    pub fn author(&self, id: AuthorId) -> Option<&Author> {
        self.authors.get(id.0 as usize)
    }

    /// Every author seen so far; the index is the [`AuthorId`].
    pub fn authors(&self) -> &[Author] {
        &self.authors
    }

    // ---- anchors ----

    /// An anchor at `position`, tied to the character before it (`Left`) or after it (`Right`).
    ///
    /// A position inside a char moves to the char's start (`Left`) or end (`Right`) first. With no
    /// character on that side (`Left` at the start, `Right` at the end) the result is
    /// [`Anchor::MIN`] or [`Anchor::MAX`].
    pub fn anchor_at<T: ToOffset>(&self, position: T, bias: Bias) -> Anchor {
        let offset = self.visible.clip_offset(position.to_offset(self), bias);
        match bias {
            Bias::Left if offset == 0 => Anchor::MIN,
            Bias::Right if offset == self.len() => Anchor::MAX,
            _ => {
                // Left: the fragment whose last byte is before `offset`. Right: the one holding
                // the byte at `offset`. Tombstones have no visible bytes, so neither search can
                // stop on one.
                let (start, _, fragment) =
                    self.fragments
                        .find::<FragPos, _>((), &ByVisible(offset), bias);
                // Every offset inside the text has a fragment on both sides.
                let Some(fragment) = fragment else {
                    return if bias == Bias::Left {
                        Anchor::MIN
                    } else {
                        Anchor::MAX
                    };
                };
                debug_assert!(fragment.visible);
                Anchor {
                    insertion: fragment.insertion,
                    offset: fragment.start + (offset - start.visible) as u32,
                    bias,
                }
            }
        }
    }

    /// An anchor that stays before text inserted at `position`.
    pub fn anchor_before<T: ToOffset>(&self, position: T) -> Anchor {
        self.anchor_at(position, Bias::Left)
    }

    /// An anchor that stays after text inserted at `position`.
    pub fn anchor_after<T: ToOffset>(&self, position: T) -> Anchor {
        self.anchor_at(position, Bias::Right)
    }

    /// Where `anchor` is now, as a byte offset in the visible text.
    ///
    /// An anchor carries no buffer identity (see [`Anchor`]). Giving this an anchor from an
    /// unrelated buffer is a caller's mistake that is **not always caught**: if this buffer
    /// happens to have an insertion with the same id that is long enough, the answer is a
    /// plausible but meaningless offset. Use [`BufferSnapshot::try_resolve`] for anchors that come
    /// from outside (disk, another process).
    ///
    /// If this buffer has no text for the anchor's insertion and offset, the answer is 0, the
    /// start of the text. Reads clip; an edit refuses such an anchor
    /// ([`crate::EditError::NoSuchPosition`]).
    pub fn resolve(&self, anchor: &Anchor) -> usize {
        self.try_resolve(anchor).unwrap_or(0)
    }

    /// Like [`BufferSnapshot::resolve`], but `None` instead of a panic when this buffer has no
    /// text for the anchor's insertion and offset. It cannot tell an anchor of an unrelated
    /// buffer that happens to fit; see [`BufferSnapshot::resolve`].
    pub fn try_resolve(&self, anchor: &Anchor) -> Option<usize> {
        if let Some(offset) = self.resolve_sentinel(anchor) {
            return Some(offset);
        }
        let (start, fragment) = self.locate(anchor)?;
        Some(start.visible + offset_in(fragment, anchor))
    }

    /// The fragment `anchor` is tied to and the position of that fragment's start. Not for
    /// [`Anchor::MIN`] and [`Anchor::MAX`].
    pub(crate) fn locate(&self, anchor: &Anchor) -> Option<(FragPos<'_>, &Fragment)> {
        if anchor.insertion == OpId::BASE {
            let find = |bias| {
                let (start, _, fragment) =
                    self.fragments
                        .find::<FragPos, _>((), &ByBase(anchor.offset), bias);
                fragment.map(|fragment| (start, fragment))
            };
            // A `Right` anchor at the very end of the base text has no byte after it there; tie
            // it to the last byte instead. (`anchor_at` never makes one.)
            find(base_bias(anchor)).or_else(|| find(Bias::Left))
        } else {
            let piece = self.piece_for(anchor)?;
            let (start, _, fragment) =
                self.fragments
                    .find::<FragPos, _>((), &ByKey(&piece.key), Bias::Left);
            Some((start, fragment?))
        }
    }

    /// Where `anchor` is in the full text (visible text and tombstones together).
    ///
    /// Unlike [`BufferSnapshot::resolve`], this tells apart anchors inside deleted text, and it
    /// never changes its order: if one anchor is before another here, it is so in every later
    /// snapshot. Use it (or [`BufferSnapshot::cmp_anchors`]) to keep anchors sorted.
    ///
    /// If this buffer has no text for the anchor's insertion and offset, the answer is 0, as for
    /// [`BufferSnapshot::resolve`].
    pub fn full_offset(&self, anchor: &Anchor) -> FullOffset {
        if anchor.insertion == OpId::MIN {
            return FullOffset(0);
        }
        if anchor.insertion == OpId::MAX {
            return FullOffset(self.full_len());
        }
        let Some((start, fragment)) = self.locate(anchor) else {
            return FullOffset(0);
        };
        let inside = anchor
            .offset
            .saturating_sub(fragment.start)
            .min(fragment.len);
        FullOffset(start.full + inside as usize)
    }

    /// Document order of two anchors: by place in the full text, and at one place `Left` (tied to
    /// the text before it) before `Right` (tied to the text after it).
    ///
    /// An anchor this buffer has no text for counts as the start of the text (see
    /// [`BufferSnapshot::full_offset`]).
    pub fn cmp_anchors(&self, a: &Anchor, b: &Anchor) -> std::cmp::Ordering {
        let place = |anchor: &Anchor| (self.full_offset(anchor), anchor.bias);
        place(a).cmp(&place(b))
    }

    /// Resolves many anchors at once. The result is in the order of the input.
    ///
    /// With many anchors for the number of fragments, no anchor is searched for:
    /// - anchors in document order (selections, diagnostics and hunks are kept that way, see
    ///   [`BufferSnapshot::cmp_anchors`]) are found in one walk over the fragments;
    /// - anchors in any other order are sorted first, then found in one walk over the insertion
    ///   index and one over the fragments.
    ///
    /// With few anchors each one is searched for in the trees, which is cheaper than a walk.
    ///
    /// Each answer is what [`BufferSnapshot::resolve`] gives for that anchor, so an anchor this
    /// buffer has no text for gives 0; check anchors from outside with
    /// [`BufferSnapshot::try_resolve`] first.
    pub fn resolve_many<'a>(&self, anchors: impl IntoIterator<Item = &'a Anchor>) -> Vec<usize> {
        let anchors: Vec<&Anchor> = anchors.into_iter().collect();
        let fragments = self.fragments.summary().count as usize;
        let at_most_per_anchor = |n: usize| anchors.len().saturating_mul(n) >= fragments;
        if anchors.len() >= WALK_FROM_ANCHORS {
            if at_most_per_anchor(IN_ORDER_FRAGMENTS_PER_ANCHOR)
                && self.looks_in_order(&anchors)
                && let Some(offsets) = self.resolve_in_order(&anchors)
            {
                return offsets;
            }
            if at_most_per_anchor(SORTED_FRAGMENTS_PER_ANCHOR)
                && let Some(offsets) = self.resolve_by_walks(&anchors)
            {
                return offsets;
            }
        }
        self.resolve_by_searches(&anchors)
    }

    /// Resolves anchors in any order by searching the trees: the anchors into the base text in
    /// one sorted pass of a cursor, the others through the insertion index.
    pub(crate) fn resolve_by_searches(&self, anchors: &[&Anchor]) -> Vec<usize> {
        let mut offsets = Vec::with_capacity(anchors.len());
        // Anchors into the base text, and (fragment key, anchor) for the others; each with its
        // index in `offsets`.
        let mut base: Vec<(&Anchor, u32)> = Vec::with_capacity(anchors.len());
        let mut keyed: Vec<(&OrderKey, &Anchor, u32)> = Vec::new();
        for &anchor in anchors {
            let index = offsets.len() as u32;
            match self.resolve_sentinel(anchor) {
                Some(offset) => offsets.push(offset),
                None => {
                    if anchor.insertion == OpId::BASE {
                        base.push((anchor, index));
                    } else if let Some(piece) = self.piece_for(anchor) {
                        keyed.push((&piece.key, anchor, index));
                    }
                    // An anchor of no insertion here keeps 0, as `resolve` gives it.
                    offsets.push(0);
                }
            }
        }

        // Pieces of the base text are in document order, so sorting by offset inside the base
        // text sorts by position. `Left` before `Right` at one offset: `Left` names the byte
        // before the offset.
        let place = |anchor: &Anchor| (anchor.offset, anchor.bias);
        if !base.is_sorted_by_key(|(anchor, _)| place(anchor)) {
            base.sort_unstable_by_key(|(anchor, _)| place(anchor));
        }
        let mut cursor = self.fragments.cursor::<FragPos>(());
        let mut sought = false;
        let mut current: Option<&Fragment> = None;
        for (anchor, index) in base {
            // Skip the search when the anchor is in the piece the cursor is already on.
            let here = current.is_some_and(|fragment| fragment.holds(anchor));
            if !here {
                let target = ByBase(anchor.offset);
                if sought {
                    cursor.seek_forward(&target, base_bias(anchor));
                } else {
                    cursor.seek(&target, base_bias(anchor));
                    sought = true;
                }
                current = cursor.item();
            }
            if let Some(slot) = offsets.get_mut(index as usize) {
                *slot = match current {
                    Some(fragment) => cursor.start().visible + offset_in(fragment, anchor),
                    // Off the end of the base text, which only a hand-made anchor can be.
                    None => self.resolve(anchor),
                };
            }
        }

        if !keyed.is_sorted_by(|a, b| a.0 <= b.0) {
            keyed.sort_unstable_by(|a, b| a.0.cmp(b.0));
        }
        let mut cursor = self.fragments.cursor::<FragPos>(());
        let mut sought = false;
        for (key, anchor, index) in keyed {
            if sought {
                cursor.seek_forward(&ByKey(key), Bias::Left);
            } else {
                cursor.seek(&ByKey(key), Bias::Left);
                sought = true;
            }
            // The insertion index names only fragments the tree has.
            if let (Some(fragment), Some(slot)) = (cursor.item(), offsets.get_mut(index as usize)) {
                *slot = cursor.start().visible + offset_in(fragment, anchor);
            }
        }
        offsets
    }

    /// A cheap guess at whether `anchors` are in document order: a few of them, evenly spread,
    /// are looked up and must come out in order. Keeps [`BufferSnapshot::resolve_in_order`] from
    /// walking the fragments in vain for input that is plainly shuffled.
    fn looks_in_order(&self, anchors: &[&Anchor]) -> bool {
        const SAMPLES: usize = 8;
        let mut previous = 0;
        for i in 0..SAMPLES {
            let at = i * anchors.len().saturating_sub(1) / (SAMPLES - 1);
            let Some(offset) = anchors.get(at).and_then(|anchor| self.try_resolve(anchor)) else {
                return false;
            };
            if offset < previous {
                return false;
            }
            previous = offset;
        }
        true
    }

    /// Resolves anchors that are in document order by walking the fragments once, comparing each
    /// fragment with the next anchor: O(fragments + anchors), no searches.
    ///
    /// Anchors at one position may be tied to neighbouring fragments in either order (a `Right`
    /// anchor listed before a `Left` one, anchors inside deleted text), so the last few fragments
    /// passed are checked first. `None` as soon as an anchor is found neither there nor further
    /// on: the input was not in document order, or the anchor needs the careful search.
    pub(crate) fn resolve_in_order(&self, anchors: &[&Anchor]) -> Option<Vec<usize>> {
        const RECENT: usize = 8;
        let mut recent: [Option<(&Fragment, usize)>; RECENT] = [None; RECENT];
        let mut passed = 0;
        let mut fragments = self.fragments.iter();
        // Visible bytes before the next fragment `fragments` yields.
        let mut visible = 0;
        let mut offsets = Vec::with_capacity(anchors.len());
        'anchors: for anchor in anchors {
            if let Some(offset) = self.resolve_sentinel(anchor) {
                offsets.push(offset);
                continue;
            }
            for (fragment, start) in recent.iter().flatten() {
                if fragment.holds(anchor) {
                    offsets.push(start + offset_in(fragment, anchor));
                    continue 'anchors;
                }
            }
            loop {
                let fragment = fragments.next()?;
                let start = visible;
                if fragment.visible {
                    visible += fragment.len as usize;
                }
                if let Some(slot) = recent.get_mut(passed % RECENT) {
                    *slot = Some((fragment, start));
                }
                passed += 1;
                if fragment.holds(anchor) {
                    offsets.push(start + offset_in(fragment, anchor));
                    break;
                }
            }
        }
        Some(offsets)
    }

    /// Resolves anchors in any order with one walk over the fragments: sorts them, looks up the
    /// fragment keys of those outside the base text (in one walk over the insertion index when
    /// they are many), sorts those by key, and reads all offsets off the walk.
    /// O(fragments + anchors · log anchors).
    ///
    /// `None` if an anchor is not found that way: it is unknown here, or sits at the outer edge of
    /// its insertion (which [`BufferSnapshot::anchor_at`] never produces) and needs the search.
    pub(crate) fn resolve_by_walks(&self, anchors: &[&Anchor]) -> Option<Vec<usize>> {
        let mut offsets = vec![0; anchors.len()];
        // (offset, bias, index) of anchors into the base text; (insertion, offset, bias, index)
        // of the others. Sorting the first puts them in document order; sorting the second puts
        // them in the order of the insertion index.
        let mut base: Vec<(u32, Bias, u32)> = Vec::with_capacity(anchors.len());
        let mut other: Vec<(OpId, u32, Bias, u32)> = Vec::new();
        for (index, (anchor, slot)) in anchors.iter().zip(offsets.iter_mut()).enumerate() {
            if let Some(offset) = self.resolve_sentinel(anchor) {
                *slot = offset;
            } else if anchor.insertion == OpId::BASE {
                base.push((anchor.offset, anchor.bias, index as u32));
            } else {
                other.push((anchor.insertion, anchor.offset, anchor.bias, index as u32));
            }
        }
        base.sort_unstable();
        other.sort_unstable();

        // The fragment key of each of the others, with the key's first digit in front so that
        // sorting rarely has to follow the reference.
        let mut keyed: Vec<(u64, &OrderKey, u32)> = Vec::with_capacity(other.len());
        if other.len().saturating_mul(IN_ORDER_FRAGMENTS_PER_ANCHOR) >= self.index_len {
            // Many of them: one walk over the index. The entry of an anchor is the first one at
            // or past (insertion, offset); `Right` also passes an entry that ends at its offset.
            let mut entries = self.insertions.iter().peekable();
            for (insertion, offset, bias, index) in other {
                let target = (insertion, offset);
                while entries.peek().is_some_and(|entry| {
                    let end = (entry.insertion, entry.end);
                    end < target || (bias == Bias::Right && end == target)
                }) {
                    entries.next();
                }
                let entry = entries
                    .peek()
                    .filter(|entry| entry.insertion == insertion)?;
                keyed.push((entry.key.first_digit(), &entry.key, index));
            }
        } else {
            // Few of them among many entries: search for each.
            for (.., index) in other {
                let entry = self.piece_for(anchors.get(index as usize)?)?;
                keyed.push((entry.key.first_digit(), &entry.key, index));
            }
        }
        keyed.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));

        // Both lists are now in document order; one walk over the fragments serves both.
        let mut base = base.into_iter().peekable();
        let mut keyed = keyed.into_iter().peekable();
        let mut visible = 0;
        for fragment in self.fragments.iter() {
            if fragment.insertion == OpId::BASE {
                while let Some(&(.., index)) = base.peek() {
                    let anchor = anchors.get(index as usize)?;
                    if !fragment.holds(anchor) {
                        break;
                    }
                    *offsets.get_mut(index as usize)? = visible + offset_in(fragment, anchor);
                    base.next();
                }
            } else {
                while let Some(&(.., index)) = keyed.peek() {
                    let anchor = anchors.get(index as usize)?;
                    if !fragment.holds(anchor) {
                        break;
                    }
                    *offsets.get_mut(index as usize)? = visible + offset_in(fragment, anchor);
                    keyed.next();
                }
            }
            if fragment.visible {
                visible += fragment.len as usize;
            }
            if base.peek().is_none() && keyed.peek().is_none() {
                return Some(offsets);
            }
        }
        (base.peek().is_none() && keyed.peek().is_none()).then_some(offsets)
    }

    fn resolve_sentinel(&self, anchor: &Anchor) -> Option<usize> {
        if anchor.insertion == OpId::MIN {
            Some(0)
        } else if anchor.insertion == OpId::MAX {
            Some(self.len())
        } else {
            None
        }
    }

    /// The index entry of the fragment `anchor` is tied to (not for anchors into the base text).
    ///
    /// Entries are keyed by fragment end. `Left` wants the fragment whose bytes end at or after
    /// `offset` (the byte before the anchor), `Right` the one that ends after it (the byte at the
    /// anchor); both are "the first entry at or past the target", with the bias deciding ties.
    pub(crate) fn piece_for(&self, anchor: &Anchor) -> Option<&InsertionPiece> {
        let target = PieceKey {
            insertion: anchor.insertion,
            end: anchor.offset,
        };
        let (_, _, piece) = self
            .insertions
            .find::<PieceKey, _>((), &target, anchor.bias);
        match piece {
            Some(piece) if piece.insertion == anchor.insertion => Some(piece),
            // A `Right` anchor at the very end of its insertion has no byte after it there; tie
            // it to the last byte instead. (`anchor_at` never makes one.)
            _ if anchor.bias == Bias::Right => {
                let (_, _, piece) = self.insertions.find::<PieceKey, _>((), &target, Bias::Left);
                piece.filter(|piece| piece.insertion == anchor.insertion)
            }
            _ => None,
        }
    }

    // ---- authors of the text ----

    /// The runs of visible text inside `range`, each with the operation and author that inserted
    /// it, in document order. Runs are clipped to `range`.
    pub fn spans_in_range(&self, range: Range<usize>) -> impl Iterator<Item = Span> + '_ {
        let end = range.end.min(self.len());
        let mut cursor = self.fragments.cursor::<FragPos>(());
        cursor.seek(&ByVisible(range.start), Bias::Right);
        std::iter::from_fn(move || {
            loop {
                let fragment = cursor.item()?;
                let start = cursor.start().visible;
                if start >= end {
                    return None;
                }
                cursor.next();
                if fragment.visible {
                    return Some(Span {
                        range: start.max(range.start)..(start + fragment.len as usize).min(end),
                        insertion: fragment.insertion,
                        author: fragment.author,
                    });
                }
            }
        })
    }

    /// The operation and author that inserted the byte at `offset`; `None` at or past the end.
    pub fn author_at(&self, offset: usize) -> Option<(OpId, AuthorId)> {
        if offset >= self.len() {
            return None;
        }
        let (_, _, fragment) =
            self.fragments
                .find::<FragPos, _>((), &ByVisible(offset), Bias::Right);
        fragment.map(|fragment| (fragment.insertion, fragment.author))
    }

    // ---- measurements and checks ----

    /// Sizes of the internals, for measurements.
    pub fn stats(&self) -> BufferStats {
        let mut stats = BufferStats {
            visible_bytes: self.visible.len(),
            deleted_bytes: self.deleted.len(),
            rekeys: self.rekeys,
            ..BufferStats::default()
        };
        for fragment in self.fragments.iter() {
            let digits = fragment.key.digits().len();
            stats.fragments += 1;
            stats.tombstones += usize::from(!fragment.visible);
            stats.max_key_digits = stats.max_key_digits.max(digits);
            stats.total_key_digits += digits;
        }
        stats
    }

    /// Visible and deleted text together, in document order (for tests).
    pub fn full_text(&self) -> String {
        let mut text = String::with_capacity(self.full_len());
        let (mut visible, mut deleted) = (0, 0);
        for fragment in self.fragments.iter() {
            let len = fragment.len as usize;
            if fragment.visible {
                text.extend(self.visible.chunks_in_range(visible..visible + len));
                visible += len;
            } else {
                text.extend(self.deleted.chunks_in_range(deleted..deleted + len));
                deleted += len;
            }
        }
        text
    }

    /// Every fragment, in document order (for tests).
    #[doc(hidden)]
    pub fn fragments_for_test(&self) -> Vec<FragmentInfo> {
        self.fragments
            .iter()
            .map(|fragment| FragmentInfo {
                insertion: fragment.insertion,
                range: fragment.start..fragment.end(),
                author: fragment.author,
                visible: fragment.visible,
                deleted_by: fragment.deletions.as_slice().to_vec(),
            })
            .collect()
    }

    /// Panics unless the internal structures agree with each other (for tests).
    ///
    /// # Panics
    /// When they do not agree; that is its purpose. Not for use outside tests and fuzzing.
    #[doc(hidden)]
    pub fn check_invariants(&self) {
        let summary = self.fragments.summary();
        assert_eq!(summary.visible, self.visible.len(), "visible bytes");
        assert_eq!(summary.deleted, self.deleted.len(), "deleted bytes");

        let mut previous_key = OrderKey::MIN;
        let mut visible = 0;
        let mut pieces = Vec::new();
        for fragment in self.fragments.iter() {
            assert!(fragment.len > 0, "empty fragment");
            assert!(fragment.key > previous_key, "keys must increase");
            assert_ne!(fragment.key.digits().last(), Some(&0), "key ends in 0");
            assert!(!fragment.key.is_min(), "empty key");
            assert!((fragment.author.0 as usize) < self.authors.len());
            assert!(self.version.observed(fragment.insertion));
            assert_eq!(
                fragment.visible,
                self.should_be_visible(fragment),
                "a fragment is visible exactly when its insertion is in force and every \
                 deletion of it is undone"
            );
            assert!(
                fragment
                    .deletions
                    .as_slice()
                    .iter()
                    .all(|deletion| self.version.observed(*deletion)),
                "deleted by an operation this state does not have"
            );
            if fragment.visible {
                assert!(
                    self.visible.is_char_boundary(visible),
                    "fragment splits a char"
                );
                visible += fragment.len as usize;
            }
            pieces.push((
                fragment.insertion,
                fragment.start,
                fragment.end(),
                fragment.key.clone(),
            ));
            previous_key = fragment.key.clone();
        }

        // Each insertion's fragments tile its text without gaps, and pieces of the base text are
        // in document order (the fragment tree is searched by base offset).
        let base: Vec<u32> = pieces
            .iter()
            .filter(|piece| piece.0 == OpId::BASE)
            .map(|piece| piece.1)
            .collect();
        assert!(base.is_sorted(), "base pieces out of order");
        assert_eq!(
            summary.base_end,
            pieces
                .iter()
                .filter(|piece| piece.0 == OpId::BASE)
                .map(|piece| piece.2)
                .max()
                .unwrap_or(0),
            "base end"
        );
        pieces.sort_by_key(|piece| (piece.0, piece.1));
        let mut expected_start = (OpId::MIN, 0);
        for (insertion, start, end, _) in &pieces {
            if expected_start.0 != *insertion {
                expected_start = (*insertion, 0);
            }
            assert_eq!(expected_start.1, *start, "gap inside {insertion:?}");
            expected_start.1 = *end;
        }

        // The index has exactly one entry per fragment that is not base text.
        pieces.retain(|piece| piece.0 != OpId::BASE);
        let index: Vec<&InsertionPiece> = self.insertions.iter().collect();
        assert_eq!(index.len(), pieces.len(), "index entries");
        assert_eq!(index.len(), self.index_len, "index length");
        for ((insertion, _, end, key), entry) in pieces.iter().zip(index) {
            assert_eq!(
                (*insertion, *end),
                (entry.insertion, entry.end),
                "index key"
            );
            assert_eq!(*key, entry.key, "index points at another fragment");
        }
    }

    // ---- editing ----

    /// Applies `edits` as operation `op` in one left-to-right walk and returns the full-offset
    /// ranges (for the log) and the visible patch.
    ///
    /// `edits` are sorted, valid ranges in `coord` coordinates of the current state, and their
    /// texts together are under 4 GiB. The work is done on copies; `None` (and the snapshot
    /// unchanged) if the trees and ropes turn out not to agree.
    fn apply_edits(
        &mut self,
        op: OpId,
        author: AuthorId,
        coord: Coord,
        edits: &[(Range<usize>, Arc<str>)],
    ) -> Option<(Vec<Range<FullOffset>>, Patch, Buried)> {
        let old_fragments = self.fragments.clone();
        let old_visible = self.visible.clone();
        let mut visible = self.visible.clone();
        let mut deleted = self.deleted.clone();
        let mut pass = Pass {
            cursor: old_fragments.cursor::<FragPos>(()),
            coord,
            old_visible: &old_visible,
            deleted: &mut deleted,
            new: SumTree::new(()),
            consumed: 0,
            removed: 0,
            index_edits: Vec::new(),
            longest_key: 0,
            buried: Vec::new(),
            op,
            broken: false,
        };

        let mut full_ranges = Vec::with_capacity(edits.len());
        let mut patch = Vec::with_capacity(edits.len());
        let mut inserted: u32 = 0;
        for (range, text) in edits {
            pass.seek_to(range.start);
            let full_start = pass.full_pos();
            let old_start = pass.visible_pos();
            let new_start = pass.new.summary().visible;

            pass.removed = 0;
            pass.delete_to(range.end);
            let full_end = pass.full_pos();
            let removed = pass.removed;

            if !text.is_empty() {
                let len = u32::try_from(text.len()).ok()?;
                pass.insert(inserted, len, author);
                inserted = inserted.checked_add(len)?;
            }
            if removed > 0 || !text.is_empty() {
                visible.replace(new_start..new_start + removed, text).ok()?;
            }
            full_ranges.push(FullOffset(full_start)..FullOffset(full_end));
            patch.push(Edit {
                old: old_start..old_start + removed,
                new: new_start..new_start + text.len(),
            });
        }

        let (fragments, index_edits, longest_key, buried) = pass.finish()?;
        self.fragments = fragments;
        // An entry with a key the index already has replaces it; the others are new.
        let edited = index_edits.len();
        let replaced = self.insertions.edit(index_edits, ()).len();
        self.index_len += edited - replaced;
        self.visible = visible;
        self.deleted = deleted;
        self.version = Version(op);
        if longest_key > REKEY_ABOVE_DIGITS {
            self.rekey();
        }
        Some((full_ranges, Patch(patch), buried))
    }

    /// Whether full offset `offset` (at most [`BufferSnapshot::full_len`]) is between two
    /// characters. Fragments hold whole characters, so only an offset inside one needs a look at
    /// the text.
    fn full_is_char_boundary(&self, offset: usize) -> bool {
        let (start, _, fragment) =
            self.fragments
                .find::<FragPos, _>((), &ByFull(offset), Bias::Right);
        let inside = offset - start.full;
        match fragment {
            Some(fragment) if inside > 0 => {
                if fragment.visible {
                    self.visible.is_char_boundary(start.visible + inside)
                } else {
                    self.deleted
                        .is_char_boundary(start.full - start.visible + inside)
                }
            }
            _ => true,
        }
    }

    /// Bytes of visible text before full offset `offset`.
    fn visible_before_full(&self, offset: usize) -> usize {
        let (start, _, fragment) =
            self.fragments
                .find::<FragPos, _>((), &ByFull(offset), Bias::Right);
        match fragment {
            Some(fragment) if fragment.visible => start.visible + (offset - start.full),
            _ => start.visible,
        }
    }

    /// Gives every fragment a fresh one-digit key, evenly spread, and rebuilds the index.
    ///
    /// Keys are private to the buffer (anchors and operations name insertions, not keys), so
    /// nothing outside notices. O(fragments); see [`REKEY_ABOVE_DIGITS`] for when it runs.
    fn rekey(&mut self) {
        let count = self.fragments.summary().count as usize;
        let mut index = Vec::with_capacity(count);
        let fragments: Vec<Fragment> = self
            .fragments
            .iter()
            .enumerate()
            .map(|(i, fragment)| {
                let key = OrderKey::spaced(i, count);
                if fragment.insertion != OpId::BASE {
                    index.push(InsertionPiece {
                        insertion: fragment.insertion,
                        end: fragment.end(),
                        key: key.clone(),
                    });
                }
                Fragment {
                    key,
                    ..fragment.clone()
                }
            })
            .collect();
        index.sort_unstable_by_key(|piece| (piece.insertion, piece.end));
        self.index_len = index.len();
        self.fragments = SumTree::from_iter(fragments, ());
        self.insertions = SumTree::from_iter(index, ());
        self.rekeys += 1;
    }
}

/// [`BufferSnapshot::resolve_many`] walks all fragments (instead of searching per anchor) when
/// there are at least `WALK_FROM_ANCHORS` anchors and at most so many fragments per anchor.
/// Passing a fragment costs a few nanoseconds and a search around a hundred, so with fewer anchors
/// the searches win. Anchors that are not in document order must be sorted before the walk, which
/// pays off only with fewer fragments per anchor. Both limits were set from `benches/anchors.rs`.
const WALK_FROM_ANCHORS: usize = 32;
const IN_ORDER_FRAGMENTS_PER_ANCHOR: usize = 16;
const SORTED_FRAGMENTS_PER_ANCHOR: usize = 4;

/// How to search the fragment tree for an anchor into the base text.
///
/// `Left`: the first piece that ends at or after `offset` (it holds the byte before the anchor).
/// `Right`: the first piece that ends after it (it holds the byte at the anchor). A `Left` anchor
/// at offset 0 has no byte before it and is tied to the first byte, like `Right`.
fn base_bias(anchor: &Anchor) -> Bias {
    if anchor.offset == 0 {
        Bias::Right
    } else {
        anchor.bias
    }
}

/// Bytes of `anchor` past the start of its fragment's visible text.
fn offset_in(fragment: &Fragment, anchor: &Anchor) -> usize {
    if fragment.visible {
        anchor
            .offset
            .saturating_sub(fragment.start)
            .min(fragment.len) as usize
    } else {
        0
    }
}

/// Text an operation deleted, as bytes of the insertions it belonged to.
pub(crate) type Buried = Vec<(OpId, Range<u32>)>;

/// What a [`Pass`] made: the new fragment tree, the edits to the insertion index, the digits of
/// the longest key it made, and the text it deleted.
type Walked = (
    SumTree<Fragment>,
    Vec<TreeEdit<InsertionPiece>>,
    usize,
    Buried,
);

/// The coordinate an edit's ranges are given in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Coord {
    /// Visible byte offsets (a local edit).
    Visible,
    /// Full offsets, tombstones included (an operation from a log).
    Full,
}

/// When an operation makes an order key longer than this many digits, the buffer renumbers all
/// keys. Typing forwards, typing backwards and edits at scattered places keep keys at one to
/// three digits; only text that keeps landing between the two newest insertions makes them grow
/// (about one digit per 24 such insertions), so this is rare and its cost is spread over many
/// operations.
const REKEY_ABOVE_DIGITS: usize = 8;

/// Deleted runs up to this size are copied into the deleted rope as text, so small deletions merge
/// into their neighbours' chunks. Larger runs move as shared rope slices, without copying.
const COPY_DELETED_UP_TO: usize = 1024;

/// One left-to-right walk that rebuilds the fragment tree for an operation.
///
/// `new` receives, in order: untouched fragments (moved in bulk), pieces of split fragments,
/// tombstones for deleted text and fragments for inserted text. `cursor` walks the old tree;
/// `consumed` bytes of the fragment under it have already gone into `new`.
struct Pass<'a, 'd> {
    cursor: Cursor<'a, 'static, Fragment, FragPos<'a>>,
    coord: Coord,
    old_visible: &'a Rope,
    deleted: &'d mut Rope,
    new: SumTree<Fragment>,
    consumed: u32,
    /// Visible bytes deleted since the caller last reset it.
    removed: usize,
    index_edits: Vec<TreeEdit<InsertionPiece>>,
    /// Digits of the longest key this pass made.
    longest_key: usize,
    /// The text this operation deleted: bytes of the insertions it belonged to, in document
    /// order, neighbours joined. Selective undo finds the fragments again through these.
    buried: Buried,
    op: OpId,
    /// Set when the old tree or ropes do not hold what the walk expects; the result is then
    /// thrown away.
    broken: bool,
}

impl<'a> Pass<'a, '_> {
    /// Whether `fragment` has length in the pass's coordinate.
    fn counts(&self, fragment: &Fragment) -> bool {
        self.coord == Coord::Full || fragment.visible
    }

    /// Start of the fragment under the cursor, in the pass's coordinate.
    fn fragment_start(&self) -> usize {
        match self.coord {
            Coord::Visible => self.cursor.start().visible,
            Coord::Full => self.cursor.start().full,
        }
    }

    /// The walk's position in the pass's coordinate (old text).
    fn pos(&self) -> usize {
        match self.coord {
            Coord::Visible => self.visible_pos(),
            Coord::Full => self.full_pos(),
        }
    }

    /// The walk's position as a visible offset in the old text.
    fn visible_pos(&self) -> usize {
        let start = self.cursor.start().visible;
        match self.cursor.item() {
            Some(fragment) if fragment.visible => start + self.consumed as usize,
            _ => start,
        }
    }

    /// The walk's position as a full offset in the old text.
    fn full_pos(&self) -> usize {
        self.cursor.start().full + self.consumed as usize
    }

    /// Moves the next `n` bytes of the fragment under the cursor into `new`, as a tombstone if
    /// `delete` is set and they are visible.
    ///
    /// The first piece of a fragment keeps the fragment's key; later pieces get new keys.
    fn take(&mut self, n: u32, delete: bool) {
        let Some(fragment) = self.cursor.item() else {
            self.broken = true;
            return;
        };
        debug_assert!(n > 0 && self.consumed + n <= fragment.len);
        let key = if self.consumed == 0 {
            fragment.key.clone()
        } else {
            let key = OrderKey::between(
                &self.new.summary().max_key,
                self.cursor.next_item().map(|next| &next.key),
                OrderKey::TAIL_STEP,
                Near::Lo,
            );
            self.longest_key = self.longest_key.max(key.digits().len());
            key
        };
        let mut piece = Fragment {
            key,
            insertion: fragment.insertion,
            start: fragment.start + self.consumed,
            len: n,
            author: fragment.author,
            visible: fragment.visible,
            deletions: fragment.deletions.clone(),
        };
        if delete && piece.visible {
            let from = self.cursor.start().visible + self.consumed as usize;
            self.bury(from..from + n as usize);
            piece.visible = false;
            piece.deletions.push(self.op);
            self.removed += n as usize;
            match self.buried.last_mut() {
                Some((insertion, range))
                    if *insertion == piece.insertion && range.end == piece.start =>
                {
                    range.end = piece.end();
                }
                _ => self
                    .buried
                    .push((piece.insertion, piece.start..piece.end())),
            }
        }
        if n < fragment.len && piece.insertion != OpId::BASE {
            // Its end or its key differs from the entry the whole fragment had.
            self.index_edits.push(TreeEdit::Insert(InsertionPiece {
                insertion: piece.insertion,
                end: piece.end(),
                key: piece.key.clone(),
            }));
        }
        self.new.push(piece, ());
        self.consumed += n;
        if self.consumed == fragment.len {
            self.cursor.next();
            self.consumed = 0;
        }
    }

    /// Moves `range` of the old visible text into the deleted rope, at the place of the tombstone
    /// about to be pushed.
    fn bury(&mut self, range: Range<usize>) {
        // Tombstone bytes before this point: the old ones plus those this operation added.
        let at = self.new.summary().deleted;
        if range.len() <= COPY_DELETED_UP_TO {
            let text: String = self.old_visible.chunks_in_range(range).collect();
            // A tombstone's place is a char boundary of the deleted text.
            if self.deleted.replace(at..at, &text).is_err() {
                self.broken = true;
            }
        } else {
            let mut rope = self.deleted.slice(0..at);
            rope.append(self.old_visible.slice(range));
            rope.append(self.deleted.slice(at..self.deleted.len()));
            *self.deleted = rope;
        }
    }

    /// Moves everything before `target` into `new`. On a boundary between fragments the walk stops
    /// right after the fragment that ends at `target`, before any tombstones that follow it.
    fn seek_to(&mut self, target: usize) {
        if self.consumed > 0 {
            // A partly consumed fragment always has length in the pass's coordinate.
            let Some(fragment) = self.cursor.item() else {
                self.broken = true;
                return;
            };
            let start = self.fragment_start();
            debug_assert!(
                target >= start + self.consumed as usize,
                "edits out of order"
            );
            if target <= start + fragment.len as usize {
                let upto = (target - start) as u32;
                if upto > self.consumed {
                    self.take(upto - self.consumed, false);
                }
                return;
            }
            self.take(fragment.len - self.consumed, false);
        }

        let skipped = match self.coord {
            Coord::Visible => self.cursor.slice(&ByVisible(target), Bias::Left),
            Coord::Full => self.cursor.slice(&ByFull(target), Bias::Left),
        };
        self.new.append(skipped, ());
        if let Some(fragment) = self.cursor.item() {
            let upto = target - self.fragment_start();
            if upto > 0 {
                debug_assert!(self.counts(fragment) && upto <= fragment.len as usize);
                self.take(upto as u32, false);
            }
        }
    }

    /// Turns the visible text from the walk's position up to `end` into tombstones. Text that is
    /// already deleted is passed over unchanged. Stops right after the last deleted byte.
    fn delete_to(&mut self, end: usize) {
        while let Some(fragment) = self.cursor.item() {
            let pos = self.pos();
            if pos >= end || self.broken {
                break;
            }
            let available = fragment.len - self.consumed;
            let n = if self.counts(fragment) {
                available.min(u32::try_from(end - pos).unwrap_or(u32::MAX))
            } else {
                available
            };
            self.take(n, true);
        }
    }

    /// Adds a fragment for bytes `start..start + len` of this operation's new text.
    fn insert(&mut self, start: u32, len: u32, author: AuthorId) {
        // The next fragment that keeps its key: the one under the cursor if it is untouched,
        // otherwise the one after it (the rest of a split fragment gets a new key).
        let upper = if self.consumed > 0 {
            self.cursor.next_item()
        } else {
            self.cursor.item()
        };
        // Guess where the next insertion will go. Text is usually typed forwards, so the new key
        // stays close to its left neighbour and leaves the room on its right. Only when the
        // previous operation's text is right after this spot (and not right before it) is text
        // being put in front of what was just inserted; then the room is left on the left.
        let previous = |fragment: &Fragment| {
            fragment.insertion != OpId::BASE && fragment.insertion.lamport + 1 == self.op.lamport
        };
        let near = match upper {
            Some(next)
                if self.consumed == 0
                    && previous(next)
                    && !self.new.last().is_some_and(previous) =>
            {
                Near::Hi
            }
            _ => Near::Lo,
        };
        let key = OrderKey::between(
            &self.new.summary().max_key,
            upper.map(|fragment| &fragment.key),
            OrderKey::INSERT_STEP,
            near,
        );
        self.longest_key = self.longest_key.max(key.digits().len());
        self.index_edits.push(TreeEdit::Insert(InsertionPiece {
            insertion: self.op,
            end: start + len,
            key: key.clone(),
        }));
        self.new.push(
            Fragment {
                key,
                insertion: self.op,
                start,
                len,
                author,
                visible: true,
                deletions: Deletions::None,
            },
            (),
        );
    }

    /// The walk's results; `None` if it found the old state not as it expected.
    fn finish(mut self) -> Option<Walked> {
        if self.consumed > 0 {
            let fragment = self.cursor.item()?;
            self.take(fragment.len - self.consumed, false);
        }
        let rest = self.cursor.suffix();
        self.new.append(rest, ());
        (!self.broken).then_some((self.new, self.index_edits, self.longest_key, self.buried))
    }
}
