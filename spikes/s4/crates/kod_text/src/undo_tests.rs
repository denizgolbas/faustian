//! ED-S4-05 acceptance: transactions, selective undo, the dependency rule and `RejectMode`.
//!
//! - Worked examples K3, K4, K5 (plan/04-editor-core-deep.md §3.6) with exact bytes, and K14/K15
//!   for the user's own undo.
//! - Property tests against a model. The model (`Model`) is one `Vec` with a char per entry: who
//!   inserted it, who deleted it, and a table of undo counts. It answers "what is visible", "what
//!   stands on this edit" and "what should this undo do" by plain walks over that `Vec`; it shares
//!   no code with the buffer.
//! - `apply` against logs that are wrong on purpose (the findings carried over from the review of
//!   ED-S4-04).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

use proptest::prelude::*;

use crate::{
    AgentRef, ApplyError, Author, AuthorId, Buffer, BufferId, Cause, ChatId, FragmentInfo,
    FullOffset, OpId, Operation, RejectMode, ReplicaId, Rope, TransactionId, UndoConflict,
    UndoError,
};

fn cases(default: u32) -> u32 {
    let env = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u32>().ok());
    env("PROPTEST_CASES").unwrap_or_else(|| default * env("KOD_TEXT_CASES_X").unwrap_or(1))
}

fn agent(chat: &str) -> Author {
    Author::Agent(AgentRef {
        chat: ChatId(chat.into()),
        tool_call: None,
        change_set: None,
        machine: None,
    })
}

/// Author ids in every test buffer: 0 = the base text, then these.
const USER: AuthorId = AuthorId(1);
const AGENT_A: AuthorId = AuthorId(2);
const AGENT_B: AuthorId = AuthorId(3);
const DISK: AuthorId = AuthorId(4);

fn test_authors() -> Vec<Author> {
    vec![
        Author::User,
        agent("chat-a"),
        agent("chat-b"),
        Author::Disk {
            attributed_to: None,
        },
    ]
}

fn buffer_with(id: u64, replica: u16, base: &str) -> Buffer {
    let mut buffer = Buffer::with_replica(
        BufferId(id),
        ReplicaId(replica),
        Rope::from_str(base),
        Author::Replay,
    )
    .unwrap();
    let ids: Vec<AuthorId> = test_authors()
        .into_iter()
        .map(|author| buffer.intern_author(author).unwrap())
        .collect();
    assert_eq!(ids, [USER, AGENT_A, AGENT_B, DISK]);
    buffer
}

fn buffer(base: &str) -> Buffer {
    buffer_with(1, 0, base)
}

/// Replaces the one place `old` occurs with `new`, as one operation.
fn replace(buffer: &mut Buffer, author: AuthorId, old: &str, new: &str) -> OpId {
    let text = buffer.text();
    let at = text.find(old).expect("the text to replace is there");
    assert_eq!(text.matches(old).count(), 1, "{old:?} must occur once");
    buffer
        .edit(author, [(at..at + old.len(), new)])
        .unwrap()
        .expect("a real edit")
        .id
}

/// Replays the log into a second buffer on another replica; both must agree on everything.
fn assert_replays(source: &Buffer, base: &str) {
    let mut replica = buffer_with(2, 9, base);
    for operation in source.operations() {
        let applied = replica.apply(operation).expect("the log replays in order");
        assert_eq!(applied.id, operation.id());
    }
    replica.check_invariants();
    assert_eq!(replica.text(), source.text());
    assert_eq!(replica.fragments_for_test(), source.fragments_for_test());
    assert_eq!(replica.version(), source.version());
    assert_eq!(replica.operations(), source.operations());
}

// ---------------------------------------------------------------------------------------------
// K3, K4, K5
// ---------------------------------------------------------------------------------------------

const BASE: &str = "fn main() {\n    old();\n}\n";
const AGENT_TEXT: &str = "    first();\n    second();\n";

/// The agent's pending hunk: one line replaced by two.
fn agent_hunk() -> (Buffer, OpId) {
    let mut buffer = buffer(BASE);
    let hunk = replace(&mut buffer, AGENT_A, "    old();\n", AGENT_TEXT);
    assert_eq!(
        buffer.text(),
        "fn main() {\n    first();\n    second();\n}\n"
    );
    (buffer, hunk)
}

/// K3: the user types inside a pending agent hunk, then rejects it. Only the agent's text goes;
/// what the user typed stays (F-REV-5). The same in every mode: the user's edits never block.
#[test]
fn k3_rejecting_a_hunk_keeps_what_the_user_typed_inside_it() {
    for mode in [
        RejectMode::Refuse,
        RejectMode::Cascade,
        RejectMode::KeepLater,
    ] {
        let (mut buffer, hunk) = agent_hunk();
        let at = buffer.text().find("    second();").unwrap();
        let typed = buffer
            .edit(USER, [(at..at, "    // mine\n")])
            .unwrap()
            .unwrap()
            .id;
        assert_eq!(
            buffer.text(),
            "fn main() {\n    first();\n    // mine\n    second();\n}\n"
        );

        let report = buffer.undo_ops(USER, &[hunk], mode).unwrap();
        assert_eq!(buffer.text(), "fn main() {\n    old();\n    // mine\n}\n");
        assert_eq!(report.undone, [hunk], "{mode:?}");
        assert!(report.cascaded.is_empty() && report.kept.is_empty());
        assert!(buffer.is_undone(hunk) && !buffer.is_undone(typed));
        buffer.check_invariants();

        // Un-reject: the hunk is back around the user's line.
        let redo = buffer.redo_ops(USER, &[hunk]).unwrap();
        assert_eq!(redo.redone, [hunk]);
        assert_eq!(
            buffer.text(),
            "fn main() {\n    first();\n    // mine\n    second();\n}\n"
        );
        assert_replays(&buffer, BASE);
    }
}

/// K4: the user deletes all of a pending agent hunk, then rejects it. The text the agent replaced
/// comes back; the user's deletion no longer matters.
#[test]
fn k4_rejecting_a_hunk_the_user_deleted_brings_the_original_back() {
    for mode in [
        RejectMode::Refuse,
        RejectMode::Cascade,
        RejectMode::KeepLater,
    ] {
        let (mut buffer, hunk) = agent_hunk();
        let deletion = replace(&mut buffer, USER, AGENT_TEXT, "");
        assert_eq!(buffer.text(), "fn main() {\n}\n");

        let report = buffer.undo_ops(USER, &[hunk], mode).unwrap();
        assert_eq!(buffer.text(), BASE, "{mode:?}");
        assert_eq!(report.undone, [hunk]);
        assert!(report.cascaded.is_empty() && report.kept.is_empty());

        // The user's Cmd-Z of that deletion changes nothing now: the text it deleted is rejected.
        let (transaction, patch) = buffer.undo().unwrap();
        assert_eq!(transaction, TransactionId(deletion));
        assert!(patch.is_empty());
        assert_eq!(buffer.text(), BASE);
        buffer.check_invariants();
        assert_replays(&buffer, BASE);
    }
}

/// K5: agent B rewrites the lines agent A just wrote; both hunks are pending.
fn k5() -> (Buffer, OpId, OpId) {
    let (mut buffer, a) = agent_hunk();
    let b = replace(&mut buffer, AGENT_B, AGENT_TEXT, "    rewritten();\n");
    assert_eq!(buffer.text(), "fn main() {\n    rewritten();\n}\n");
    (buffer, a, b)
}

#[test]
fn k5_refuse_reports_the_later_agent_and_changes_nothing() {
    let (mut buffer, a, b) = k5();
    let (version, log) = (buffer.version(), buffer.operations().len());
    assert_eq!(
        buffer.undo_ops(USER, &[a], RejectMode::Refuse),
        Err(UndoError::Conflict(UndoConflict {
            dependants: vec![(b, AGENT_B)]
        }))
    );
    assert_eq!(buffer.text(), "fn main() {\n    rewritten();\n}\n");
    assert_eq!(
        (buffer.version(), buffer.operations().len()),
        (version, log)
    );

    // The stack, top first: rejecting B brings A's text back, and then A can be rejected.
    assert_eq!(
        buffer
            .undo_ops(USER, &[b], RejectMode::Refuse)
            .unwrap()
            .undone,
        [b]
    );
    assert_eq!(
        buffer.text(),
        "fn main() {\n    first();\n    second();\n}\n"
    );
    assert_eq!(
        buffer
            .undo_ops(USER, &[a], RejectMode::Refuse)
            .unwrap()
            .undone,
        [a]
    );
    assert_eq!(buffer.text(), BASE);
    assert_replays(&buffer, BASE);
}

