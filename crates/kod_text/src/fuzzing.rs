//! The body of the `rope_edits` fuzz target (ED-S4-10).
//!
//! It lives here, not in the fuzz crate, so that the checked-in corpus is also replayed by a
//! plain `cargo test` on stable Rust on every OS (`tests/fuzz_corpus.rs`); the fuzz crate needs
//! nightly and only wraps [`run`].
//!
//! [`run`] reads its input as a list of commands and runs them on two things at once:
//!
//! - a bare [`Rope`], next to a `String` that gets the same edits (the rope's `replace`, `slice`
//!   and `append`, and its conversions, against `str`);
//! - a [`Buffer`]: edits with several ranges by four authors, transactions, selective undo in
//!   every [`RejectMode`], redo, the user's undo and redo, [`Buffer::apply_at`] against a kept
//!   snapshot with either policy, and operations *made up from the input* that are given to
//!   [`Buffer::apply`] as if they came from a log on disk.
//!
//! Nothing may panic. After every command the buffer's text must be what a `String` says it is
//! (for edits) or what the returned patch says changed (for undo), and the buffer's own
//! invariants must hold. At the end the log is replayed into a second buffer, which must come out
//! the same.
//!
//! The input format is whatever this file reads; it only has to stay stable enough for the
//! corpus to keep its coverage.

// A test harness: it panics on purpose when a promise is broken, and indexes freely into its own
// `String`s to say what the right answer is.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a fuzz harness reports a broken promise by panicking"
)]

use std::ops::Range;

use std::sync::Arc;

use crate::{
    AgentRef, Author, AuthorId, Bias, Buffer, BufferId, BufferSnapshot, Cause, ChatId, FullOffset,
    OpId, Operation, OverlapPolicy, Patch, RejectMode, ReplicaId, Rope, Version,
};

/// Bytes are mapped to this alphabet: ASCII, a newline, and chars of 2, 3 and 4 bytes.
const ALPHABET: [char; 12] = ['a', 'b', 'c', 'd', ' ', '\n', '(', ')', 'é', '€', '😀', 'ı'];

/// Inputs longer than this are cut: longer ones only repeat what short ones do, slower.
const MAX_COMMANDS: usize = 400;

struct Input<'a>(&'a [u8]);

impl Input<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (&first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(first)
    }

    /// A number; 0 when the input has run out.
    fn number(&mut self) -> usize {
        self.byte().unwrap_or(0) as usize
    }

    fn u32(&mut self) -> u32 {
        let mut bytes = [0; 4];
        for byte in &mut bytes {
            *byte = self.byte().unwrap_or(0);
        }
        u32::from_le_bytes(bytes)
    }

    /// Up to `max` chars of the alphabet.
    fn text(&mut self, max: usize) -> String {
        let len = self.number() % (max + 1);
        (0..len)
            .map_while(|_| self.byte())
            .map(|byte| ALPHABET[byte as usize % ALPHABET.len()])
            .collect()
    }
}

fn authors() -> [Author; 4] {
    let agent = |chat: &str| {
        Author::Agent(AgentRef {
            chat: ChatId(chat.into()),
            tool_call: None,
            change_set: None,
            machine: None,
        })
    };
    [
        Author::User,
        agent("fuzz-a"),
        agent("fuzz-b"),
        Author::Disk {
            attributed_to: None,
        },
    ]
}

fn new_buffer(id: u64, replica: u16, base: &str) -> (Buffer, [AuthorId; 4]) {
    let mut buffer = Buffer::with_replica(
        BufferId(id),
        ReplicaId(replica),
        Rope::from_str(base),
        Author::Replay,
    )
    .expect("a small base text");
    let ids = authors().map(|author| buffer.intern_author(author).expect("four authors"));
    (buffer, ids)
}

