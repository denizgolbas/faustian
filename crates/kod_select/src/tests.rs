//! Unit tests and the proptest model test (plan/10 T-0.3) for multi-cursor editing. The model is
//! in `model.rs`; the proptest runs random commands, plus edits by another author, against it and
//! a real buffer and checks they agree after every step.

// `[0..0]` is a list of one cursor and `8..4` a reversed selection, on purpose.
#![allow(clippy::single_range_in_vec_init, clippy::reversed_empty_ranges)]

use std::ops::Range;

use proptest::prelude::*;

use super::*;
use kod_text::{Author, BufferId, Operation, Rope};

fn cases(default: u32) -> u32 {
    let env = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u32>().ok());
    env("PROPTEST_CASES").unwrap_or_else(|| default * env("KOD_TEXT_CASES_X").unwrap_or(1))
}

fn new_buffer(text: &str) -> (Buffer, AuthorId, AuthorId) {
    let mut buffer = Buffer::new(BufferId(1), Rope::from_str(text), Author::Replay).unwrap();
    let user = buffer.intern_author(Author::User).unwrap();
    let agent = buffer
        .intern_author(Author::Cli {
            client: "test-agent".into(),
        })
        .unwrap();
    (buffer, user, agent)
}

fn ranges(set: &SelectionSet, snapshot: &BufferSnapshot) -> Vec<Range<usize>> {
    set.all(snapshot).iter().map(|s| s.range()).collect()
}

/// `count` cursors, one at the end of each of the first `count` lines.
fn cursors_at_line_ends(buffer: &Buffer, count: usize) -> SelectionSet {
    let rope = buffer.rope();
    let ends = (0..count as u32).map(|row| {
        let o = rope.point_to_offset(kod_text::Point::new(row, rope.line_len(row)));
        o..o
    });
    SelectionSet::from_offsets(buffer, ends)
}

// ---------------------------------------------------------------------------------------------
// One keystroke, one op, one step
// ---------------------------------------------------------------------------------------------

#[test]
fn a_100_cursor_keystroke_is_one_op_with_100_ranges() {
    let text: String = (0..100).map(|i| format!("line {i}\n")).collect();
    let (mut buffer, user, _) = new_buffer(&text);
    let mut sel = cursors_at_line_ends(&buffer, 100);
    assert_eq!(sel.len(), 100);

    let ops_before = buffer.operations().len();
    let step = insert_at_selections(&mut buffer, &mut sel, ";", user).expect("an edit");
    assert_eq!(buffer.operations().len(), ops_before + 1, "one op");
    assert_eq!(step.ranges, 100);
    assert_eq!(step.patch.edits().len(), 100);
    let Operation::Edit {
        id,
        author,
        ranges: op_ranges,
        new_text,
        ..
    } = buffer.operations().last().unwrap()
    else {
        unreachable!()
    };
    assert_eq!(*id, step.op);
    assert_eq!(*author, user);
    assert_eq!(op_ranges.len(), 100);
    assert_eq!(new_text.len(), 100);
    let expected: String = (0..100).map(|i| format!("line {i};\n")).collect();
    assert_eq!(buffer.text(), expected);

    // Cursors sit after what they typed; the step remembers where they were.
    let after = ranges(&sel, &buffer);
    assert_eq!(after.len(), 100);
    for (i, r) in after.iter().enumerate() {
        assert!(r.is_empty());
        assert_eq!(&buffer.text()[..r.start], &expected[..r.start]);
        assert!(expected[..r.start].ends_with(&format!("line {i};")));
    }
    assert_eq!(ranges(&step.before, &buffer).len(), 100);
    assert_eq!(ranges(&step.after, &buffer), after);
}