#[test]
fn k5_cascade_rejects_both_and_reports_the_later_one() {
    let (mut buffer, a, b) = k5();
    let report = buffer.undo_ops(USER, &[a], RejectMode::Cascade).unwrap();
    assert_eq!(buffer.text(), BASE);
    assert_eq!((report.undone, report.cascaded), (vec![a], vec![b]));
    assert!(report.kept.is_empty());
    assert_eq!(buffer.operations().len(), 3, "one logged undo for both");

    // Un-rejecting only A brings A's text back; B stays rejected until it is named too.
    buffer.redo_ops(USER, &[a]).unwrap();
    assert_eq!(
        buffer.text(),
        "fn main() {\n    first();\n    second();\n}\n"
    );
    buffer.redo_ops(USER, &[b]).unwrap();
    assert_eq!(buffer.text(), "fn main() {\n    rewritten();\n}\n");
    assert_replays(&buffer, BASE);
}

#[test]
fn k5_keep_later_leaves_a_fully_rewritten_hunk_alone() {
    let (mut buffer, a, b) = k5();
    let report = buffer.undo_ops(USER, &[a], RejectMode::KeepLater).unwrap();
    // Nothing of A is left to take away, and B's lines stay as they are.
    assert_eq!(buffer.text(), "fn main() {\n    rewritten();\n}\n");
    assert_eq!(report.kept, [a]);
    assert!(report.undone.is_empty() && report.cascaded.is_empty());
    assert_eq!(report.id, None);
    assert!(!buffer.is_undone(a) && !buffer.is_undone(b));
    assert_eq!(buffer.operations().len(), 2, "nothing logged");
}

#[test]
fn k5_keep_later_takes_what_is_left_of_a_partly_rewritten_hunk() {
    let (mut buffer, a) = agent_hunk();
    // B rewrites only A's second line.
    let b = replace(
        &mut buffer,
        AGENT_B,
        "    second();\n",
        "    rewritten();\n",
    );
    assert_eq!(
        buffer.text(),
        "fn main() {\n    first();\n    rewritten();\n}\n"
    );
    assert_eq!(
        buffer.undo_ops(USER, &[a], RejectMode::Refuse),
        Err(UndoError::Conflict(UndoConflict {
            dependants: vec![(b, AGENT_B)]
        }))
    );

    let report = buffer.undo_ops(USER, &[a], RejectMode::KeepLater).unwrap();
    // A's remaining line goes, the line A replaced is back, B's line is untouched.
    assert_eq!(
        buffer.text(),
        "fn main() {\n    old();\n    rewritten();\n}\n"
    );
    assert_eq!(report.undone, [a]);
    assert!(report.kept.is_empty() && report.cascaded.is_empty());
    assert!(buffer.is_undone(a) && !buffer.is_undone(b));
    // Rejecting B afterwards does not bring A's line back: A is rejected.
    buffer.undo_ops(USER, &[b], RejectMode::Refuse).unwrap();
    assert_eq!(buffer.text(), BASE);
    assert_replays(&buffer, BASE);
}

/// A dependant by insertion alone: B adds a line in the middle of A's text without deleting any.
#[test]
fn text_put_inside_an_agents_text_depends_on_it() {
    let (mut buffer, a) = agent_hunk();
    let at = buffer.text().find("    second();").unwrap();
    let b = buffer
        .edit(AGENT_B, [(at..at, "    between();\n")])
        .unwrap()
        .unwrap()
        .id;
    assert_eq!(
        buffer.undo_ops(USER, &[a], RejectMode::Refuse),
        Err(UndoError::Conflict(UndoConflict {
            dependants: vec![(b, AGENT_B)]
        }))
    );
    // Asking for both at once is no conflict.
    let report = buffer.undo_ops(USER, &[a, b], RejectMode::Refuse).unwrap();
    assert_eq!(report.undone, [a, b]);
    assert_eq!(buffer.text(), BASE);

    // Text right after the end of A's text is not inside it.
    let (mut buffer, a) = agent_hunk();
    let at = buffer.text().find('}').unwrap();
    buffer
        .edit(AGENT_B, [(at..at, "    after();\n")])
        .unwrap()
        .unwrap();
    buffer.undo_ops(USER, &[a], RejectMode::Refuse).unwrap();
    assert_eq!(buffer.text(), "fn main() {\n    old();\n    after();\n}\n");
}

/// Cascade follows the chain: C stands on B, B stands on A.
#[test]
fn cascade_is_transitive_and_skips_the_users_edits() {
    let mut buffer = buffer("0\n");
    let a = replace(&mut buffer, AGENT_A, "0\n", "0\naaaa\n");
    let b = replace(&mut buffer, AGENT_B, "aa\n", "bbbb\n");
    let c = replace(&mut buffer, DISK, "bb\n", "cc\n");
    let at = buffer.text().find("bb").unwrap() + 1;
    let u = buffer.edit(USER, [(at..at, "U")]).unwrap().unwrap().id;
    assert_eq!(buffer.text(), "0\naabUbcc\n");

    let report = buffer.undo_ops(USER, &[a], RejectMode::Cascade).unwrap();
    assert_eq!((report.undone, report.cascaded), (vec![a], vec![b, c]));
    assert!(!buffer.is_undone(u));
    // Only the user's "U" is left of everything that was written on top of A.
    assert_eq!(buffer.text(), "0\nU");
    assert_replays(&buffer, "0\n");
}

// ---------------------------------------------------------------------------------------------
// Transactions and the user's undo
// ---------------------------------------------------------------------------------------------

#[test]
fn a_transaction_groups_edits_and_is_named_by_its_first_operation() {
    let mut buffer = buffer("abc");
    assert!(!buffer.in_transaction());
    let id = buffer
        .start_transaction(AGENT_A, Cause::AgentToolCall)
        .unwrap();
    assert!(buffer.in_transaction());
    // Nested calls join the transaction.
    assert_eq!(
        buffer
            .start_transaction(AGENT_A, Cause::Command("inner"))
            .unwrap(),
        id
    );
    let first = buffer.edit(AGENT_A, [(0..0, "1")]).unwrap().unwrap().id;
    assert_eq!(
        buffer.end_transaction(),
        None,
        "the outer level is still open"
    );
    let second = buffer.edit(AGENT_A, [(4..4, "2")]).unwrap().unwrap().id;
    assert_eq!(buffer.transaction(id), None, "not finished yet");
    assert_eq!(buffer.transaction_of(first), Some(id));
    assert_eq!(buffer.end_transaction(), Some(id));
    assert_eq!(buffer.end_transaction(), None, "nothing is open");

    assert_eq!(id, TransactionId(first));
    let info = buffer.transaction(id).unwrap();
    assert_eq!(
        (info.author, info.cause, info.ops.as_slice()),
        (AGENT_A, Cause::AgentToolCall, [first, second].as_slice())
    );
    assert_eq!(buffer.transaction_of(second), Some(id));
    assert_eq!(buffer.author_of(second), Some(AGENT_A));

    // Rejecting the transaction undoes both edits in one logged operation.
    assert_eq!(buffer.text(), "1abc2");
    let report = buffer
        .undo_transaction(USER, id, RejectMode::Refuse)
        .unwrap();
    assert_eq!(report.undone, [first, second]);
    assert_eq!(report.patch.edits().len(), 2);
    assert_eq!(buffer.text(), "abc");

    // A transaction without an edit is dropped, and its id goes to the next operation.
    let empty = buffer.start_transaction(USER, Cause::Typing).unwrap();
    assert_eq!(buffer.edit(USER, [(1..1, "")]).unwrap(), None);
    assert_eq!(buffer.end_transaction(), None);
    assert_eq!(buffer.transaction(empty), None);
    let lone = buffer.edit(USER, [(0..0, "x")]).unwrap().unwrap().id;
    assert_eq!(TransactionId(lone), empty);
    // An edit outside a transaction is a transaction of its own.
    assert_eq!(buffer.transaction(empty).unwrap().ops, [lone]);
    assert_eq!(
        buffer.undo_transaction(USER, TransactionId(OpId::BASE), RejectMode::Refuse),
        Err(UndoError::UnknownTransaction(TransactionId(OpId::BASE)))
    );
    assert_replays(&buffer, "abc");
}

