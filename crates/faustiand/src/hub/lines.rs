//! The end of an item chat's turn, as v2's window takes it (`turnEnded`): its agent's closing
//! `ITEM:` lines act on its item ([`crate::projects::lines`]), and the chat is told what was
//! not read or was refused; a reviewer's verdict that reopened it sends its comment to the
//! item's agent. An item its lines took from working to done or to review closes
//! its chat ([`super::finished`]).

use super::{Hub, places};
use crate::chats::Notice;
use std::sync::Arc;

impl Hub {
    /// Chat `key`'s turn ended: the lines of its agent's reply, when an item names the chat.
    /// Only a chat the hub bound or a reply with an `ITEM:` line in it is looked at.
    pub(super) fn item_lines(self: &Arc<Self>, key: &str) {
        let Some((turn, reply)) = self.with_chat(key, |e| e.chat.turn_reply()) else {
            return;
        };
        let bound = self.item_chats.lock().unwrap().get(key).cloned();
        if bound.is_none() && !reply.contains("ITEM:") {
            return;
        }
        let mut folders = self.projects_watch.lock().unwrap().folders.clone();
        if let Some(b) = bound {
            folders.push(b.folder().to_string_lossy().into_owned());
        }
        let home = places::home();
        let turn = tokio::task::block_in_place(|| {
            crate::projects::lines::turn_ended(
                home.as_deref(),
                &folders,
                key,
                &turn,
                &reply,
                &self.projects_seq,
            )
        });
        if !turn.said.is_empty() {
            self.with_chat(key, |e| {
                for s in turn.said {
                    e.chat.notice(&Notice::new(s.code, s.args, s.text));
                }
            });
        }
        // A reviewer's verdict reopened the item: its comment goes to the item's agent.
        if let Some((project, item, comment)) = &turn.deliver {
            self.tell_reviewed(project, item, comment, &folders);
        }
        if let Some(was) = turn.was {
            self.went_by_lines(key, &was);
        }
    }
}