/// One step means: dropping the one op from the log undoes the whole keystroke at all 100 cursors
/// and nothing else. Replaying the log without its last entry gives the text before the keystroke.
#[test]
fn dropping_the_one_op_undoes_all_100_cursors() {
    let text: String = (0..100).map(|i| format!("fn f{i}() {{}}\n")).collect();
    let (mut buffer, user, agent) = new_buffer(&text);
    buffer.edit(agent, [(0..0, "// agent\n")]).unwrap();
    let mut sel = cursors_at_line_ends(&buffer, 101);
    insert_at_selections(&mut buffer, &mut sel, "x", user).unwrap();
    let before_keystroke = buffer.text();
    let mut sel_before = sel.clone();
    let step = delete_backward(&mut buffer, &mut sel, user).unwrap();
    assert_eq!(step.ranges, 101);

    let (mut replay, _, _) = new_buffer(&text);
    let log = buffer.operations();
    for op in &log[..log.len() - 1] {
        replay.apply(op).unwrap();
    }
    assert_eq!(replay.text(), before_keystroke);
    replay.apply(log.last().unwrap()).unwrap();
    assert_eq!(replay.text(), buffer.text());

    // The step's `before` set is the cursors as they were.
    sel_before.refresh(&replay);
    assert_eq!(step.before.len(), sel_before.len());
}

#[test]
fn ten_cursors_type_a_word_one_op_per_key() {
    let text = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\n";
    let (mut buffer, user, _) = new_buffer(text);
    let mut sel = SelectionSet::from_offsets(&buffer, (0..10).map(|i| 2 * i..2 * i));
    for ch in ["l", "e", "t", " "] {
        let n = buffer.operations().len();
        let step = insert_at_selections(&mut buffer, &mut sel, ch, user).unwrap();
        assert_eq!(buffer.operations().len(), n + 1);
        assert_eq!(step.ranges, 10);
    }
    assert_eq!(
        buffer.text(),
        "let a\nlet b\nlet c\nlet d\nlet e\nlet f\nlet g\nlet h\nlet i\nlet j\n"
    );
    assert_eq!(buffer.operations().len(), 4);
}

#[test]
fn typing_replaces_each_selection() {
    let (mut buffer, user, _) = new_buffer("one two three");
    let mut sel = SelectionSet::from_offsets(&buffer, [0..3, 8..4, 8..13]);
    // 4..8 ("two ") reversed and 8..13 touch: two non-empty selections stay apart.
    assert_eq!(sel.len(), 3);
    insert_at_selections(&mut buffer, &mut sel, "X", user).unwrap();
    assert_eq!(buffer.text(), "X XX");
    assert_eq!(ranges(&sel, &buffer), vec![1..1, 3..3, 4..4]);
}

#[test]
fn backspace_merges_cursors_that_meet() {
    let (mut buffer, user, _) = new_buffer("abcdef");
    let mut sel = SelectionSet::from_offsets(&buffer, [1..1, 2..2, 3..3, 6..6]);
    let step = delete_backward(&mut buffer, &mut sel, user).unwrap();
    assert_eq!(step.ranges, 4);
    assert_eq!(buffer.text(), "de");
    assert_eq!(ranges(&sel, &buffer), vec![0..0, 2..2]);
}

#[test]
fn backspace_at_the_start_only_is_no_op() {
    let (mut buffer, user, _) = new_buffer("abc");
    let mut sel = SelectionSet::from_offsets(&buffer, [0..0]);
    assert!(delete_backward(&mut buffer, &mut sel, user).is_none());
    assert!(buffer.operations().is_empty());
    let mut sel = SelectionSet::from_offsets(&buffer, [0..0, 2..2]);
    let step = delete_backward(&mut buffer, &mut sel, user).unwrap();
    assert_eq!(step.ranges, 1, "the cursor at 0 adds no range");
    assert_eq!(buffer.text(), "ac");
}