/// ED-S4-07 leans on this: one `edit` call with 100 ranges is one operation and one undo step.
#[test]
fn a_keystroke_with_100_cursors_is_one_undo_step() {
    let line = "let x = 1;\n";
    let mut buffer = buffer(&line.repeat(100));
    let before = buffer.text();
    let cursors: Vec<(Range<usize>, &str)> = (0..100)
        .map(|row| {
            let at = row * line.len() + 4;
            (at..at, "_")
        })
        .collect();
    let applied = buffer.edit(USER, cursors).unwrap().unwrap();
    assert_eq!(buffer.operations().len(), 1);
    assert_eq!(buffer.text(), "let _x = 1;\n".repeat(100));

    let (transaction, patch) = buffer.undo().unwrap();
    assert_eq!(transaction, TransactionId(applied.id));
    assert_eq!(patch.edits().len(), 100);
    assert_eq!(buffer.text(), before);
    assert_eq!(buffer.undo(), None);
    buffer.redo().unwrap();
    assert_eq!(buffer.text(), "let _x = 1;\n".repeat(100));
    buffer.check_invariants();
}

/// K14: Cmd-Z after an agent edit undoes only the user's last transaction.
#[test]
fn k14_the_users_undo_never_touches_an_agents_edit() {
    let mut buffer = buffer("one two three");
    let typed = replace(&mut buffer, USER, "one", "ONE");
    let agent = replace(&mut buffer, AGENT_A, "three", "3");
    assert_eq!(buffer.text(), "ONE two 3");

    let (transaction, patch) = buffer.undo().unwrap();
    assert_eq!(transaction, TransactionId(typed));
    assert_eq!(buffer.text(), "one two 3");
    assert_eq!(patch.edits().len(), 1);
    assert!(!buffer.is_undone(agent));
    assert_eq!(
        buffer.undo(),
        None,
        "the agent's edit is not on the user's stack"
    );
    assert_eq!(buffer.text(), "one two 3");

    assert_eq!(buffer.redo().unwrap().0, TransactionId(typed));
    assert_eq!(buffer.text(), "ONE two 3");
    assert_eq!(buffer.redo(), None);

    // A new edit by the user ends the chance to redo.
    buffer.undo().unwrap();
    replace(&mut buffer, USER, "two", "2");
    assert_eq!(buffer.redo(), None);
    assert_eq!(buffer.text(), "one 2 3");
    assert_replays(&buffer, "one two three");
}

/// K15: Cmd-Z of text an agent later edited inside goes ahead; the agent's text stays where its
/// place is.
#[test]
fn k15_the_users_undo_goes_ahead_under_an_agents_edit() {
    let mut buffer = buffer("()");
    let typed = buffer
        .edit(USER, [(1..1, "user text")])
        .unwrap()
        .unwrap()
        .id;
    let agent = replace(&mut buffer, AGENT_A, "user text", "user AGENT text");
    assert_eq!(buffer.text(), "(user AGENT text)");
    assert_eq!(buffer.undo().unwrap().0, TransactionId(typed));
    assert_eq!(
        buffer.text(),
        "(user AGENT text)",
        "the agent replaced all of it"
    );
    assert!(buffer.is_undone(typed) && !buffer.is_undone(agent));

    let mut buffer = buffer_with(1, 0, "()");
    buffer.edit(USER, [(1..1, "user text")]).unwrap().unwrap();
    replace(&mut buffer, AGENT_A, "user text", "user AGENT text");
    // The newest user transaction first: a second user edit, then the first one.
    let second = buffer.edit(USER, [(0..0, "#")]).unwrap().unwrap().id;
    assert_eq!(buffer.undo().unwrap().0, TransactionId(second));
    buffer.undo().unwrap();
    assert_eq!(buffer.text(), "(user AGENT text)");

    // The agent inserts inside the user's text without replacing it.
    let mut buffer = buffer_with(1, 0, "()");
    buffer.edit(USER, [(1..1, "user text")]).unwrap().unwrap();
    buffer.edit(AGENT_A, [(5..5, " AGENT")]).unwrap().unwrap();
    assert_eq!(buffer.text(), "(user AGENT text)");
    buffer.undo().unwrap();
    assert_eq!(buffer.text(), "( AGENT)");
    buffer.redo().unwrap();
    assert_eq!(buffer.text(), "(user AGENT text)");
    buffer.check_invariants();
}

#[test]
fn an_undo_by_review_and_the_users_own_undo_do_not_fight() {
    let mut buffer = buffer("");
    let first = buffer.edit(USER, [(0..0, "a")]).unwrap().unwrap().id;
    let second = buffer.edit(USER, [(1..1, "b")]).unwrap().unwrap().id;
    // Something else switches the newest user edit off (a review of the user's own change).
    buffer
        .undo_ops(USER, &[second], RejectMode::Refuse)
        .unwrap();
    assert_eq!(buffer.text(), "a");
    // Cmd-Z skips it, since there is nothing left of it to undo, and takes the one before.
    assert_eq!(buffer.undo().unwrap().0, TransactionId(first));
    assert_eq!(buffer.text(), "");
    assert_eq!(buffer.undo(), None);
    assert_eq!(buffer.redo().unwrap().0, TransactionId(first));
    assert_eq!(buffer.text(), "a");
    assert_eq!(buffer.redo(), None);
}

#[test]
fn undo_arguments_are_checked_and_repeats_are_no_ops() {
    let mut buffer = buffer("abc");
    let op = buffer.edit(AGENT_A, [(1..2, "X")]).unwrap().unwrap().id;
    let unknown = OpId {
        lamport: 77,
        replica: ReplicaId(0),
    };
    for bad in [OpId::BASE, unknown] {
        assert_eq!(
            buffer.undo_ops(USER, &[op, bad], RejectMode::Cascade),
            Err(UndoError::UnknownOperation(bad))
        );
        assert_eq!(
            buffer.redo_ops(USER, &[bad]),
            Err(UndoError::UnknownOperation(bad))
        );
    }
    assert_eq!(buffer.text(), "aXc");

    let undo = buffer
        .undo_ops(USER, &[op, op], RejectMode::Refuse)
        .unwrap();
    assert_eq!(undo.undone, [op]);
    let undo_id = undo.id.unwrap();
    // The undo operation is not an edit and cannot be named as one.
    assert_eq!(
        buffer.undo_ops(USER, &[undo_id], RejectMode::Refuse),
        Err(UndoError::UnknownOperation(undo_id))
    );
    // Undoing what is undone and redoing what is in force change nothing and log nothing.
    let log = buffer.operations().len();
    let again = buffer.undo_ops(USER, &[op], RejectMode::Refuse).unwrap();
    assert_eq!((again.id, again.undone.len()), (None, 0));
    buffer.redo_ops(USER, &[op]).unwrap();
    assert_eq!(buffer.redo_ops(USER, &[op]).unwrap().id, None);
    assert_eq!(buffer.operations().len(), log + 1);
    assert_eq!((buffer.undo_count(op), buffer.is_undone(op)), (2, false));

    // While a transaction is open, undo and redo wait.
    buffer
        .start_transaction(AGENT_A, Cause::AgentToolCall)
        .unwrap();
    assert_eq!(
        buffer.undo_ops(USER, &[op], RejectMode::Refuse),
        Err(UndoError::TransactionOpen)
    );
    assert_eq!(
        buffer.redo_ops(USER, &[op]),
        Err(UndoError::TransactionOpen)
    );
    buffer.end_transaction();
}

