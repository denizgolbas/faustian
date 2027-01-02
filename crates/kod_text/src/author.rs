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
    User,
    Agent(AgentRef),
    /// Format, rename, code action.
    Lsp {
        server: String,
        kind: LspEditKind,
    },
    /// A reload from disk that is not tied to a known tool call.
    Disk {
        attributed_to: Option<ChatId>,
    },
    /// `faustian` replace/apply, scripts.
    Cli {
        client: String,
    },
    /// Base text materialised by replay (§3.5).
    Replay,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct AgentRef {
    pub chat: ChatId,
    /// ACP `toolCallId`; `None` for watcher-only attribution.
    pub tool_call: Option<String>,
    pub change_set: Option<ChangeSetId>,
    /// Set when the agent runs on another computer.
    pub machine: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LspEditKind {
    Format,
    Rename,
    CodeAction,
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
    pub(crate) fn intern(&mut self, author: Author) -> AuthorId {
        if let Some(&id) = self.ids.get(&author) {
            return id;
        }
        let id = AuthorId(u16::try_from(self.list.len()).expect("more than 65,536 authors"));
        Arc::make_mut(&mut self.list).push(author.clone());
        self.ids.insert(author, id);
        id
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
        assert_eq!(authors.intern(Author::Replay), AuthorId(0));
        assert_eq!(authors.intern(agent.clone()), AuthorId(1));
        assert_eq!(authors.intern(Author::User), AuthorId(2));
        assert_eq!(authors.intern(agent.clone()), AuthorId(1));
        assert_eq!(authors.list()[1], agent);
        assert_eq!(authors.list().len(), 3);
    }
}
