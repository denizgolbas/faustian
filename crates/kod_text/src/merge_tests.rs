//! ED-S4-06 acceptance: `apply_at`.
//!
//! - K1 (merged) and K2 (held, reported as `HeldEdit`) from plan/04-editor-core-deep.md §3.6, and
//!   the edges of the overlap rule one by one.
//! - proptest: on a clean buffer, `apply_at(S, diff(S, D))` gives D exactly.
//! - proptest: with unsaved user edits, an edit is held exactly when the rule says it overlaps,
//!   and the text is the base with the user's edits and the edits that were not held. The rule is
//!   written a second time here, on plain positions of the base text, without fragments.

use std::ops::Range;
use std::sync::Arc;

use proptest::prelude::*;

use crate::{
    AgentRef, Author, AuthorId, Buffer, BufferId, Cause, ChatId, MergeError, MergeOutcome, OpId,
    OverlapPolicy, RejectMode, ReplicaId, Rope,
};

fn cases(default: u32) -> u32 {
    let env = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u32>().ok());
    env("PROPTEST_CASES").unwrap_or_else(|| default * env("KOD_TEXT_CASES_X").unwrap_or(1))
}

const USER: AuthorId = AuthorId(1);
const AGENT: AuthorId = AuthorId(2);
const OTHER_AGENT: AuthorId = AuthorId(3);

fn buffer(base: &str) -> Buffer {
    let mut buffer = Buffer::new(BufferId(1), Rope::from_str(base), Author::Replay).unwrap();
    let agent = |chat: &str| {
        Author::Agent(AgentRef {
            chat: ChatId(chat.into()),
            tool_call: None,
            change_set: None,
            machine: None,
        })
    };
    assert_eq!(buffer.intern_author(Author::User).unwrap(), USER);
    assert_eq!(buffer.intern_author(agent("chat-a")).unwrap(), AGENT);
    assert_eq!(buffer.intern_author(agent("chat-b")).unwrap(), OTHER_AGENT);
    buffer
}

fn edits(list: &[(Range<usize>, &str)]) -> Vec<(Range<usize>, Arc<str>)> {
    list.iter()
        .map(|(range, text)| (range.clone(), Arc::from(*text)))
        .collect()
}

/// The edits that turn `old` into `new`, from the line diff.
fn diff(old: &str, new: &str) -> Vec<(Range<usize>, Arc<str>)> {
    kod_diff::diff_texts(old, new)
        .into_iter()
        .map(|hunk| (hunk.before, Arc::from(&new[hunk.after])))
        .collect()
}

fn hold(
    buffer: &mut Buffer,
    base: &crate::BufferSnapshot,
    list: &[(Range<usize>, &str)],
) -> MergeOutcome {
    buffer
        .apply_at(
            base,
            edits(list),
            AGENT,
            Cause::AgentToolCall,
            OverlapPolicy::HoldOverlapping,
        )
        .expect("well-formed edits against an earlier snapshot")
}

/// 300 numbered lines; `line(n)` is line n (from 1) with its line break.
fn file() -> String {
    (1..=300).map(line).collect()
}

fn line(n: usize) -> String {
    format!("line {n:03}\n")
}

/// The byte range of lines `first..=last` (from 1). Every line is 9 bytes.
fn lines(first: usize, last: usize) -> Range<usize> {
    (first - 1) * 9..last * 9
}