#[test]
fn an_edit_by_someone_else_inside_a_transaction_is_refused() {
    let mut buffer = buffer("abc");
    let tx = buffer
        .start_transaction(AGENT_A, Cause::AgentToolCall)
        .unwrap();
    let refused = Err(crate::EditError::AnotherAuthorsTransaction {
        open: AGENT_A,
        author: USER,
    });
    assert_eq!(buffer.edit(USER, [(0..0, "x")]), refused);
    assert_eq!(
        buffer.start_transaction(USER, Cause::Typing),
        refused.map(|_| tx)
    );
    // The user's undo and redo wait for the transaction, without a change.
    assert_eq!(buffer.undo(), None);
    assert_eq!(buffer.redo(), None);
    assert_eq!(buffer.text(), "abc");
    assert!(buffer.operations().is_empty());
    // The agent's own transaction goes on.
    assert_eq!(
        buffer.start_transaction(AGENT_A, Cause::AgentToolCall),
        Ok(tx)
    );
    buffer.edit(AGENT_A, [(0..0, "x")]).unwrap().unwrap();
    buffer.end_transaction();
    buffer.end_transaction();
    assert_eq!(buffer.text(), "xabc");
}

#[test]
fn an_undo_by_an_unknown_author_is_refused() {
    let (mut buffer, hunk) = agent_hunk();
    let text = buffer.text();
    let stranger = AuthorId(900);
    assert_eq!(
        buffer.undo_ops(stranger, &[hunk], RejectMode::Refuse),
        Err(UndoError::UnknownAuthor(stranger))
    );
    assert_eq!(
        buffer.redo_ops(stranger, &[hunk]),
        Err(UndoError::UnknownAuthor(stranger))
    );
    assert_eq!(buffer.text(), text);
}

#[test]
fn a_snapshot_keeps_its_own_undo_state() {
    let (mut buffer, hunk) = agent_hunk();
    let before = buffer.snapshot();
    buffer.undo_ops(USER, &[hunk], RejectMode::Refuse).unwrap();
    let after = buffer.snapshot();
    buffer.redo_ops(USER, &[hunk]).unwrap();
    assert!(!before.is_undone(hunk) && after.is_undone(hunk) && !buffer.is_undone(hunk));
    assert_eq!(before.text(), buffer.text());
    assert_eq!(after.text(), BASE);
    before.check_invariants();
    after.check_invariants();
}

/// Text hidden by an undo behaves like deleted text for anchors: an anchor on it stays at its
/// place and is back on its character when the text returns.
#[test]
fn anchors_on_rejected_text_keep_their_place() {
    let (mut buffer, hunk) = agent_hunk();
    let at = buffer.text().find("second").unwrap();
    let anchor = buffer.anchor_after(at);
    buffer.undo_ops(USER, &[hunk], RejectMode::Refuse).unwrap();
    assert_eq!(buffer.resolve(&anchor), BASE.find('}').unwrap());
    buffer.redo_ops(USER, &[hunk]).unwrap();
    assert_eq!(buffer.resolve(&anchor), at);
}

/// A rejected hunk larger than the copy limit moves between the ropes as slices.
#[test]
fn large_text_moves_in_and_out_whole() {
    let big = "0123456789abcdef\n".repeat(400);
    let mut buffer = buffer("<>");
    let op = buffer
        .edit(AGENT_A, [(1..1, big.as_str())])
        .unwrap()
        .unwrap()
        .id;
    buffer.undo_ops(USER, &[op], RejectMode::Refuse).unwrap();
    assert_eq!(buffer.text(), "<>");
    assert_eq!(buffer.deleted_rope().to_string(), big);
    buffer.check_invariants();
    buffer.redo_ops(USER, &[op]).unwrap();
    assert_eq!(buffer.text(), format!("<{big}>"));
    assert!(buffer.deleted_rope().is_empty());
    buffer.check_invariants();
}

// ---------------------------------------------------------------------------------------------
// `apply` and logs that are wrong on purpose
// ---------------------------------------------------------------------------------------------

fn edit_op(buffer: &Buffer, lamport: u32, ranges: &[(usize, usize)], texts: &[&str]) -> Operation {
    Operation::Edit {
        id: OpId {
            lamport,
            replica: ReplicaId(3),
        },
        author: AGENT_A,
        version: buffer.version(),
        ranges: ranges
            .iter()
            .map(|&(start, end)| FullOffset(start)..FullOffset(end))
            .collect(),
        new_text: texts.iter().map(|&text| text.into()).collect(),
    }
}

fn undo_op(buffer: &Buffer, counts: &[(OpId, u32)]) -> Operation {
    Operation::Undo {
        id: OpId {
            lamport: buffer.version().last_op().lamport + 1,
            replica: ReplicaId(3),
        },
        author: USER,
        version: buffer.version(),
        counts: counts.to_vec(),
    }
}

/// Carried over from the review of ED-S4-04: a range that ends inside a character used to panic
/// in the rope.
#[test]
fn apply_refuses_a_range_inside_a_character() {
    let mut buffer = buffer("aé€b");
    let next = buffer.version().last_op().lamport + 1;
    for (range, at) in [((2, 3), 2), ((1, 2), 2), ((0, 5), 5), ((4, 4), 4)] {
        assert_eq!(
            buffer.apply(&edit_op(&buffer, next, &[range], &["x"])),
            Err(ApplyError::NotCharBoundary {
                offset: FullOffset(at)
            }),
            "{range:?}"
        );
    }
    // The same inside deleted text: full offsets count tombstones.
    buffer.edit(USER, [(1..6, "")]).unwrap().unwrap();
    assert_eq!((buffer.text().as_str(), buffer.full_len()), ("ab", 7));
    let next = buffer.version().last_op().lamport + 1;
    assert_eq!(
        buffer.apply(&edit_op(&buffer, next, &[(0, 2)], &["x"])),
        Err(ApplyError::NotCharBoundary {
            offset: FullOffset(2)
        })
    );
    buffer.check_invariants();
    assert_eq!(buffer.text(), "ab");
    // A range on boundaries still applies.
    buffer
        .apply(&edit_op(&buffer, next, &[(0, 3)], &["x"]))
        .unwrap();
    assert_eq!(buffer.text(), "xb");
    buffer.check_invariants();
}

/// Carried over: an operation with `lamport = u32::MAX` used to be accepted, after which every
/// local edit panicked with "Lamport clock overflow".
#[test]
fn apply_refuses_an_id_that_skips_ahead() {
    let mut buffer = buffer("abc");
    let next = buffer.version().last_op().lamport + 1;
    for lamport in [u32::MAX, u32::MAX - 1, u32::MAX - 2, next + 1, next + 1000] {
        let operation = edit_op(&buffer, lamport, &[(0, 1)], &["x"]);
        assert_eq!(
            buffer.apply(&operation),
            Err(ApplyError::IdGap {
                id: operation.id(),
                expected: next
            })
        );
    }
    for lamport in [0, 1] {
        let operation = edit_op(&buffer, lamport, &[(0, 1)], &["x"]);
        assert_eq!(
            buffer.apply(&operation),
            Err(ApplyError::StaleId { id: operation.id() })
        );
    }
    // The clock is where it was: local edits go on.
    assert_eq!(buffer.clock().now(), next - 1);
    assert_eq!(
        buffer
            .edit(USER, [(0..0, "x")])
            .unwrap()
            .unwrap()
            .id
            .lamport,
        next
    );
    buffer
        .apply(&edit_op(&buffer, next + 1, &[(0, 1)], &["y"]))
        .unwrap();
    assert_eq!(buffer.text(), "yabc");
}