/// Up to three sorted, disjoint ranges on char boundaries of `rope`, each with a new text.
fn ranges(input: &mut Input, rope: &Rope) -> Vec<(Range<usize>, String)> {
    let count = 1 + input.number() % 3;
    let mut edits = Vec::with_capacity(count);
    let mut floor = 0;
    for _ in 0..count {
        let room = rope.len() - floor;
        let start = rope.clip_offset(floor + input.number() % (room + 1), Bias::Left);
        let start = start.max(floor);
        let end = rope.clip_offset((start + input.number() % 6).min(rope.len()), Bias::Right);
        edits.push((start..end, input.text(5)));
        floor = end;
    }
    edits
}

/// Whether `str` would take `edits` on `text`: each range in order, within the text and on char
/// boundaries, and no range before the end of the one before it.
fn sorted_on_boundaries(text: &str, edits: &[(Range<usize>, String)]) -> bool {
    let mut floor = 0;
    edits.iter().all(|(range, _)| {
        let right = floor <= range.start
            && range.start <= range.end
            && text.is_char_boundary(range.start)
            && text.is_char_boundary(range.end);
        floor = range.end;
        right
    })
}

/// `old` with `edits` applied the way `str` does it.
fn edited(old: &str, edits: &[(Range<usize>, String)]) -> String {
    let mut new = old.to_string();
    for (range, text) in edits.iter().rev() {
        new.replace_range(range.clone(), text);
    }
    new
}

/// A patch turns the old text into the new one: outside its edits nothing changed.
fn check_patch(old: &str, new: &str, patch: &Patch) {
    let (mut old_at, mut new_at) = (0, 0);
    for edit in patch.edits() {
        assert!(edit.old.start >= old_at && edit.new.start >= new_at);
        assert_eq!(old[old_at..edit.old.start], new[new_at..edit.new.start]);
        (old_at, new_at) = (edit.old.end, edit.new.end);
    }
    assert_eq!(old[old_at..], new[new_at..]);
}

fn check_rope(rope: &Rope, text: &str, probe: usize) {
    assert_eq!(rope.len(), text.len());
    assert!(rope.chunks().eq_by_text(text));
    let at = probe % (text.len() + 1);
    assert_eq!(rope.is_char_boundary(at), text.is_char_boundary(at));
    let clipped = rope.clip_offset(at, Bias::Left);
    assert!(text.is_char_boundary(clipped) && clipped <= at);
    let point = rope.offset_to_point(clipped);
    assert_eq!(point.row as usize, text[..clipped].matches('\n').count());
    assert_eq!(rope.point_to_offset(point), clipped);
    assert_eq!(
        rope.offset_to_chars(clipped),
        text[..clipped].chars().count()
    );
}

/// ED-M1-01: the rope takes any byte range without panicking. Reads do what [`Rope::clip_range`]
/// says (checked against `str` here); `replace` refuses a range `str` would refuse and leaves the
/// rope as it was, and edits a right one as `str` does.
fn raw_range(input: &mut Input, rope: &mut Rope, twin: &mut String) {
    // Bounds up to about twice the text's length, so past-the-end ranges are common.
    let reach = 2 * twin.len() + 8;
    let (a, b) = (input.u32() as usize % reach, input.u32() as usize % reach);
    let clipped = rope.clip_range(a..b);
    let (start, end) = (clipped.start, clipped.end);
    assert!(start <= end && end <= twin.len());
    assert!(twin.is_char_boundary(start) && twin.is_char_boundary(end));
    if b <= a {
        assert_eq!(start, end);
    } else {
        // Nothing of the asked range inside the text is left out.
        assert!(start <= a.min(twin.len()) && end >= b.min(twin.len()));
    }
    let piece = &twin[start..end];
    assert_eq!(rope.slice(a..b), rope.slice(clipped.clone()));
    assert_eq!(rope.slice(a..b).to_string(), piece);
    assert!(rope.chunks_in_range(a..b).eq_by_text(piece));
    let byte_end = b.min(twin.len());
    assert!(
        rope.bytes_in_range(a..b)
            .eq(twin.as_bytes()[a.min(byte_end)..byte_end].iter().copied())
    );
    let text = input.text(5);
    let right = a <= b && b <= twin.len() && twin.is_char_boundary(a) && twin.is_char_boundary(b);
    let before = rope.clone();
    match rope.replace(a..b, &text) {
        Ok(()) => {
            assert!(right, "{a}..{b} of {} bytes was taken", twin.len());
            twin.replace_range(a..b, &text);
        }
        Err(why) => {
            assert!(!right, "{a}..{b} was refused: {why}");
            assert_eq!(*rope, before);
        }
    }
}