/// K1: the agent writes lines 40–52, the user has unsaved edits at line 200. Merged: the buffer
/// has the user's edits and the agent's.
#[test]
fn k1_an_agent_write_away_from_the_users_edit_is_merged() {
    let disk = file();
    let mut buffer = buffer(&disk);
    let synced = buffer.snapshot();
    // The user types on line 200 and does not save.
    let at = lines(200, 200).start + 4;
    let typed = buffer
        .edit(USER, [(at..at, "(mine) ")])
        .unwrap()
        .unwrap()
        .id;

    // The agent rewrites lines 40–52 on disk; the new file is diffed against the last synced
    // snapshot, which is not what the buffer holds any more.
    let agent_lines: String = (40..=52).map(|n| format!("agent {n}\n")).collect();
    let mut new_disk = disk.clone();
    new_disk.replace_range(lines(40, 52), &agent_lines);
    let incoming = diff(&disk, &new_disk);
    assert_eq!(incoming.len(), 1);
    assert_eq!(incoming[0].0, lines(40, 52));

    let outcome = buffer
        .apply_at(
            &synced,
            incoming,
            AGENT,
            Cause::AgentToolCall,
            OverlapPolicy::HoldOverlapping,
        )
        .unwrap();
    assert!(outcome.held.is_empty());
    let op = outcome.ops[0].expect("the edit was applied");
    let transaction = outcome.applied.expect("one transaction");
    assert_eq!(buffer.transaction(transaction).unwrap().ops, [op]);
    assert_eq!(
        buffer.transaction(transaction).unwrap().cause,
        Cause::AgentToolCall
    );
    assert_eq!(buffer.author_of(op), Some(AGENT));

    // Buffer = the new disk text plus the user's unsaved edit.
    let mut expected = new_disk.clone();
    let shift = agent_lines.len() - lines(40, 52).len();
    expected.insert_str(at + shift, "(mine) ");
    assert_eq!(buffer.text(), expected);
    buffer.check_invariants();

    // The buffer is dirty only because of the user's edit: without it, it is the disk text.
    buffer.undo().unwrap();
    assert_eq!(buffer.text(), new_disk);
    buffer.redo().unwrap();
    // Rejecting the agent's hunk gives the old lines back and keeps the user's edit.
    buffer.undo_ops(USER, &[op], RejectMode::Refuse).unwrap();
    let mut rejected = disk.clone();
    rejected.insert_str(at, "(mine) ");
    assert_eq!(buffer.text(), rejected);
    assert!(!buffer.is_undone(typed));
}

/// K2: the agent writes lines 40–52, the user has unsaved edits on line 45. The agent's edit is
/// held and reported; the buffer keeps the user's text.
#[test]
fn k2_an_agent_write_over_the_users_edit_is_held() {
    let disk = file();
    let mut buffer = buffer(&disk);
    let synced = buffer.snapshot();
    let at = lines(45, 45).start + 4;
    let typed = buffer
        .edit(USER, [(at..at, "(mine) ")])
        .unwrap()
        .unwrap()
        .id;
    let before = buffer.text();
    let (version, log) = (buffer.version(), buffer.operations().len());

    let agent_lines: String = (40..=52).map(|n| format!("agent {n}\n")).collect();
    let outcome = hold(&mut buffer, &synced, &[(lines(40, 52), &agent_lines)]);

    assert_eq!(outcome.applied, None);
    assert_eq!(outcome.ops, [None]);
    assert_eq!(outcome.held.len(), 1);
    let held = &outcome.held[0];
    assert_eq!(held.index, 0);
    assert_eq!(&*held.new_text, agent_lines);
    assert_eq!(held.overlaps, [typed], "the user's edit is named");
    // The held range is where lines 40–52 are now, the user's text included.
    let range = buffer.resolve(&held.range.start)..buffer.resolve(&held.range.end);
    assert_eq!(
        range,
        lines(40, 52).start..lines(40, 52).end + "(mine) ".len()
    );
    // Nothing changed: not the text, not the log.
    assert_eq!(buffer.text(), before);
    assert_eq!(
        (buffer.version(), buffer.operations().len()),
        (version, log)
    );

    // "Take agent's": the same edit with `Apply` replaces the lines, the user's text with them.
    let outcome = buffer
        .apply_at(
            &synced,
            edits(&[(lines(40, 52), &agent_lines)]),
            AGENT,
            Cause::AgentToolCall,
            OverlapPolicy::Apply,
        )
        .unwrap();
    assert!(outcome.held.is_empty() && outcome.ops[0].is_some());
    let mut new_disk = disk.clone();
    new_disk.replace_range(lines(40, 52), &agent_lines);
    assert_eq!(buffer.text(), new_disk);
    buffer.check_invariants();
}