#[test]
fn delete_steps_over_whole_chars() {
    let (mut buffer, user, _) = new_buffer("é€😀z");
    let mut sel = SelectionSet::from_offsets(&buffer, [0..0, 2..2, 5..5]);
    delete_forward(&mut buffer, &mut sel, user).unwrap();
    assert_eq!(buffer.text(), "z");
    let (mut buffer, user, _) = new_buffer("é€😀z");
    let mut sel = SelectionSet::from_offsets(&buffer, [2..2, 5..5, 9..9]);
    delete_backward(&mut buffer, &mut sel, user).unwrap();
    assert_eq!(buffer.text(), "z");
}

#[test]
fn cursors_follow_edits_by_others() {
    let (mut buffer, user, agent) = new_buffer("aaa\nbbb\nccc\n");
    let mut sel = cursors_at_line_ends(&buffer, 3);
    assert_eq!(ranges(&sel, &buffer), vec![3..3, 7..7, 11..11]);
    // The agent inserts a line at the top and text right at the second cursor.
    buffer.edit(agent, [(0..0, "new\n"), (7..7, "!!")]).unwrap();
    assert_eq!(buffer.text(), "new\naaa\nbbb!!\nccc\n");
    // Left-biased: the agent's text at the cursor went after it.
    assert_eq!(ranges(&sel, &buffer), vec![7..7, 11..11, 17..17]);
    insert_at_selections(&mut buffer, &mut sel, ";", user).unwrap();
    assert_eq!(buffer.text(), "new\naaa;\nbbb;!!\nccc;\n");
}

#[test]
fn selection_edges_keep_text_inserted_there_outside() {
    let (mut buffer, _, agent) = new_buffer("0123456789");
    let sel = SelectionSet::from_offsets(&buffer, [2..5]);
    buffer.edit(agent, [(2..2, "AA"), (5..5, "BB")]).unwrap();
    assert_eq!(buffer.text(), "01AA234BB56789");
    assert_eq!(ranges(&sel, &buffer), vec![4..7]);
}

#[test]
fn edits_by_others_can_merge_selections() {
    let (mut buffer, user, agent) = new_buffer("aXbXc");
    let mut sel = SelectionSet::from_offsets(&buffer, [1..1, 3..3]);
    buffer.edit(agent, [(1..4, "")]).unwrap();
    assert_eq!(buffer.text(), "ac");
    assert_eq!(ranges(&sel, &buffer), vec![1..1]);
    insert_at_selections(&mut buffer, &mut sel, "-", user).unwrap();
    assert_eq!(buffer.text(), "a-c");
    assert_eq!(sel.len(), 1);
}

/// Without `refresh`, a cursor left on a deleted character ends up after text typed at that place
/// later (kod_text's anchor rule). With `refresh` it stays before it, like a fresh cursor.
#[test]
fn refresh_ties_cursors_to_visible_text_again() {
    for refresh in [false, true] {
        let (mut buffer, _, agent) = new_buffer("abXcd");
        let mut sel = SelectionSet::from_offsets(&buffer, [3..3]);
        buffer.edit(agent, [(2..3, "")]).unwrap();
        assert_eq!(ranges(&sel, &buffer), vec![2..2]);
        if refresh {
            sel.refresh(&buffer);
        }
        buffer.edit(agent, [(2..2, "YY")]).unwrap();
        let expected = if refresh { 2..2 } else { 4..4 };
        assert_eq!(ranges(&sel, &buffer), vec![expected], "refresh: {refresh}");
    }
}

#[test]
fn newest_survives_merging() {
    let (buffer, _, _) = new_buffer("abcdef");
    let mut sel = SelectionSet::from_offsets(&buffer, [1..1]);
    let id = sel.add(&buffer, 1..3);
    assert_eq!(sel.len(), 1);
    assert_eq!(sel.newest().id, id);
}

// ---------------------------------------------------------------------------------------------
// What an undo step needs: the selections before, ids and directions
// ---------------------------------------------------------------------------------------------