/// Carried over: an edit with no text whose ranges cover only deleted text used to be accepted
/// and move the version on, although it changes nothing.
#[test]
fn apply_refuses_an_edit_that_only_covers_deleted_text() {
    let mut buffer = buffer("abcdef");
    buffer.edit(USER, [(1..5, "")]).unwrap().unwrap();
    assert_eq!((buffer.text().as_str(), buffer.full_len()), ("af", 6));
    let (version, next) = (buffer.version(), buffer.version().last_op().lamport + 1);
    for ranges in [
        vec![(1, 5)],
        vec![(2, 3)],
        vec![(1, 2), (4, 5)],
        vec![(1, 1), (6, 6)],
    ] {
        let texts = vec![""; ranges.len()];
        assert_eq!(
            buffer.apply(&edit_op(&buffer, next, &ranges, &texts)),
            Err(ApplyError::Empty),
            "{ranges:?}"
        );
    }
    assert_eq!(buffer.version(), version);
    assert_eq!(buffer.operations().len(), 1);
    // With one visible byte in a range, or any new text, it is a real edit.
    buffer
        .apply(&edit_op(&buffer, next, &[(0, 3)], &[""]))
        .unwrap();
    assert_eq!(buffer.text(), "f");
    buffer
        .apply(&edit_op(&buffer, next + 1, &[(2, 4)], &["x"]))
        .unwrap();
    assert_eq!(buffer.text(), "xf");
    buffer.check_invariants();
}

#[test]
fn apply_refuses_an_undo_that_does_not_fit() {
    let mut buffer = buffer("abc");
    let first = buffer.edit(AGENT_A, [(0..1, "X")]).unwrap().unwrap().id;
    let second = buffer.edit(AGENT_B, [(2..3, "Y")]).unwrap().unwrap().id;
    let unknown = OpId {
        lamport: 40,
        replica: ReplicaId(0),
    };
    assert_eq!(buffer.apply(&undo_op(&buffer, &[])), Err(ApplyError::Empty));
    for (counts, target) in [
        // Not an edit of this buffer.
        (vec![(unknown, 1)], unknown),
        (vec![(OpId::BASE, 1)], OpId::BASE),
        // Twice, or out of order.
        (vec![(first, 1), (first, 2)], first),
        (vec![(second, 1), (first, 1)], first),
        // Not the current count plus one.
        (vec![(first, 0)], first),
        (vec![(first, 2)], first),
        (vec![(first, 1), (second, u32::MAX)], second),
    ] {
        assert_eq!(
            buffer.apply(&undo_op(&buffer, &counts)),
            Err(ApplyError::BadUndo { target }),
            "{counts:?}"
        );
    }
    assert_eq!(buffer.text(), "XbY");
    assert_eq!(buffer.operations().len(), 2);

    let applied = buffer
        .apply(&undo_op(&buffer, &[(first, 1), (second, 1)]))
        .unwrap();
    assert_eq!(buffer.text(), "abc");
    assert_eq!(applied.patch.edits().len(), 2);
    // The undo itself cannot be undone as if it were an edit.
    assert_eq!(
        buffer.apply(&undo_op(&buffer, &[(applied.id, 1)])),
        Err(ApplyError::BadUndo { target: applied.id })
    );
    // While a transaction is open the log waits.
    buffer.start_transaction(USER, Cause::Typing).unwrap();
    assert_eq!(
        buffer.apply(&undo_op(&buffer, &[(first, 2)])),
        Err(ApplyError::TransactionOpen)
    );
    buffer.end_transaction();
    buffer.apply(&undo_op(&buffer, &[(first, 2)])).unwrap();
    assert_eq!(buffer.text(), "Xbc");
    buffer.check_invariants();
}

/// An anchor has no buffer identity. What is checked is only that the buffer has text for it.
#[test]
fn try_resolve_is_the_safe_way_for_anchors_from_outside() {
    let mut one = buffer("abc");
    one.edit(USER, [(1..1, "XYZ")]).unwrap().unwrap();
    let inside = one.anchor_before(3);
    let other = buffer("abc");
    // No such insertion in the other buffer.
    assert_eq!(other.try_resolve(&inside), None);

    // Past the end of the base text: `None`, where `resolve` and `resolve_many` give 0.
    let long = buffer("abcdefgh");
    let far = long.anchor_before(7);
    assert_eq!(other.try_resolve(&far), None);
    assert_eq!(other.resolve(&far), 0);
    assert_eq!(other.resolve_many([&far]), vec![0]);

    // The documented limit: an anchor that fits by accident resolves, to a meaningless place.
    let near = long.anchor_before(2);
    assert_eq!(other.try_resolve(&near), Some(2));
}

// ---------------------------------------------------------------------------------------------
// The model
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ModelChar {
    ch: char,
    /// The edit that inserted it, the range of that edit it came with, and its byte offset in the
    /// edit's joined text.
    op: OpId,
    chunk: u32,
    offset_in_op: u32,
    /// The edits that deleted it, in order.
    deleters: Vec<OpId>,
}

#[derive(Clone, Debug, Default)]
struct Model {
    /// Every char ever inserted, in document order.
    chars: Vec<ModelChar>,
    counts: HashMap<OpId, u32>,
    /// The author of each edit, in the order the edits were made.
    edits: BTreeMap<OpId, AuthorId>,
}

impl Model {
    fn new(base: &str) -> Self {
        Model {
            chars: Self::make_chars(OpId::BASE, 0, 0, base),
            ..Model::default()
        }
    }

    fn make_chars(op: OpId, chunk: u32, start: u32, text: &str) -> Vec<ModelChar> {
        text.char_indices()
            .map(|(i, ch)| ModelChar {
                ch,
                op,
                chunk,
                offset_in_op: start + i as u32,
                deleters: Vec::new(),
            })
            .collect()
    }

    fn undone(&self, op: OpId) -> bool {
        self.counts.get(&op).copied().unwrap_or(0) % 2 == 1
    }

    /// The rule under test, said once more in the model's own words.
    fn visible(&self, c: &ModelChar) -> bool {
        !self.undone(c.op) && c.deleters.iter().all(|d| self.undone(*d))
    }

    fn text(&self) -> String {
        self.chars
            .iter()
            .filter(|c| self.visible(c))
            .map(|c| c.ch)
            .collect()
    }

    fn full_text(&self) -> String {
        self.chars.iter().map(|c| c.ch).collect()
    }

    fn boundaries(&self) -> Vec<usize> {
        let mut offsets = vec![0];
        let mut offset = 0;
        for c in self.chars.iter().filter(|c| self.visible(c)) {
            offset += c.ch.len_utf8();
            offsets.push(offset);
        }
        offsets
    }

    /// One edit: sorted, disjoint byte ranges of the visible text. New text goes right after the
    /// last visible char before the end of its range.
    fn edit(&mut self, op: OpId, author: AuthorId, edits: &[(Range<usize>, String)]) {
        let mut starts = Vec::new();
        let mut total = 0u32;
        for (_, text) in edits {
            starts.push(total);
            total += text.len() as u32;
        }
        for (chunk, ((range, text), start)) in edits.iter().zip(starts).enumerate().rev() {
            let mut offset = 0;
            let mut insert_at = 0;
            for i in 0..self.chars.len() {
                if offset >= range.end {
                    break;
                }
                if !self.visible(&self.chars[i]) {
                    continue;
                }
                insert_at = i + 1;
                if offset >= range.start {
                    self.chars[i].deleters.push(op);
                }
                offset += self.chars[i].ch.len_utf8();
            }
            let new = Self::make_chars(op, chunk as u32, start, text);
            self.chars.splice(insert_at..insert_at, new);
        }
        self.edits.insert(op, author);
    }

    fn flip(&mut self, ops: &BTreeSet<OpId>) {
        for op in ops {
            *self.counts.entry(*op).or_default() += 1;
        }
    }

    /// The edits in force that stand on `op`, and how many of `op`'s own chars are visible.
    fn standing(&self, op: OpId) -> (BTreeSet<OpId>, usize) {
        let mut dependants = BTreeSet::new();
        let mut spans: BTreeMap<u32, (usize, usize)> = BTreeMap::new();
        for (i, c) in self.chars.iter().enumerate() {
            if c.op == op {
                spans.entry(c.chunk).or_insert((i, i)).1 = i;
            }
        }
        for (first, last) in spans.into_values() {
            for c in &self.chars[first..=last] {
                if c.op == op {
                    dependants.extend(c.deleters.iter().filter(|d| !self.undone(**d)));
                } else if !self.undone(c.op) {
                    dependants.insert(c.op);
                }
            }
        }
        let visible = self
            .chars
            .iter()
            .filter(|c| c.op == op && self.visible(c))
            .count();
        (dependants, visible)
    }