/// One write with two hunks: the one away from the user's edit is applied, the other is held.
#[test]
fn hunks_of_one_write_are_judged_one_by_one() {
    let disk = file();
    let mut buffer = buffer(&disk);
    let synced = buffer.snapshot();
    let at = lines(45, 45).start;
    buffer.edit(USER, [(at..at + 4, "LINE")]).unwrap().unwrap();

    let outcome = hold(
        &mut buffer,
        &synced,
        &[
            (lines(10, 11), "ten and eleven\n"),
            (lines(44, 46), "three lines\n"),
            (lines(100, 100), ""),
            (lines(250, 249), "new line\n"),
        ],
    );
    assert_eq!(
        outcome.ops.iter().map(Option::is_some).collect::<Vec<_>>(),
        [true, false, true, true]
    );
    assert_eq!(outcome.held.len(), 1);
    assert_eq!(outcome.held[0].index, 1);
    // The applied hunks are separate operations of one transaction.
    let transaction = buffer.transaction(outcome.applied.unwrap()).unwrap();
    assert_eq!(transaction.ops.len(), 3);
    let text = buffer.text();
    assert!(text.contains("line 009\nten and eleven\nline 012\n"));
    assert!(text.contains("line 044\nLINE 045\nline 046\n"));
    assert!(text.contains("line 099\nline 101\n"));
    assert!(text.contains("line 249\nnew line\nline 250\n"));

    // Each hunk can be rejected on its own.
    buffer
        .undo_ops(USER, &[outcome.ops[0].unwrap()], RejectMode::Refuse)
        .unwrap();
    let text = buffer.text();
    assert!(text.contains("line 009\nline 010\nline 011\nline 012\n"));
    assert!(text.contains("line 099\nline 101\n"));
    buffer.check_invariants();
}

/// Rule 3 of the module docs: text put right at an edge of the range.
#[test]
fn text_at_an_edge_overlaps_only_on_a_row_of_the_range() {
    let disk = "aaa\nbbb\nccc\n";
    let range = 4..8; // the line "bbb\n"
    let held_after = |at: usize, typed: &str| {
        let mut buffer = buffer(disk);
        let synced = buffer.snapshot();
        buffer.edit(USER, [(at..at, typed)]).unwrap().unwrap();
        let outcome = hold(&mut buffer, &synced, &[(range.clone(), "BBB\n")]);
        buffer.check_invariants();
        (!outcome.held.is_empty(), buffer.text())
    };
    // A whole line typed before the range, or after it: other rows, merged.
    assert_eq!(
        held_after(4, "new\n"),
        (false, "aaa\nnew\nBBB\nccc\n".into())
    );
    assert_eq!(
        held_after(8, "new\n"),
        (false, "aaa\nBBB\nnew\nccc\n".into())
    );
    assert_eq!(held_after(8, "x"), (false, "aaa\nBBB\nxccc\n".into()));
    // Text typed at the start of the range's first row shares that row: held.
    assert_eq!(held_after(4, "x"), (true, "aaa\nxbbb\nccc\n".into()));
    assert_eq!(
        held_after(4, "new\nx"),
        (true, "aaa\nnew\nxbbb\nccc\n".into())
    );
    // Inside the range: held.
    assert_eq!(held_after(5, "x"), (true, "aaa\nbxbb\nccc\n".into()));
    assert_eq!(held_after(7, "x"), (true, "aaa\nbbbx\nccc\n".into()));
    // Just outside, on other rows: merged.
    assert_eq!(held_after(3, "x"), (false, "aaax\nBBB\nccc\n".into()));
    assert_eq!(held_after(9, "x"), (false, "aaa\nBBB\ncxcc\n".into()));

    // A range that ends in the middle of a row: text right after it shares the row.
    let mut buffer = buffer(disk);
    let synced = buffer.snapshot();
    buffer.edit(USER, [(6..6, "x")]).unwrap().unwrap();
    let outcome = hold(&mut buffer, &synced, &[(4..6, "BB")]);
    assert_eq!(outcome.held.len(), 1);
}