/// `EditStep::before` is exactly the set the command started from (same anchors, ids,
/// directions), and resolves to where the cursors were, both in the old text and in the new one.
#[test]
fn step_before_is_the_selection_set_before_the_keystroke() {
    let (mut buffer, user, _) = new_buffer("ab\ncd\nef\n");
    let mut sel = SelectionSet::from_offsets(&buffer, [2..2, 5..5, 8..6]);
    let old = buffer.snapshot();
    let start = sel.clone();
    let step = insert_at_selections(&mut buffer, &mut sel, "X", user).unwrap();
    assert_eq!(buffer.text(), "abX\ncdX\nX\n");

    assert_eq!(step.before.anchors(), start.anchors());
    assert_eq!(ranges(&step.before, &old), vec![2..2, 5..5, 6..8]);
    // In the new text: the cursors were left-biased, so they sit before the typed text; the
    // replaced selection collapsed to where it was.
    assert_eq!(ranges(&step.before, &buffer), vec![2..2, 6..6, 8..8]);
    assert_eq!(ranges(&step.after, &buffer), vec![3..3, 7..7, 9..9]);
    assert_eq!(step.after.anchors(), sel.anchors());
    assert!(step.before.all(&old)[2].reversed);
}

#[test]
fn ids_survive_edits_and_merges_keep_the_newest() {
    let (mut buffer, user, _) = new_buffer("abcdef");
    let mut sel = SelectionSet::from_offsets(&buffer, [1..1, 2..2, 5..5]);
    let ids = |sel: &SelectionSet, b: &Buffer| -> Vec<u32> {
        sel.all(b).iter().map(|s| s.id.0).collect()
    };
    assert_eq!(ids(&sel, &buffer), vec![0, 1, 2]);
    insert_at_selections(&mut buffer, &mut sel, "_", user).unwrap();
    assert_eq!(buffer.text(), "a_b_cde_f");
    assert_eq!(ids(&sel, &buffer), vec![0, 1, 2]);
    // Two backspaces: the first two cursors meet at 1; the merged one keeps the newer id.
    delete_backward(&mut buffer, &mut sel, user).unwrap();
    delete_backward(&mut buffer, &mut sel, user).unwrap();
    assert_eq!(buffer.text(), "cdf");
    assert_eq!(ids(&sel, &buffer), vec![1, 2]);
    assert_eq!(sel.newest().id, SelectionId(2));
}

#[test]
fn a_selection_that_collapses_is_no_longer_reversed() {
    let (mut buffer, user, agent) = new_buffer("abcdef");
    let mut sel = SelectionSet::from_offsets(&buffer, [4..1]);
    let s = sel.all(&buffer)[0];
    assert!(s.reversed);
    assert_eq!((s.range(), s.head()), (1..4, 1));
    // Another author deletes the selected text; the selection becomes a cursor.
    buffer.edit(agent, [(0..5, "")]).unwrap();
    sel.refresh(&buffer);
    let s = sel.all(&buffer)[0];
    assert_eq!(s.range(), 0..0);
    assert!(!s.reversed);
    assert!(!sel.anchors()[0].reversed);
    // A cursor made by typing is never reversed either.
    let mut sel = SelectionSet::from_offsets(&buffer, [1..0]);
    insert_at_selections(&mut buffer, &mut sel, "x", user).unwrap();
    assert!(!sel.all(&buffer)[0].reversed);
}

#[test]
fn select_nothing_keeps_the_newest_as_a_cursor_at_its_head() {
    let (buffer, _, _) = new_buffer("0123456789");
    for (newest, head) in [(7..3, 3), (3..7, 7)] {
        let mut sel = SelectionSet::from_offsets(&buffer, [0..1]);
        let id = sel.add(&buffer, newest);
        sel.select(&buffer, Vec::new());
        let all = sel.all(&buffer);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].range(), all[0].id), (head..head, id));
        assert!(!all[0].reversed);
    }
}

// ---------------------------------------------------------------------------------------------
// One keystroke, one undo step (Buffer::undo from ED-S4-05)
// ---------------------------------------------------------------------------------------------

