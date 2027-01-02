//! Who made an edit. Every operation and every fragment of text carries an [`AuthorId`].

use std::collections::HashMap;
use std::sync::Arc;

/// A hub chat id.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ChatId(pub Arc<str>);

/// A review change-set id.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ChangeSetId(pub Arc<str>);

/// Who made an edit (plan/04-editor-core-deep.md §2.2). Interned per buffer as [`AuthorId`].
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Author {
    /// The person at the keyboard.
    User,
    /// An agent, through one of its tool calls.
    Agent(AgentRef),
    /// Format, rename, code action.
    Lsp {
        /// The language server's name.
        server: String,
        /// What kind of edit.
        kind: LspEditKind,
    },
    /// A reload from disk that is not tied to a known tool call.
    Disk {
        /// The chat the change is put down to, if any.
        attributed_to: Option<ChatId>,
    },
    /// `faustian` replace/apply, scripts.
    Cli {
        /// The client's name.
        client: String,
    },
    /// Base text materialised by replay (§3.5).
    Replay,
}

/// Which agent made an edit, and through what.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct AgentRef {
    /// The agent's chat.
    pub chat: ChatId,
    /// ACP `toolCallId`; `None` for watcher-only attribution.
    pub tool_call: Option<String>,
    /// The review change set the edit belongs to, if any.
    pub change_set: Option<ChangeSetId>,
    /// Set when the agent runs on another computer.
    pub machine: Option<String>,
}

/// What a language server's edit was.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LspEditKind {
    /// Formatting.
    Format,
    /// A rename.
    Rename,
    /// A code action.
    CodeAction,
    /// An accepted completion.
    Completion,
}

/// An [`Author`] interned in one buffer. Ids are handed out in order of first use, from 0, so two
/// buffers that intern the same authors in the same order agree on the ids.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct AuthorId(pub u16);

/// The per-buffer author table. Snapshots share `list`; it is copied only when a new author
/// appears while a snapshot is alive.
#[derive(Clone, Debug, Default)]
pub(crate) struct Authors {
    list: Arc<Vec<Author>>,
    ids: HashMap<Author, AuthorId>,
}

impl Authors {
    /// The id of `author`, given out now if it is new. `None` when the table is full (65,536
    /// authors) and `author` is not in it.
    pub(crate) fn intern(&mut self, author: Author) -> Option<AuthorId> {
        if let Some(&id) = self.ids.get(&author) {
            return Some(id);
        }
        let id = AuthorId(u16::try_from(self.list.len()).ok()?);
        Arc::make_mut(&mut self.list).push(author.clone());
        self.ids.insert(author, id);
        Some(id)
    }

    pub(crate) fn list(&self) -> &Arc<Vec<Author>> {
        &self.list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interning_is_stable_and_in_order_of_first_use() {
        let agent = Author::Agent(AgentRef {
            chat: ChatId("chat-1".into()),
            tool_call: Some("call-7".into()),
            change_set: None,
            machine: None,
        });
        let mut authors = Authors::default();
        assert_eq!(authors.intern(Author::Replay), Some(AuthorId(0)));
        assert_eq!(authors.intern(agent.clone()), Some(AuthorId(1)));
        assert_eq!(authors.intern(Author::User), Some(AuthorId(2)));
        assert_eq!(authors.intern(agent.clone()), Some(AuthorId(1)));
        assert_eq!(authors.list()[1], agent);
        assert_eq!(authors.list().len(), 3);
    }

    #[test]
    fn a_full_table_takes_no_new_author() {
        let agent = |n: usize| {
            Author::Agent(AgentRef {
                chat: ChatId("chat".into()),
                tool_call: Some(n.to_string()),
                change_set: None,
                machine: None,
            })
        };
        let mut authors = Authors::default();
        for n in 0..=usize::from(u16::MAX) {
            assert!(authors.intern(agent(n)).is_some());
        }
        assert_eq!(authors.list().len(), 65_536);
        assert_eq!(authors.intern(Author::User), None);
        // Known authors still get their ids.
        assert_eq!(authors.intern(agent(7)), Some(AuthorId(7)));
        assert_eq!(authors.list().len(), 65_536);
    }
}
