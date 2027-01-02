//! Transactions, the user's undo stack, and the per-edit records that selective undo needs
//! (ED-S4-05, plan/04-editor-core-deep.md §2.2).
//!
//! A *transaction* groups the edit operations of one action by one author: a keystroke, a paste,
//! one agent write, one reload from disk. It is the unit of the user's Cmd-Z and of rejecting a
//! whole agent change. Transactions are bookkeeping of one [`Buffer`]; they are not in the
//! operation log, so a buffer that replays a log sees every edit as its own transaction.

use std::collections::HashMap;
use std::ops::Range;

use crate::author::{Author, AuthorId};
use crate::buffer::Buffer;
use crate::clock::OpId;
use crate::operation::{EditError, Patch};

/// Names a transaction: the id of its first operation.
///
/// [`Buffer::start_transaction`] hands the id out before that operation exists. If the
/// transaction ends without an edit it is dropped and the id goes to whatever comes next.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct TransactionId(pub OpId);

/// Why a transaction was made (plan/04 §2.2). Carried along for the review store and the UI; the
/// buffer itself treats all causes alike.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    /// The user typed.
    Typing,
    /// The user pasted.
    Paste,
    /// An editor command, by name.
    Command(&'static str),
    /// An agent's tool call wrote the file.
    AgentToolCall,
    /// The file changed on disk and was read again.
    DiskReload,
    /// Operations replayed from a log.
    Replay,
    /// A review decision (reject, un-reject).
    Review,
    /// A language server's edit.
    Lsp,
}

/// One finished transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionInfo {
    /// The transaction's id.
    pub id: TransactionId,
    /// Who made all its edits.
    pub author: AuthorId,
    /// Why it was made.
    pub cause: Cause,
    /// Its edit operations, in the order they were made. Never empty.
    pub ops: Vec<OpId>,
}

/// What the buffer remembers about one `Edit` operation, besides the log entry.
#[derive(Clone, Debug)]
pub(crate) struct EditRecord {
    pub(crate) author: AuthorId,
    pub(crate) transaction: TransactionId,
    /// Where each range's new text ends inside the operation's joined text. The text of one range
    /// went into the document as one run; two ranges' texts are in different places.
    pub(crate) chunk_ends: Vec<u32>,
    /// The text this operation deleted, as bytes of the insertions it belonged to. Fragments are
    /// only ever split, so these ranges name the same text for ever.
    pub(crate) deleted: Vec<(OpId, Range<u32>)>,
}

struct OpenTransaction {
    id: TransactionId,
    author: AuthorId,
    cause: Cause,
    /// How many `start_transaction` calls are waiting for their `end_transaction`.
    depth: u32,
    ops: Vec<OpId>,
}

#[derive(Default)]
pub(crate) struct History {
    pub(crate) edits: HashMap<OpId, EditRecord>,
    transactions: HashMap<TransactionId, TransactionInfo>,
    open: Option<OpenTransaction>,
    /// The user's transactions that Cmd-Z can still undo, oldest first.
    undo_stack: Vec<TransactionId>,
    /// What Cmd-Shift-Z brings back: the transaction and the operations its undo switched off.
    redo_stack: Vec<(TransactionId, Vec<OpId>)>,
}

impl History {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The author every edit must have while a transaction is open.
    pub(crate) fn open_author(&self) -> Option<AuthorId> {
        self.open.as_ref().map(|open| open.author)
    }

    fn finish(&mut self, info: TransactionInfo, by_user: bool) {
        if by_user {
            self.undo_stack.push(info.id);
            // A new edit by the user ends the chance to redo (as in every editor).
            self.redo_stack.clear();
        }
        self.transactions.insert(info.id, info);
    }
}

impl Buffer {
    /// Starts a transaction: every [`Buffer::edit`] until the matching
    /// [`Buffer::end_transaction`] belongs to it and must be by `author`.
    ///
    /// Calls may nest (a command that calls another command); the inner calls join the outer
    /// transaction and return its id, and the transaction ends with the outermost
    /// `end_transaction`. An edit outside any transaction is a transaction of its own.
    ///
    /// Refused, with nothing changed, if `author` is not an author of this buffer
    /// ([`EditError::UnknownAuthor`]) or a transaction by another author is open
    /// ([`EditError::AnotherAuthorsTransaction`]).
    pub fn start_transaction(
        &mut self,
        author: AuthorId,
        cause: Cause,
    ) -> Result<TransactionId, EditError> {
        self.check_author(author)?;
        if let Some(open) = &mut self.history.open {
            open.depth = open.depth.saturating_add(1);
            return Ok(open.id);
        }
        // The id the next local operation will get. Nothing else can take it: while the
        // transaction is open the buffer accepts only this transaction's edits.
        let id = TransactionId(OpId {
            lamport: self.clock.now().saturating_add(1),
            replica: self.clock.replica(),
        });
        self.history.open = Some(OpenTransaction {
            id,
            author,
            cause,
            depth: 1,
            ops: Vec::new(),
        });
        Ok(id)
    }