/// At 10 and 100 cursors, typing one character and one backspace are each undone by **one**
/// `Buffer::undo` and brought back by one `redo`; the step's transaction is the one undo names,
/// and `EditStep::before` / `after` are where the cursors go after undo / redo.
#[test]
fn one_keystroke_at_n_cursors_is_one_undo_step() {
    for n in [10usize, 100] {
        let text: String = (0..n).map(|i| format!("line {i} é€😀\n")).collect();
        let (mut buffer, user, _) = new_buffer(&text);
        let mut sel = cursors_at_line_ends(&buffer, n);
        let original = ranges(&sel, &buffer);

        // Typing.
        let step = insert_at_selections(&mut buffer, &mut sel, "x", user).unwrap();
        assert_eq!(step.ranges, n);
        assert_eq!(step.transaction, kod_text::TransactionId(step.op));
        let typed = buffer.text();
        let typed_cursors = ranges(&sel, &buffer);
        assert_ne!(typed, text);

        let (undone, _) = buffer.undo().expect("one undo step");
        assert_eq!(undone, step.transaction);
        assert_eq!(
            buffer.text(),
            text,
            "{n} cursors: one undo takes all of the keystroke back"
        );
        assert_eq!(
            ranges(&step.before, &buffer),
            original,
            "{n}: cursors go back where they were"
        );
        assert!(buffer.undo().is_none(), "{n}: nothing else to undo");

        let (redone, _) = buffer.redo().expect("one redo step");
        assert_eq!(redone, step.transaction);
        assert_eq!(buffer.text(), typed);
        assert_eq!(ranges(&step.after, &buffer), typed_cursors);
        assert!(buffer.redo().is_none());

        // Backspace (deletes the typed `x` and, after undo of that, nothing else changes).
        let mut sel = step.after.clone();
        let step = delete_backward(&mut buffer, &mut sel, user).unwrap();
        assert_eq!(step.ranges, n);
        assert_eq!(step.transaction, kod_text::TransactionId(step.op));
        assert_eq!(buffer.text(), text);
        let deleted_cursors = ranges(&sel, &buffer);

        let (undone, _) = buffer.undo().expect("one undo step");
        assert_eq!(undone, step.transaction);
        assert_eq!(
            buffer.text(),
            typed,
            "{n} cursors: one undo brings all {n} characters back"
        );
        assert_eq!(ranges(&step.before, &buffer), typed_cursors);

        let (redone, _) = buffer.redo().expect("one redo step");
        assert_eq!(redone, step.transaction);
        assert_eq!(buffer.text(), text);
        assert_eq!(ranges(&step.after, &buffer), deleted_cursors);
    }
}

// ---------------------------------------------------------------------------------------------
// The model test (plan/10 T-0.3)
// ---------------------------------------------------------------------------------------------

#[path = "model.rs"]
mod model;
use model::{Action, check};

fn some_text(max: usize) -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            6 => proptest::char::range('a', 'e'),
            2 => Just(' '),
            2 => Just('\n'),
            1 => Just('é'),
            1 => Just('€'),
            1 => Just('😀'),
        ],
        0..=max,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

fn action() -> impl Strategy<Value = Action> {
    prop_oneof![
        5 => some_text(3).prop_map(Action::Type),
        3 => Just(Action::Backspace),
        2 => Just(Action::Delete),
        2 => (0..=1000u16, 0..=1000u16, some_text(4))
            .prop_map(|(a, b, t)| Action::Remote(a.min(b), a.max(b), t)),
        1 => (0..=1000u16, 0..=1000u16).prop_map(|(a, b)| Action::Add(a, b)),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases(256)))]

    #[test]
    fn multi_cursor_matches_the_model(
        base in some_text(60),
        raw in proptest::collection::vec((0..=1000u16, 0..=1000u16), 1..=12),
        actions in proptest::collection::vec(action(), 1..40),
    ) {
        if let Err(e) = check(&base, &raw, &actions) {
            prop_assert!(false, "{}", e);
        }
    }
}