    fn blockers(&self, op: OpId, requested: &BTreeSet<OpId>) -> BTreeSet<OpId> {
        self.standing(op)
            .0
            .into_iter()
            .filter(|d| !requested.contains(d) && self.edits[d] != USER)
            .collect()
    }

    /// What `undo_ops(requested, mode)` must do: the edits to flip (requested ones, cascaded
    /// ones) and the ones kept, or the conflict.
    #[allow(clippy::type_complexity)]
    fn plan(
        &self,
        requested: &BTreeSet<OpId>,
        mode: RejectMode,
    ) -> Result<(BTreeSet<OpId>, BTreeSet<OpId>, BTreeSet<OpId>), BTreeSet<OpId>> {
        let mut undone = BTreeSet::new();
        let mut kept = BTreeSet::new();
        let mut blocking = BTreeSet::new();
        for &op in requested {
            if self.undone(op) {
                continue;
            }
            let blockers = self.blockers(op, requested);
            if mode == RejectMode::KeepLater && !blockers.is_empty() && self.standing(op).1 == 0 {
                kept.insert(op);
                continue;
            }
            undone.insert(op);
            blocking.extend(blockers);
        }
        let mut cascaded = BTreeSet::new();
        match mode {
            RejectMode::Refuse if !blocking.is_empty() => return Err(blocking),
            RejectMode::Cascade => {
                let mut queue: Vec<OpId> = blocking.into_iter().collect();
                while let Some(op) = queue.pop() {
                    if undone.contains(&op) || !cascaded.insert(op) {
                        continue;
                    }
                    queue.extend(self.blockers(op, &BTreeSet::new()));
                }
            }
            _ => {}
        }
        Ok((undone, cascaded, kept))
    }
}

fn check(buffer: &Buffer, model: &Model) {
    buffer.check_invariants();
    assert_eq!(buffer.text(), model.text(), "visible text");
    assert_eq!(
        buffer.full_text(),
        model.full_text(),
        "text with tombstones"
    );
    let mut chars = model.chars.iter();
    for fragment in buffer.fragments_for_test() {
        let mut at = fragment.range.start;
        while at < fragment.range.end {
            let c = chars.next().expect("buffer has more text than the model");
            assert_eq!((c.op, c.offset_in_op), (fragment.insertion, at), "{c:?}");
            assert_eq!(model.visible(c), fragment.visible, "visibility of {c:?}");
            assert_eq!(c.deleters, fragment.deleted_by, "deleters of {c:?}");
            at += c.ch.len_utf8() as u32;
        }
    }
    assert!(
        chars.next().is_none(),
        "model has more text than the buffer"
    );
    for (&op, &author) in &model.edits {
        assert_eq!(buffer.is_undone(op), model.undone(op), "{op:?}");
        assert_eq!(buffer.author_of(op), Some(author));
    }
}

// ---------------------------------------------------------------------------------------------
// Random histories with undo
// ---------------------------------------------------------------------------------------------

type RangeSeed = (u32, u8, String);

#[derive(Clone, Debug)]
enum Step {
    /// One edit outside a transaction.
    Edit(u8, Vec<RangeSeed>),
    /// Several edits in one transaction.
    Transaction(u8, Vec<Vec<RangeSeed>>),
    /// Selective undo of some edits (seeds pick them), in a mode.
    UndoOps(Vec<u32>, u8),
    /// Selective undo of every edit of one author.
    UndoAuthor(u8, u8),
    /// Selective undo of the transaction of some edit.
    UndoTransaction(u32, u8),
    RedoOps(Vec<u32>),
    UserUndo,
    UserRedo,
}

fn some_text(chars: std::ops::RangeInclusive<usize>) -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            6 => prop::char::range('a', 'f'),
            1 => Just(' '),
            2 => Just('\n'),
            1 => Just('é'),
            1 => Just('😀'),
        ],
        chars,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

fn range_seeds() -> impl Strategy<Value = Vec<RangeSeed>> {
    let delete = prop_oneof![6 => 0u8..4, 2 => 4u8..12];
    prop::collection::vec((any::<u32>(), delete, some_text(0..=5)), 1..=3)
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        8 => (0u8..4, range_seeds()).prop_map(|(a, r)| Step::Edit(a, r)),
        2 => (0u8..4, prop::collection::vec(range_seeds(), 1..=3))
            .prop_map(|(a, e)| Step::Transaction(a, e)),
        3 => (prop::collection::vec(any::<u32>(), 1..=3), 0u8..3)
            .prop_map(|(p, m)| Step::UndoOps(p, m)),
        1 => (0u8..4, 0u8..3).prop_map(|(a, m)| Step::UndoAuthor(a, m)),
        1 => (any::<u32>(), 0u8..3).prop_map(|(p, m)| Step::UndoTransaction(p, m)),
        3 => prop::collection::vec(any::<u32>(), 1..=3).prop_map(Step::RedoOps),
        2 => Just(Step::UserUndo),
        1 => Just(Step::UserRedo),
    ]
}

fn mode(seed: u8) -> RejectMode {
    [
        RejectMode::Refuse,
        RejectMode::Cascade,
        RejectMode::KeepLater,
    ][seed as usize % 3]
}

struct History {
    buffer: Buffer,
    model: Model,
    /// The user's transactions as the test tracks them. Undo stack: each transaction's edits.
    /// Redo stack: the transaction's edits and the ones its undo switched off.
    user_undo: Vec<Vec<OpId>>,
    user_redo: Vec<(Vec<OpId>, BTreeSet<OpId>)>,
    seen: Seen,
}

/// How often each outcome came up, to show that the random histories reach all of them.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    refused: u32,
    undone: u32,
    cascaded: u32,
    kept: u32,
    redone: u32,
    user_undone: u32,
    user_redone: u32,
}

impl History {
    fn new(base: &str) -> Self {
        let history = History {
            buffer: buffer(base),
            model: Model::new(base),
            user_undo: Vec::new(),
            user_redo: Vec::new(),
            seen: Seen::default(),
        };
        check(&history.buffer, &history.model);
        history
    }

    fn author(seed: u8) -> AuthorId {
        [USER, AGENT_A, AGENT_B, DISK][seed as usize % 4]
    }

    fn ranges(&self, seeds: &[RangeSeed]) -> Vec<(Range<usize>, String)> {
        let bounds = self.model.boundaries();
        let mut ranges: Vec<(usize, usize, &String)> = seeds
            .iter()
            .map(|(seed, delete, text)| (*seed as usize % bounds.len(), *delete as usize, text))
            .collect();
        ranges.sort_by_key(|r| r.0);
        (0..ranges.len())
            .map(|i| {
                let (start, delete, text) = ranges[i];
                let limit = ranges.get(i + 1).map_or(bounds.len() - 1, |next| next.0);
                (
                    bounds[start]..bounds[(start + delete).min(limit)],
                    text.clone(),
                )
            })
            .collect()
    }

    fn edit(&mut self, author: AuthorId, seeds: &[RangeSeed]) -> Option<OpId> {
        let edits = self.ranges(seeds);
        let applied = self
            .buffer
            .edit(author, edits.iter().map(|(r, t)| (r.clone(), t.as_str())))
            .unwrap()?;
        self.model.edit(applied.id, author, &edits);
        Some(applied.id)
    }

    fn user_transaction(&mut self, author: AuthorId, ops: Vec<OpId>) {
        if author == USER && !ops.is_empty() {
            self.user_undo.push(ops);
            self.user_redo.clear();
        }
    }