/// Rule 4: a pure insertion.
#[test]
fn a_pure_insertion_overlaps_text_at_its_point_and_a_rewritten_stretch() {
    let disk = "aaa\nbbb\nccc\nddd\n";
    let run = |user: &[(Range<usize>, &str)], at: usize| {
        let mut buffer = buffer(disk);
        let synced = buffer.snapshot();
        buffer.edit(USER, user.iter().cloned()).unwrap().unwrap();
        let outcome = hold(&mut buffer, &synced, &[(at..at, "NEW\n")]);
        buffer.check_invariants();
        (!outcome.held.is_empty(), buffer.text())
    };
    // The user added a whole line at the same point: both lines, the user's first.
    assert_eq!(
        run(&[(8..8, "mine\n")], 8),
        (false, "aaa\nbbb\nmine\nNEW\nccc\nddd\n".into())
    );
    // The user typed at the same point without a line break: held.
    assert!(run(&[(8..8, "mine")], 8).0);
    // The user deleted the line before the point, or the line after it: merged.
    assert_eq!(
        run(&[(4..8, "")], 8),
        (false, "aaa\nNEW\nccc\nddd\n".into())
    );
    assert_eq!(
        run(&[(8..12, "")], 8),
        (false, "aaa\nbbb\nNEW\nddd\n".into())
    );
    // The user rewrote both lines around the point: the point is inside the rewrite. Held.
    assert!(run(&[(4..12, "rewritten\n")], 8).0);
    assert!(run(&[(4..8, ""), (8..12, "")], 8).0);
    // At the very start and the very end there is only one side.
    assert_eq!(
        run(&[(0..4, "")], 0),
        (false, "NEW\nbbb\nccc\nddd\n".into())
    );
    assert_eq!(
        run(&[(12..16, "")], 16),
        (false, "aaa\nbbb\nccc\nNEW\n".into())
    );
}

#[test]
fn only_changes_by_others_that_are_still_there_overlap() {
    let disk = "aaa\nbbb\nccc\n";
    // Typed and deleted again since the base: nothing is there to overlap.
    let mut buffer = buffer(disk);
    let synced = buffer.snapshot();
    buffer.edit(USER, [(5..5, "x")]).unwrap().unwrap();
    buffer.edit(USER, [(5..6, "")]).unwrap().unwrap();
    assert!(
        hold(&mut buffer, &synced, &[(4..8, "BBB\n")])
            .held
            .is_empty()
    );
    assert_eq!(buffer.text(), "aaa\nBBB\nccc\n");

    // Typed and undone: the same.
    let mut buffer = self::buffer(disk);
    let synced = buffer.snapshot();
    buffer.edit(USER, [(5..5, "x")]).unwrap().unwrap();
    buffer.undo().unwrap();
    assert!(
        hold(&mut buffer, &synced, &[(4..8, "BBB\n")])
            .held
            .is_empty()
    );

    // The incoming author's own earlier edit since the base does not count...
    let mut buffer = self::buffer(disk);
    let synced = buffer.snapshot();
    buffer.edit(AGENT, [(5..5, "x")]).unwrap().unwrap();
    assert!(
        hold(&mut buffer, &synced, &[(4..8, "BBB\n")])
            .held
            .is_empty()
    );
    assert_eq!(buffer.text(), "aaa\nBBB\nccc\n");
    // ...another agent's does.
    let mut buffer = self::buffer(disk);
    let synced = buffer.snapshot();
    let other = buffer.edit(OTHER_AGENT, [(5..5, "x")]).unwrap().unwrap().id;
    let outcome = hold(&mut buffer, &synced, &[(4..8, "BBB\n")]);
    assert_eq!(outcome.held[0].overlaps, [other]);

    // A deletion by the user inside the range overlaps, and is named.
    let mut buffer = self::buffer(disk);
    let synced = buffer.snapshot();
    let deletion = buffer.edit(USER, [(5..6, "")]).unwrap().unwrap().id;
    let outcome = hold(&mut buffer, &synced, &[(4..8, "BBB\n")]);
    assert_eq!(outcome.held[0].overlaps, [deletion]);
}