    /// Ends the transaction (or one level of nesting). `None` while outer levels are still open,
    /// when the transaction made no edit (it is then dropped), and when none was open.
    pub fn end_transaction(&mut self) -> Option<TransactionId> {
        let open = self.history.open.as_mut()?;
        open.depth -= 1;
        if open.depth > 0 {
            return None;
        }
        let open = self.history.open.take()?;
        if open.ops.is_empty() {
            return None;
        }
        debug_assert_eq!(open.ops.first(), Some(&open.id.0));
        let by_user = self.author(open.author) == Some(&Author::User);
        self.history.finish(
            TransactionInfo {
                id: open.id,
                author: open.author,
                cause: open.cause,
                ops: open.ops,
            },
            by_user,
        );
        Some(open.id)
    }

    /// Whether a transaction is open.
    pub fn in_transaction(&self) -> bool {
        self.history.is_open()
    }

    /// The open transaction and its author.
    pub fn open_transaction(&self) -> Option<(TransactionId, AuthorId)> {
        self.history
            .open
            .as_ref()
            .map(|open| (open.id, open.author))
    }

    /// A finished transaction. `None` for an open or unknown one.
    pub fn transaction(&self, id: TransactionId) -> Option<&TransactionInfo> {
        self.history.transactions.get(&id)
    }

    /// The transaction an edit operation belongs to (also while that transaction is still open).
    pub fn transaction_of(&self, op: OpId) -> Option<TransactionId> {
        self.history.edits.get(&op).map(|record| record.transaction)
    }

    /// The author of an edit operation of this buffer; `None` for anything else.
    pub fn author_of(&self, op: OpId) -> Option<AuthorId> {
        self.history.edits.get(&op).map(|record| record.author)
    }

    /// Books a new edit operation: into the open transaction, or as a transaction of its own.
    /// `local` is false for an operation that came from a log ([`Buffer::apply`]).
    pub(crate) fn record_edit(
        &mut self,
        id: OpId,
        author: AuthorId,
        chunk_ends: Vec<u32>,
        deleted: Vec<(OpId, Range<u32>)>,
        local: bool,
    ) {
        let transaction = match &mut self.history.open {
            Some(open) => {
                open.ops.push(id);
                open.id
            }
            None => {
                let transaction = TransactionId(id);
                let by_user = local && self.author(author) == Some(&Author::User);
                self.history.finish(
                    TransactionInfo {
                        id: transaction,
                        author,
                        cause: if local {
                            Cause::Command("edit")
                        } else {
                            Cause::Replay
                        },
                        ops: vec![id],
                    },
                    by_user,
                );
                transaction
            }
        };
        self.history.edits.insert(
            id,
            EditRecord {
                author,
                transaction,
                chunk_ends,
                deleted,
            },
        );
    }

    /// Cmd-Z: undoes the newest transaction of [`Author::User`] that is still in force, and only
    /// that. Agent, disk and LSP transactions are never touched (K14); they are undone through
    /// review ([`Buffer::undo_transaction`], [`Buffer::undo_ops`]).
    ///
    /// The undo goes ahead even if an agent has since edited inside the user's text (K15: the
    /// user asked for it); the agent's text stays where it is.
    ///
    /// `None` when there is nothing to undo, and while a transaction is open (it must end first;
    /// nothing is changed).
    pub fn undo(&mut self) -> Option<(TransactionId, Patch)> {
        if self.in_transaction() {
            return None;
        }
        while let Some(id) = self.history.undo_stack.pop() {
            let Some(info) = self.history.transactions.get(&id) else {
                continue;
            };
            let author = info.author;
            // Operations a review already switched off stay off; only the rest are undone, and
            // only those come back on redo.
            let live: Vec<OpId> = info
                .ops
                .iter()
                .copied()
                .filter(|op| !self.is_undone(*op))
                .collect();
            if live.is_empty() {
                continue;
            }
            let Ok((_, patch)) = self.flip(author, &live) else {
                // Refused (nothing changed); the transaction stays on the stack.
                self.history.undo_stack.push(id);
                return None;
            };
            self.history.redo_stack.push((id, live));
            return Some((id, patch));
        }
        None
    }

    /// Cmd-Shift-Z: brings back what the last [`Buffer::undo`] took away. A new edit by the user
    /// empties the redo list. `None` when there is nothing to redo, and while a transaction is
    /// open (it must end first; nothing is changed).
    pub fn redo(&mut self) -> Option<(TransactionId, Patch)> {
        if self.in_transaction() {
            return None;
        }
        while let Some((id, ops)) = self.history.redo_stack.pop() {
            let Some(author) = self.history.transactions.get(&id).map(|info| info.author) else {
                continue;
            };
            let undone: Vec<OpId> = ops
                .iter()
                .copied()
                .filter(|op| self.is_undone(*op))
                .collect();
            if undone.is_empty() {
                self.history.undo_stack.push(id);
                continue;
            }
            let Ok((_, patch)) = self.flip(author, &undone) else {
                // Refused (nothing changed); the entry stays on the stack.
                self.history.redo_stack.push((id, ops));
                return None;
            };
            self.history.undo_stack.push(id);
            return Some((id, patch));
        }
        None
    }
}