    fn pick(&self, seeds: &[u32]) -> Vec<OpId> {
        let ops: Vec<OpId> = self.model.edits.keys().copied().collect();
        if ops.is_empty() {
            return Vec::new();
        }
        seeds.iter().map(|s| ops[*s as usize % ops.len()]).collect()
    }

    /// Selective undo, checked against the model's plan and against the acceptance properties.
    fn undo_ops(&mut self, ops: &[OpId], mode: RejectMode) {
        let requested: BTreeSet<OpId> = ops.iter().copied().collect();
        let plan = self.model.plan(&requested, mode);
        let before = self.buffer.fragments_for_test();
        let text_before = self.buffer.text();
        let (version, log) = (self.buffer.version(), self.buffer.operations().len());

        let result = self.buffer.undo_ops(USER, ops, mode);
        let (undone, cascaded, kept) = match plan {
            Err(blocking) => {
                let dependants = blocking
                    .into_iter()
                    .map(|op| (op, self.model.edits[&op]))
                    .collect();
                assert_eq!(
                    result,
                    Err(UndoError::Conflict(UndoConflict { dependants }))
                );
                self.seen.refused += 1;
                // A refusal changes nothing.
                assert_eq!(self.buffer.text(), text_before);
                assert_eq!(
                    (self.buffer.version(), self.buffer.operations().len()),
                    (version, log)
                );
                return;
            }
            Ok(plan) => plan,
        };
        let report = result.expect("the model sees no conflict");
        let set = |ops: &[OpId]| ops.iter().copied().collect::<BTreeSet<OpId>>();
        assert_eq!(set(&report.undone), undone, "undone");
        assert_eq!(set(&report.cascaded), cascaded, "cascaded");
        assert_eq!(set(&report.kept), kept, "kept");
        if mode != RejectMode::Cascade {
            assert!(cascaded.is_empty());
        }
        let flipped: BTreeSet<OpId> = undone.union(&cascaded).copied().collect();
        self.seen.undone += u32::from(!undone.is_empty());
        self.seen.cascaded += u32::from(!cascaded.is_empty());
        self.seen.kept += u32::from(!kept.is_empty());
        assert_eq!(report.id.is_some(), !flipped.is_empty());
        assert_eq!(
            self.buffer.operations().len(),
            log + usize::from(!flipped.is_empty()),
            "one logged operation, or none"
        );
        self.model.flip(&flipped);

        // The acceptance property, read off the buffer's own fragments: undoing these edits
        // changes no text that another edit inserted.
        let after = self.buffer.fragments_for_test();
        assert_selective(&before, &after, &flipped);
        assert_patch(&text_before, &self.buffer.text(), &report.patch);
        check(&self.buffer, &self.model);

        // And undo followed by redo gives the same text, fragment for fragment.
        if !flipped.is_empty() {
            let all: Vec<OpId> = flipped.iter().copied().collect();
            let mut scratch = self.replica();
            let redo = scratch.redo_ops(USER, &all).unwrap();
            assert_eq!(redo.redone, all);
            assert_eq!(scratch.text(), text_before, "undo then redo");
            assert_eq!(scratch.fragments_for_test(), before);
        }
    }

    /// A second buffer with the same history, by replaying the log.
    fn replica(&self) -> Buffer {
        let base: String = self
            .model
            .chars
            .iter()
            .filter(|c| c.op == OpId::BASE)
            .map(|c| c.ch)
            .collect();
        let mut replica = buffer_with(2, 9, &base);
        for operation in self.buffer.operations() {
            replica.apply(operation).expect("the log replays in order");
        }
        assert_eq!(
            replica.fragments_for_test(),
            self.buffer.fragments_for_test()
        );
        assert_eq!(replica.version(), self.buffer.version());
        replica
    }

    fn run(&mut self, step: &Step) {
        match step {
            Step::Edit(author, seeds) => {
                let author = Self::author(*author);
                let ops: Vec<OpId> = self.edit(author, seeds).into_iter().collect();
                self.user_transaction(author, ops);
            }
            Step::Transaction(author, edits) => {
                let author = Self::author(*author);
                let id = self
                    .buffer
                    .start_transaction(author, Cause::Command("test"))
                    .unwrap();
                let ops: Vec<OpId> = edits
                    .iter()
                    .filter_map(|seeds| self.edit(author, seeds))
                    .collect();
                let ended = self.buffer.end_transaction();
                assert_eq!(ended.is_some(), !ops.is_empty());
                if let Some(ended) = ended {
                    assert_eq!((ended, ended), (id, TransactionId(ops[0])));
                    assert_eq!(self.buffer.transaction(id).unwrap().ops, ops);
                }
                self.user_transaction(author, ops);
            }
            Step::UndoOps(picks, m) => {
                let ops = self.pick(picks);
                self.undo_ops(&ops, mode(*m));
            }
            Step::UndoAuthor(author, m) => {
                let author = Self::author(*author);
                let ops: Vec<OpId> = self
                    .model
                    .edits
                    .iter()
                    .filter(|(_, a)| **a == author)
                    .map(|(op, _)| *op)
                    .collect();
                self.undo_ops(&ops, mode(*m));
            }
            Step::UndoTransaction(pick, m) => {
                if let Some(&op) = self.pick(&[*pick]).first() {
                    let id = self.buffer.transaction_of(op).unwrap();
                    let ops = self.buffer.transaction(id).unwrap().ops.clone();
                    assert!(ops.contains(&op));
                    self.undo_ops(&ops, mode(*m));
                }
            }
            Step::RedoOps(picks) => {
                let ops = self.pick(picks);
                let expected: BTreeSet<OpId> = ops
                    .iter()
                    .copied()
                    .filter(|op| self.model.undone(*op))
                    .collect();
                let text_before = self.buffer.text();
                let report = self.buffer.redo_ops(USER, &ops).unwrap();
                assert_eq!(report.redone, expected.iter().copied().collect::<Vec<_>>());
                self.seen.redone += u32::from(!expected.is_empty());
                self.model.flip(&expected);
                assert_patch(&text_before, &self.buffer.text(), &report.patch);
            }
            Step::UserUndo => {
                // The newest user transaction with an edit still in force; only those edits.
                let mut expected = None;
                while let Some(ops) = self.user_undo.pop() {
                    let live: BTreeSet<OpId> = ops
                        .iter()
                        .copied()
                        .filter(|op| !self.model.undone(*op))
                        .collect();
                    if !live.is_empty() {
                        expected = Some((ops, live));
                        break;
                    }
                }
                let text_before = self.buffer.text();
                let got = self.buffer.undo();
                match expected {
                    Some((ops, live)) => {
                        let (id, patch) = got.expect("a user transaction to undo");
                        assert_eq!(id, TransactionId(ops[0]));
                        self.model.flip(&live);
                        assert_patch(&text_before, &self.buffer.text(), &patch);
                        self.user_redo.push((ops, live));
                        self.seen.user_undone += 1;
                    }
                    None => assert_eq!(got, None),
                }
            }
            Step::UserRedo => {
                // The newest undone transaction of which something is still switched off.
                let mut expected = None;
                while let Some((ops, switched_off)) = self.user_redo.pop() {
                    let undone: BTreeSet<OpId> = switched_off
                        .into_iter()
                        .filter(|op| self.model.undone(*op))
                        .collect();
                    let id = TransactionId(ops[0]);
                    self.user_undo.push(ops);
                    if !undone.is_empty() {
                        expected = Some((id, undone));
                        break;
                    }
                }
                let text_before = self.buffer.text();
                let got = self.buffer.redo();
                match expected {
                    Some((id, undone)) => {
                        let (redone, patch) = got.expect("something to redo");
                        assert_eq!(redone, id);
                        self.seen.user_redone += 1;
                        self.model.flip(&undone);
                        assert_patch(&text_before, &self.buffer.text(), &patch);
                    }
                    None => assert_eq!(got, None),
                }
            }
        }
        check(&self.buffer, &self.model);
    }
}