trait EqByText {
    fn eq_by_text(self, text: &str) -> bool;
}

impl<'a, I: Iterator<Item = &'a str>> EqByText for I {
    fn eq_by_text(self, mut text: &str) -> bool {
        for chunk in self {
            match text.strip_prefix(chunk) {
                Some(rest) => text = rest,
                None => return false,
            }
        }
        text.is_empty()
    }
}

/// Runs one fuzz input. Panics on any broken promise; that is what the fuzzer looks for.
pub fn run(data: &[u8]) {
    let mut input = Input(data);
    let base = input.text(24);
    let (mut buffer, ids) = new_buffer(1, 0, &base);
    // What the buffer's text must be, kept by `str` operations for edits.
    let mut expected = base.clone();
    // The bare rope and its `String` twin.
    let mut rope = Rope::from_str(&base);
    let mut twin = base.clone();
    // Every edit operation of the buffer, for picking undo targets.
    let mut edits: Vec<OpId> = Vec::new();
    // An earlier state of the buffer, as the "last synced" snapshot of `apply_at`.
    let mut kept: Option<BufferSnapshot> = None;
    let pick = |input: &mut Input, edits: &[OpId]| -> Vec<OpId> {
        let count = 1 + input.number() % 3;
        (0..count)
            .filter(|_| !edits.is_empty())
            .map(|_| edits[input.number() % edits.len()])
            .collect()
    };
    let mode = |n: usize| {
        [
            RejectMode::Refuse,
            RejectMode::Cascade,
            RejectMode::KeepLater,
        ][n % 3]
    };

    let mut commands = 0;
    while let Some(command) = input.byte() {
        commands += 1;
        if commands > MAX_COMMANDS {
            break;
        }
        match command % 16 {
            // Edits written against an earlier snapshot.
            4 => {
                if input.number() % 4 == 0 {
                    kept = Some(buffer.snapshot());
                    continue;
                }
                let base = kept.clone().unwrap_or_else(|| buffer.snapshot());
                let author = ids[input.number() % ids.len()];
                let mut list = ranges(&mut input, base.rope());
                // Sometimes a range that may be past the end, inside a char or out of order.
                if input.number() % 8 == 0 {
                    let bump = input.number() % 4;
                    if let Some((range, _)) = list.last_mut() {
                        range.end += bump;
                    }
                    if bump == 0 {
                        list.reverse();
                    }
                }
                let policy = if input.number() % 2 == 0 {
                    OverlapPolicy::HoldOverlapping
                } else {
                    OverlapPolicy::Apply
                };
                let clean = base.version() == buffer.version();
                let version = buffer.version();
                let incoming = list
                    .iter()
                    .map(|(range, text)| (range.clone(), Arc::from(text.as_str())))
                    .collect();
                match buffer.apply_at(&base, incoming, author, Cause::DiskReload, policy) {
                    Ok(outcome) => {
                        let new = buffer.text();
                        assert_eq!(outcome.ops.len(), list.len());
                        if policy == OverlapPolicy::Apply || clean {
                            assert!(outcome.held.is_empty());
                        }
                        // Nothing changed since the base: the result is the base with the edits.
                        if clean {
                            assert_eq!(new, edited(&expected, &list));
                        }
                        for held in &outcome.held {
                            assert!(outcome.ops[held.index].is_none() && !held.overlaps.is_empty());
                            assert!(
                                buffer.resolve(&held.range.start)
                                    <= buffer.resolve(&held.range.end)
                            );
                        }
                        edits.extend(outcome.ops.iter().flatten());
                        expected = new;
                    }
                    Err(_) => assert_eq!(buffer.version(), version),
                }
            }
            // An edit by one of the authors.
            0..=3 => {
                let author = ids[input.number() % ids.len()];
                if buffer
                    .open_transaction()
                    .is_some_and(|(_, open)| open != author)
                {
                    continue;
                }
                let mut ranges = ranges(&mut input, buffer.rope());
                // Sometimes a range as an agent or a language server might get it wrong: past
                // the end, reversed, inside a char, or out of order.
                if input.number() % 8 == 0 {
                    let bump = input.number() % 6;
                    if let Some((range, _)) = ranges.last_mut() {
                        match bump {
                            0 => range.end += 1,
                            1 => range.end += expected.len() + 1,
                            2 => (range.start, range.end) = (range.end, range.start),
                            3 => range.start += 1,
                            _ => {}
                        }
                    }
                    if bump >= 4 {
                        ranges.reverse();
                    }
                }
                let right = sorted_on_boundaries(&expected, &ranges);
                let (version, log) = (buffer.version(), buffer.operations().len());
                let applied =
                    buffer.edit(author, ranges.iter().map(|(r, t)| (r.clone(), t.as_str())));
                match applied {
                    Ok(applied) => {
                        assert!(right, "{ranges:?} was taken on {} bytes", expected.len());
                        let new = edited(&expected, &ranges);
                        match applied {
                            Some(applied) => {
                                check_patch(&expected, &new, &applied.patch);
                                edits.push(applied.id);
                            }
                            None => assert_eq!(new, expected),
                        }
                        expected = new;
                    }
                    // Refused: nothing changed.
                    Err(why) => {
                        assert!(!right, "{ranges:?} was refused: {why}");
                        assert_eq!(buffer.version(), version);
                        assert_eq!(buffer.operations().len(), log);
                    }
                }
            }
            // Selective undo.
            5 | 6 => {
                let ops = pick(&mut input, &edits);
                let mode = mode(input.number());
                let before = buffer.version();
                match buffer.undo_ops(ids[0], &ops, mode) {
                    Ok(report) => {
                        let new = buffer.text();
                        check_patch(&expected, &new, &report.patch);
                        // Undo then redo is the text from before.
                        if input.number() % 4 == 0 {
                            let mut flipped = report.undone.clone();
                            flipped.extend(&report.cascaded);
                            buffer.redo_ops(ids[0], &flipped).expect("known edits");
                            assert_eq!(buffer.text(), expected);
                        } else {
                            expected = new;
                        }
                    }
                    // Refused (a conflict, or a transaction is open): nothing changed.
                    Err(_) => assert_eq!(buffer.version(), before),
                }
            }
            7 => {
                let ops = pick(&mut input, &edits);
                if let Ok(report) = buffer.redo_ops(ids[0], &ops) {
                    let new = buffer.text();
                    check_patch(&expected, &new, &report.patch);
                    expected = new;
                }
            }
            // The user's own undo and redo.
            8 | 9 => {
                if buffer.in_transaction() {
                    continue;
                }
                let result = if command % 16 == 8 {
                    buffer.undo()
                } else {
                    buffer.redo()
                };
                if let Some((_, patch)) = result {
                    let new = buffer.text();
                    check_patch(&expected, &new, &patch);
                    expected = new;
                }
            }
            // Transactions.
            10 => {
                let author = ids[input.number() % ids.len()];
                if buffer
                    .open_transaction()
                    .is_none_or(|(_, open)| open == author)
                {
                    buffer
                        .start_transaction(author, Cause::Command("fuzz"))
                        .expect("a known author, no other author's transaction");
                }
            }
            11 => {
                buffer.end_transaction();
            }
            // An edit operation made up from the input, as if read from a log.
            12 => {
                let version = buffer.version();
                let count = input.number() % 3;
                let operation = Operation::Edit {
                    id: made_up_id(&mut input, version),
                    author: AuthorId(input.number() as u16 % 6),
                    version,
                    ranges: (0..count)
                        .map(|_| {
                            let start = input.number() % (buffer.full_len() + 2);
                            FullOffset(start)..FullOffset(start + input.number() % 5)
                        })
                        .collect(),
                    new_text: (0..count + usize::from(input.number() % 8 == 0))
                        .map(|_| input.text(4).into())
                        .collect(),
                };
                apply_made_up(&mut buffer, &operation, &mut expected, &mut edits);
            }
            // An undo operation made up from the input.
            13 => {
                let version = buffer.version();
                let count = 1 + input.number() % 2;
                let mut counts: Vec<(OpId, u32)> = (0..count)
                    .map(|_| {
                        let target = match input.number() % 8 {
                            0 => OpId::BASE,
                            1 => made_up_id(&mut input, version),
                            _ if edits.is_empty() => OpId::BASE,
                            _ => edits[input.number() % edits.len()],
                        };
                        let count = match input.number() % 4 {
                            0 => input.u32(),
                            _ => buffer.undo_count(target) + 1,
                        };
                        (target, count)
                    })
                    .collect();
                if input.number() % 4 != 0 {
                    counts.sort_unstable();
                    counts.dedup_by_key(|(target, _)| *target);
                }
                let operation = Operation::Undo {
                    id: made_up_id(&mut input, version),
                    author: AuthorId(input.number() as u16 % 6),
                    version,
                    counts,
                };
                apply_made_up(&mut buffer, &operation, &mut expected, &mut edits);
            }
            // The bare rope: replace, and rebuilding it from two slices.
            14 => {
                for (range, text) in ranges(&mut input, &rope).into_iter().rev() {
                    rope.replace(range.clone(), &text)
                        .expect("`ranges` gives ranges on char boundaries");
                    twin.replace_range(range, &text);
                }
                check_rope(&rope, &twin, input.number());
            }
            _ => {
                let at = rope.clip_offset(input.number() % (rope.len() + 1), Bias::Left);
                let mut joined = rope.slice(0..at);
                joined.append(rope.slice(at..rope.len()));
                assert_eq!(joined, rope);
                rope = joined;
                // A range as a caller might get it wrong: past the end, reversed, inside a char.
                raw_range(&mut input, &mut rope, &mut twin);
                check_rope(&rope, &twin, input.number());
            }
        }
        assert_eq!(buffer.text(), expected);
        buffer.check_invariants();
    }

    // The log replays into another buffer, and a snapshot is a value.
    while buffer.in_transaction() {
        buffer.end_transaction();
    }
    let snapshot = buffer.snapshot();
    let (mut replica, _) = new_buffer(2, 7, &base);
    for operation in buffer.operations() {
        replica
            .apply(operation)
            .expect("the buffer's own log replays");
    }
    replica.check_invariants();
    assert_eq!(replica.text(), expected);
    assert_eq!(replica.fragments_for_test(), buffer.fragments_for_test());
    assert_eq!(replica.version(), buffer.version());
    if buffer
        .edit(ids[0], [(0..0, "x")])
        .expect("a right range")
        .is_some()
    {
        assert_eq!(snapshot.text(), expected);
        snapshot.check_invariants();
    }
}