/// A reject or an undo since the base is an unsaved change like any other.
#[test]
fn an_undo_since_the_base_overlaps() {
    let disk = "aaa\nbbb\nccc\n";
    let mut buffer = buffer(disk);
    // An agent hunk that is on disk and in the buffer; then the snapshot that equals the disk.
    let hunk = buffer
        .edit(OTHER_AGENT, [(4..8, "BBB\n")])
        .unwrap()
        .unwrap()
        .id;
    let synced = buffer.snapshot();
    assert_eq!(synced.text(), "aaa\nBBB\nccc\n");
    // The user rejects that hunk in the buffer (the disk still has it).
    buffer.undo_ops(USER, &[hunk], RejectMode::Refuse).unwrap();
    assert_eq!(buffer.text(), disk);

    // A new write on the same line: held, and the rejected hunk is named.
    let outcome = hold(&mut buffer, &synced, &[(4..8, "again\n")]);
    assert_eq!(outcome.held.len(), 1);
    assert_eq!(outcome.held[0].overlaps, [hunk]);
    assert_eq!(buffer.text(), disk);
    // A write elsewhere merges.
    let outcome = hold(&mut buffer, &synced, &[(8..12, "CCC\n")]);
    assert!(outcome.held.is_empty());
    assert_eq!(buffer.text(), "aaa\nbbb\nCCC\n");
}

#[test]
fn malformed_calls_are_refused_without_a_change() {
    let mut buffer = buffer("aé\nb\n");
    let base = buffer.snapshot();
    let apply =
        |buffer: &mut Buffer, base: &crate::BufferSnapshot, list: &[(Range<usize>, &str)]| {
            buffer.apply_at(
                base,
                edits(list),
                AGENT,
                Cause::DiskReload,
                OverlapPolicy::Apply,
            )
        };
    for (list, index) in [
        (vec![(2..2, "x")], 0),              // inside "é"
        (vec![(0..9, "x")], 0),              // past the end
        (vec![(0..1, "x"), (0..1, "y")], 1), // overlapping
        (vec![(4..4, "x"), (1..1, "y")], 1), // out of order
    ] {
        assert_eq!(
            apply(&mut buffer, &base, &list),
            Err(MergeError::BadRange { index }),
            "{list:?}"
        );
    }
    #[allow(clippy::reversed_empty_ranges)]
    let reversed = vec![(3..1, "x")];
    assert_eq!(
        apply(&mut buffer, &base, &reversed),
        Err(MergeError::BadRange { index: 0 })
    );

    // A snapshot of another buffer, and one that is newer than the buffer it is applied to.
    let mut elsewhere = Buffer::with_replica(
        BufferId(2),
        ReplicaId(0),
        Rope::from_str("aé\nb\n"),
        Author::Replay,
    )
    .unwrap();
    elsewhere.intern_author(Author::User).unwrap();
    assert_eq!(
        apply(&mut buffer, &elsewhere.snapshot(), &[(0..1, "x")]),
        Err(MergeError::ForeignBase)
    );
    let mut ahead = self::buffer("aé\nb\n");
    ahead.edit(USER, [(0..0, "x")]).unwrap().unwrap();
    assert_eq!(
        apply(&mut buffer, &ahead.snapshot(), &[(0..1, "x")]),
        Err(MergeError::ForeignBase)
    );

    buffer.start_transaction(USER, Cause::Typing).unwrap();
    assert_eq!(
        apply(&mut buffer, &base, &[(0..1, "x")]),
        Err(MergeError::TransactionOpen)
    );
    buffer.end_transaction();
    assert_eq!(buffer.text(), "aé\nb\n");
    assert!(buffer.operations().is_empty());

    // Edits that change nothing make no operation and no transaction.
    let outcome = apply(&mut buffer, &base, &[(1..1, ""), (4..4, "")]).unwrap();
    assert_eq!((outcome.applied, outcome.ops), (None, vec![None, None]));
    assert!(buffer.operations().is_empty());
}