/// The acceptance property of ED-S4-05 on two fragment lists, before and after undoing `flipped`.
///
/// An undo never splits or moves fragments, so the lists line up one to one.
fn assert_selective(before: &[FragmentInfo], after: &[FragmentInfo], flipped: &BTreeSet<OpId>) {
    assert_eq!(before.len(), after.len(), "an undo never splits a fragment");
    for (old, new) in before.iter().zip(after) {
        assert_eq!(
            (old.insertion, &old.range, old.author, &old.deleted_by),
            (new.insertion, &new.range, new.author, &new.deleted_by)
        );
        if flipped.contains(&old.insertion) {
            assert!(!new.visible, "text of an undone edit is hidden: {new:?}");
        } else if old.visible {
            // Text another edit inserted is never taken away by the undo.
            assert!(new.visible, "the undo hid someone else's text: {new:?}");
        } else if new.visible {
            // Text comes back only where one of the undone edits had deleted it.
            assert!(
                old.deleted_by.iter().any(|d| flipped.contains(d)),
                "text came back that the undone edits never deleted: {new:?}"
            );
        }
    }
}

/// A patch turns the old text into the new one: outside its edits the texts are equal, byte for
/// byte, and the edits are in order.
fn assert_patch(old: &str, new: &str, patch: &crate::Patch) {
    let (mut old_at, mut new_at) = (0, 0);
    for edit in patch.edits() {
        assert!(
            edit.old.start >= old_at && edit.new.start >= new_at,
            "{patch:?}"
        );
        assert_eq!(old[old_at..edit.old.start], new[new_at..edit.new.start]);
        assert!(!edit.old.is_empty() || !edit.new.is_empty());
        (old_at, new_at) = (edit.old.end, edit.new.end);
    }
    assert_eq!(old[old_at..], new[new_at..], "{patch:?}");
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(400),
        max_shrink_iters: 20_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Edits by four authors mixed with selective undo in all three modes, redo, transactions and
    /// the user's own undo and redo; the buffer is compared with the model after every step and
    /// the log is replayed at the end.
    #[test]
    fn histories_with_undo_match_the_model(
        base in some_text(0..=16),
        steps in prop::collection::vec(step(), 1..60),
    ) {
        let mut history = History::new(&base);
        for step in &steps {
            history.run(step);
        }
        assert_replays(&history.buffer, &base);
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(400),
        max_shrink_iters: 20_000,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// ED-S4-05, first half, in the acceptance criterion's own words: undoing author A's ops
    /// never changes text inserted by author B.
    ///
    /// After a random history by four authors, every edit of one author is undone at once
    /// (`KeepLater`, so nothing but that author's edits is touched and nothing is refused). The
    /// text of every other author is then read out of the buffer, char by char, and must be what
    /// it was, in the same order; the only chars that may have come back are ones the undone
    /// edits had deleted.
    #[test]
    fn undoing_one_authors_ops_never_changes_text_inserted_by_another(
        base in some_text(0..=24),
        steps in prop::collection::vec((0u8..4, range_seeds()), 1..80),
        victim in 0u8..4,
    ) {
        let mut history = History::new(&base);
        for (author, seeds) in &steps {
            history.edit(History::author(*author), seeds);
        }
        let victim = History::author(victim);
        let ops: Vec<OpId> = history
            .model
            .edits
            .iter()
            .filter(|(_, a)| **a == victim)
            .map(|(op, _)| *op)
            .collect();
        let before = history.buffer.fragments_for_test();
        let spans_before: Vec<_> = history.buffer.spans_in_range(0..history.buffer.len()).collect();
        let text_before = history.buffer.text();
        let others_before: String = spans_before
            .iter()
            .filter(|span| span.author != victim)
            .map(|span| &text_before[span.range.clone()])
            .collect();

        let report = history.buffer.undo_ops(USER, &ops, RejectMode::KeepLater).unwrap();
        prop_assert!(report.cascaded.is_empty());
        let flipped: BTreeSet<OpId> = report.undone.iter().copied().collect();
        // Only the victim's edits were undone.
        prop_assert!(flipped.iter().all(|op| history.model.edits[op] == victim));
        let after = history.buffer.fragments_for_test();
        assert_selective(&before, &after, &flipped);

        // The other authors' visible text: everything that was there is still there, in order.
        // (More of it may be visible now: what the victim had deleted.)
        let text_after = history.buffer.text();
        let others_after: String = history
            .buffer
            .spans_in_range(0..history.buffer.len())
            .filter(|span| span.author != victim)
            .map(|span| text_after[span.range.clone()].to_string())
            .collect();
        prop_assert!(
            is_subsequence(&others_before, &others_after),
            "other authors' text changed: {others_before:?} -> {others_after:?}"
        );
        // Without any deletion by the victim in play, it is exactly the same text.
        let victim_deleted_something = before
            .iter()
            .any(|f| f.deleted_by.iter().any(|d| flipped.contains(d)));
        if !victim_deleted_something {
            prop_assert_eq!(&others_before, &others_after);
        }
        history.buffer.check_invariants();
    }

    /// ED-S4-05, second half: undo then redo returns the same text. For any set of edits, in any
    /// mode: the text, the tombstones and every fragment are back to what they were.
    #[test]
    fn undo_then_redo_returns_the_same_text(
        base in some_text(0..=24),
        steps in prop::collection::vec((0u8..4, range_seeds()), 1..60),
        picks in prop::collection::vec(any::<u32>(), 1..8),
        m in 0u8..3,
    ) {
        let mut history = History::new(&base);
        for (author, seeds) in &steps {
            history.edit(History::author(*author), seeds);
        }
        let ops = history.pick(&picks);
        let text = history.buffer.text();
        let full_text = history.buffer.full_text();
        let fragments = history.buffer.fragments_for_test();

        if let Ok(report) = history.buffer.undo_ops(USER, &ops, mode(m)) {
            let mut flipped = report.undone.clone();
            flipped.extend(&report.cascaded);
            flipped.sort_unstable();
            let redo = history.buffer.redo_ops(USER, &flipped).unwrap();
            prop_assert_eq!(redo.redone, flipped);
        }
        prop_assert_eq!(&history.buffer.text(), &text);
        prop_assert_eq!(history.buffer.full_text(), full_text);
        prop_assert_eq!(&history.buffer.fragments_for_test(), &fragments);
        history.buffer.check_invariants();

        // The same with the user's own undo and redo, as far back as it goes.
        let mut undone = 0;
        while history.buffer.undo().is_some() {
            undone += 1;
        }
        for _ in 0..undone {
            prop_assert!(history.buffer.redo().is_some());
        }
        prop_assert_eq!(history.buffer.redo(), None);
        prop_assert_eq!(&history.buffer.text(), &text);
        prop_assert_eq!(&history.buffer.fragments_for_test(), &fragments);
        assert_replays(&history.buffer, &base);
    }
}

/// The random histories above are only worth something if they reach the hard cases. This runs
/// a fixed set of them and counts: refusals, cascades, edits kept by `KeepLater`, redos, and the
/// user's undo and redo must all come up, and often.
#[test]
fn the_random_histories_reach_every_outcome() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::TestRunner;

    let mut runner = TestRunner::deterministic();
    let strategy = (some_text(0..=16), prop::collection::vec(step(), 1..60));
    let mut total = Seen::default();
    for _ in 0..200 {
        let (base, steps) = strategy.new_tree(&mut runner).unwrap().current();
        let mut history = History::new(&base);
        for step in &steps {
            history.run(step);
        }
        let seen = history.seen;
        total.refused += seen.refused;
        total.undone += seen.undone;
        total.cascaded += seen.cascaded;
        total.kept += seen.kept;
        total.redone += seen.redone;
        total.user_undone += seen.user_undone;
        total.user_redone += seen.user_redone;
    }
    println!("outcomes over 200 histories: {total:?}");
    for (name, count) in [
        ("refused", total.refused),
        ("undone", total.undone),
        ("cascaded", total.cascaded),
        ("kept", total.kept),
        ("redone", total.redone),
        ("user undo", total.user_undone),
        ("user redo", total.user_redone),
    ] {
        assert!(count >= 20, "{name} came up only {count} times");
    }
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut haystack = haystack.chars();
    needle.chars().all(|c| haystack.any(|h| h == c))
}