/// An operation id from the input: usually the next one in line (so that the other checks of
/// `apply` are reached), sometimes anything.
fn made_up_id(input: &mut Input, version: Version) -> OpId {
    let next = version.last_op().lamport.wrapping_add(1);
    let lamport = match input.number() % 8 {
        0 => input.u32(),
        1 => u32::MAX,
        2 => next.wrapping_add(1),
        3 => version.last_op().lamport,
        _ => next,
    };
    OpId {
        lamport,
        replica: ReplicaId(input.number() as u16 % 3),
    }
}

/// Gives a made-up operation to `apply`: it is refused without a change, or it fits and then the
/// buffer says what it did.
fn apply_made_up(
    buffer: &mut Buffer,
    operation: &Operation,
    expected: &mut String,
    edits: &mut Vec<OpId>,
) {
    let (version, log) = (buffer.version(), buffer.operations().len());
    match buffer.apply(operation) {
        Ok(applied) => {
            let new = buffer.text();
            check_patch(expected, &new, &applied.patch);
            *expected = new;
            if matches!(operation, Operation::Edit { .. }) {
                edits.push(applied.id);
            }
        }
        Err(_) => {
            assert_eq!(buffer.version(), version);
            assert_eq!(buffer.operations().len(), log);
        }
    }
}