// ---------------------------------------------------------------------------------------------
// proptest: a clean buffer
// ---------------------------------------------------------------------------------------------

fn some_lines(max: usize) -> impl Strategy<Value = String> {
    let line = prop_oneof![
        5 => "[abc ]{0,6}",
        1 => Just("é€😀".to_string()),
        1 => Just("    }".to_string()),
        1 => Just(String::new()),
    ];
    (prop::collection::vec(line, 0..max), any::<bool>()).prop_map(|(lines, newline)| {
        let mut text = lines.join("\n");
        if newline && !text.is_empty() {
            text.push('\n');
        }
        text
    })
}

/// A new text made from `old` the way a tool edits a file: lines changed, added and removed.
fn rewritten(old: &str, changes: &[(u16, u8, String)]) -> String {
    let mut lines: Vec<String> = old.split_inclusive('\n').map(str::to_string).collect();
    for (seed, kind, text) in changes {
        let at = *seed as usize % (lines.len() + 1);
        match kind % 4 {
            0 if at < lines.len() => {
                lines.remove(at);
            }
            1 if at < lines.len() => lines[at] = format!("{text}\n"),
            2 if at < lines.len() => lines[at].insert_str(0, text),
            _ => lines.insert(at, format!("{text}\n")),
        }
    }
    lines.concat()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(400),
        max_shrink_iters: 20_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// ED-S4-06: on a clean buffer, `apply_at(S, diff(S, D))` gives D exactly.
    ///
    /// The buffer is not fresh: it first gets a history of edits and undos by several authors, so
    /// `S` is a snapshot over many fragments and tombstones. Then nothing is changed after `S`.
    /// The new text `D` is once a tool-like rewrite of `S` and once an unrelated text.
    #[test]
    fn on_a_clean_buffer_the_diff_gives_the_new_text_exactly(
        base in some_lines(12),
        history in prop::collection::vec((0u8..3, any::<u32>(), 0u8..6, "[ab\n]{0,4}", any::<bool>()), 0..20),
        changes in prop::collection::vec((any::<u16>(), any::<u8>(), "[abc ]{0,5}"), 0..6),
        unrelated in some_lines(12),
        which in any::<bool>(),
        hold in any::<bool>(),
    ) {
        let mut buffer = buffer(&base);
        let mut made: Vec<OpId> = Vec::new();
        for (author, seed, delete, text, undo) in &history {
            let rope = buffer.rope().clone();
            let start = rope.clip_offset(*seed as usize % (rope.len() + 1), crate::Bias::Left);
            let end = rope.clip_offset((start + *delete as usize).min(rope.len()), crate::Bias::Right);
            let author = [USER, AGENT, OTHER_AGENT][*author as usize];
            if let Some(applied) = buffer.edit(author, [(start..end, text.as_str())]).unwrap() {
                made.push(applied.id);
            }
            if *undo && !made.is_empty() {
                let op = made[*seed as usize % made.len()];
                buffer.undo_ops(USER, &[op], RejectMode::KeepLater).unwrap();
            }
        }

        let s = buffer.snapshot();
        let old = s.text();
        let new = if which { rewritten(&old, &changes) } else { unrelated };
        let incoming = diff(&old, &new);
        let count = incoming.len();
        let policy = if hold { OverlapPolicy::HoldOverlapping } else { OverlapPolicy::Apply };
        let outcome = buffer.apply_at(&s, incoming, AGENT, Cause::DiskReload, policy).unwrap();

        prop_assert_eq!(buffer.text(), new.clone());
        prop_assert!(outcome.held.is_empty(), "nothing can overlap on a clean buffer");
        prop_assert_eq!(outcome.ops.len(), count);
        prop_assert!(outcome.ops.iter().all(Option::is_some));
        prop_assert_eq!(outcome.applied.is_some(), count > 0);
        buffer.check_invariants();
        // The old snapshot is untouched, and rejecting the whole write gives the old text back.
        prop_assert_eq!(s.text(), old.clone());
        if let Some(transaction) = outcome.applied {
            buffer.undo_transaction(USER, transaction, RejectMode::Refuse).unwrap();
            prop_assert_eq!(buffer.text(), old);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// proptest: unsaved user edits, against the rule written on base positions
// ---------------------------------------------------------------------------------------------

type Raw = (u16, u8, String);

/// Sorted, disjoint ranges of a text of `len` bytes (ASCII, so every offset is a boundary).
fn ranges(len: usize, raw: &[Raw]) -> Vec<(Range<usize>, String)> {
    let mut starts: Vec<(usize, usize, &String)> = raw
        .iter()
        .map(|(seed, delete, text)| (*seed as usize % (len + 1), *delete as usize, text))
        .collect();
    starts.sort_by_key(|r| r.0);
    (0..starts.len())
        .map(|i| {
            let (start, delete, text) = starts[i];
            let limit = starts.get(i + 1).map_or(len, |next| next.0);
            (start..(start + delete).min(limit), text.clone())
        })
        .collect()
}

/// The overlap rule on positions of the base text: does `agent` overlap the user's edits?
fn overlaps(base: &str, user: &[(Range<usize>, String)], agent: &(Range<usize>, String)) -> bool {
    let (range, _) = agent;
    let deleted = |at: usize| user.iter().any(|(r, _)| r.contains(&at));
    // The user's text lands at the end of the range it replaces.
    let typed_at = |at: usize| -> String {
        user.iter()
            .filter(|(r, _)| r.end == at)
            .map(|(_, t)| t.as_str())
            .collect()
    };
    if range.is_empty() {
        let at = range.start;
        let typed = typed_at(at);
        (!typed.is_empty() && !typed.ends_with('\n'))
            || (at > 0 && at < base.len() && deleted(at - 1) && deleted(at))
    } else {
        let before = typed_at(range.start);
        let ends_with_newline = base.as_bytes()[range.end - 1] == b'\n';
        range.clone().any(deleted)
            || (range.start + 1..range.end).any(|at| !typed_at(at).is_empty())
            || (!before.is_empty() && !before.ends_with('\n'))
            || (!ends_with_newline
                && user
                    .iter()
                    .any(|(r, t)| r.is_empty() && r.start == range.end && !t.is_empty()))
    }
}

/// The base text with the user's edits and the given agent edits applied, built position by
/// position. At one position the order is: the text that replaces an agent range ending here,
/// what the user put here, what the agent inserts here.
fn merged(
    base: &str,
    user: &[(Range<usize>, String)],
    agent: &[&(Range<usize>, String)],
) -> String {
    let mut out = String::new();
    for at in 0..=base.len() {
        for (range, text) in agent {
            if !range.is_empty() && range.end == at {
                out.push_str(text);
            }
        }
        for (range, text) in user {
            if range.end == at {
                out.push_str(text);
            }
        }
        for (range, text) in agent {
            if range.is_empty() && range.start == at {
                out.push_str(text);
            }
        }
        let gone =
            user.iter().any(|(r, _)| r.contains(&at)) || agent.iter().any(|(r, _)| r.contains(&at));
        if at < base.len() && !gone {
            out.push_str(&base[at..at + 1]);
        }
    }
    out
}

fn ascii_text() -> impl Strategy<Value = String> {
    "[ab\n]{0,4}"
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(1_000),
        max_shrink_iters: 40_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Held edits only when the overlap is real (plan/04 §9), and the merged text is what it
    /// should be.
    ///
    /// The user's unsaved edits are one operation with up to three ranges; the agent's write has
    /// up to four. Which of the agent's edits must be held, and the resulting text, are worked
    /// out on positions of the base text by `overlaps` and `merged` above.
    #[test]
    fn edits_are_held_exactly_when_they_overlap_the_users_unsaved_text(
        base in "[ab\n]{0,24}",
        user_raw in prop::collection::vec((any::<u16>(), 0u8..5, ascii_text()), 0..=3),
        agent_raw in prop::collection::vec((any::<u16>(), 0u8..5, ascii_text()), 1..=4),
    ) {
        let user = ranges(base.len(), &user_raw);
        let agent = ranges(base.len(), &agent_raw);

        let mut buffer = buffer(&base);
        let s = buffer.snapshot();
        let typed = buffer.edit(USER, user.iter().map(|(r, t)| (r.clone(), t.as_str()))).unwrap();
        let users_text = buffer.text();
        prop_assert_eq!(&users_text, &merged(&base, &user, &[]));

        let incoming = agent.iter().map(|(r, t)| (r.clone(), Arc::from(t.as_str()))).collect();
        let outcome = buffer
            .apply_at(&s, incoming, AGENT, Cause::AgentToolCall, OverlapPolicy::HoldOverlapping)
            .unwrap();
        buffer.check_invariants();

        let noop = |edit: &(Range<usize>, String)| edit.0.is_empty() && edit.1.is_empty();
        let expect_held: Vec<usize> = (0..agent.len())
            .filter(|&i| !noop(&agent[i]) && overlaps(&base, &user, &agent[i]))
            .collect();
        let held: Vec<usize> = outcome.held.iter().map(|held| held.index).collect();
        prop_assert_eq!(&held, &expect_held, "user {:?} agent {:?}", &user, &agent);
        for held in &outcome.held {
            prop_assert_eq!(&held.overlaps, &typed.iter().map(|a| a.id).collect::<Vec<_>>());
            prop_assert_eq!(&*held.new_text, agent[held.index].1.as_str());
            prop_assert!(buffer.resolve(&held.range.start) <= buffer.resolve(&held.range.end));
        }
        for (i, op) in outcome.ops.iter().enumerate() {
            prop_assert_eq!(op.is_some(), !noop(&agent[i]) && !expect_held.contains(&i));
        }

        let applied: Vec<&(Range<usize>, String)> = (0..agent.len())
            .filter(|i| !expect_held.contains(i))
            .map(|i| &agent[i])
            .collect();
        prop_assert_eq!(
            buffer.text(),
            merged(&base, &user, &applied),
            "user {:?} agent {:?} held {:?}", &user, &agent, &expect_held
        );

        // Rejecting the agent's write leaves exactly the user's unsaved text.
        if let Some(transaction) = outcome.applied {
            buffer.undo_transaction(USER, transaction, RejectMode::Refuse).unwrap();
        }
        prop_assert_eq!(buffer.text(), users_text);

        // The same write with `Apply` holds nothing and never fails.
        let mut forced = self::buffer(&base);
        let s = forced.snapshot();
        forced.edit(USER, user.iter().map(|(r, t)| (r.clone(), t.as_str()))).unwrap();
        let incoming = agent.iter().map(|(r, t)| (r.clone(), Arc::from(t.as_str()))).collect();
        let outcome = forced
            .apply_at(&s, incoming, AGENT, Cause::AgentToolCall, OverlapPolicy::Apply)
            .unwrap();
        prop_assert!(outcome.held.is_empty());
        forced.check_invariants();
        if expect_held.is_empty() {
            prop_assert_eq!(forced.text(), buffer_after(&base, &user, &agent));
        }
    }
}

/// The merged text when nothing is held.
fn buffer_after(
    base: &str,
    user: &[(Range<usize>, String)],
    agent: &[(Range<usize>, String)],
) -> String {
    merged(base, user, &agent.iter().collect::<Vec<_>>())
}
