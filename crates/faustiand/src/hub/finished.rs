//! The hub closes a finished item's worker chat on its own, as v2's window does
//! (`faustian.projects.closeFinishedChats`, the limit registry's `projects.closeFinishedChats`):
//! the rules are [`crate::projects::close`]'s, the chats and their timers are kept here. A
//! burst of changes to the projects' files is where an item is seen going from working to
//! finished (v2's `noteFinished`), and the end of a turn tries a waiting chat again (v2's
//! `turnEnded`).

use super::{Entry, Hub, places};
use crate::projects::close::{self, CLOSE_AFTER, ChatNow, FINISHED, ItemNow, WORKING};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;

/// What the hub keeps of its items' chats for closing them.
#[derive(Debug, Default)]
pub(super) struct Finished {
    /// Each bound chat's item status as last seen (v2's snapshot before the change).
    was: HashMap<String, String>,
    /// The chats to close once nothing keeps them open, with their timer's number (a later
    /// timer takes the place of the one before, as v2's `closeSoon` does).
    closing: HashMap<String, u64>,
    next: u64,
}

/// What the rules read of a chat of the hub's.
fn chat_now(e: &Entry) -> ChatNow<'_> {
    ChatNow {
        state: e.chat.state.as_str(),
        items: &e.chat.items,
        // A message from another agent says whose it is: not the user's.
        queued: e
            .session
            .queue
            .iter()
            .map(|w| match &w.from {
                Some(f) => Some(f.name.as_str()),
                None => w.label.as_deref(),
            })
            .collect(),
        asking: !e.session.perms.is_empty() || e.chat.asking > 0,
    }
}

impl Hub {
    /// `projects.closeFinishedChats`: on unless the user turned it off (a stored value out of
    /// its range: the default).
    fn close_finished(&self) -> bool {
        crate::limits::close_finished_chats(&*self.limits.lock().unwrap()).unwrap_or(true)
    }

    /// The projects' files changed (v2's `noteFinished`): each chat bound to an item whose item
    /// just went from working to finished, the item's last worker chat and open here, is closed
    /// soon; one whose item is working again is not.
    pub(super) fn note_finished(self: &Arc<Self>) {
        for (chat, item, now, was) in self.seen_now() {
            self.item_went(&chat, &item, &now, &was);
        }
    }

    /// Chat `chat` was just bound to the item `b` keeps: what the files say of its item now is
    /// what it was before its next change, unless it was seen before. v2's window saw the item
    /// start as it was made; the hub's watcher may tell the start only together with the change
    /// after it (a busy machine), and the chat of an item finished so would not be closed.
    pub(super) fn seen_at_bind(&self, chat: &str, b: &crate::projects::start::Bound) {
        let home = places::home();
        let now = tokio::task::block_in_place(|| close::item_now(home.as_deref(), b, chat));
        if let Some(now) = now {
            let mut f = self.finished.lock().unwrap();
            f.was.entry(chat.to_string()).or_insert(now.status);
        }
    }

    /// `projects.closeFinishedChats` is about to change: while it is off, what the projects'
    /// files say now is seen first, under it as it was. v2's window saw each change as it was
    /// made; the hub's watcher may tell it after the switch (a busy machine), and a chat whose
    /// item finished while the setting was off would then be closed as if it had been on. Turned
    /// off, nothing is needed: a chat to close is let go at its time ([`Self::close_if_done`]).
    pub(super) fn before_close_setting(&self) {
        if !self.close_finished() {
            let _ = self.seen_now();
        }
    }

    /// Each bound chat's item as the files say it now, set as what it was last seen as: the
    /// chats seen before, with their item and what it was.
    fn seen_now(&self) -> Vec<(String, String, ItemNow, String)> {
        let bound: Vec<_> = self
            .item_chats
            .lock()
            .unwrap()
            .iter()
            .map(|(c, b)| (c.clone(), b.clone()))
            .collect();
        if bound.is_empty() {
            return Vec::new();
        }
        let home = places::home();
        let seen: Vec<(String, String, Option<ItemNow>)> = tokio::task::block_in_place(|| {
            bound
                .into_iter()
                .map(|(chat, b)| {
                    let now = close::item_now(home.as_deref(), &b, &chat);
                    (chat, b.item().to_string(), now)
                })
                .collect()
        });
        let mut went = Vec::new();
        for (chat, item, now) in seen {
            let Some(now) = now else { continue };
            let was = {
                let mut f = self.finished.lock().unwrap();
                f.was.insert(chat.clone(), now.status.clone())
            };
            // Not seen before: nothing to compare with (v2 has no snapshot before it).
            let Some(was) = was else { continue };
            went.push((chat, item, now, was));
        }
        went
    }

    /// The agent of `chat` changed its item with its reply's `ITEM:` lines, the item `was` so
    /// before: whether it went from working to finished is told here, at the end of the turn,
    /// as v2's window sees each change its agent makes. The files' next burst may hold the
    /// change before it too (a review's comment, and the agent's quick done), and so would not
    /// show it working before.
    pub(super) fn went_by_lines(self: &Arc<Self>, chat: &str, was: &str) {
        let Some(b) = self.item_chats.lock().unwrap().get(chat).cloned() else {
            return;
        };
        let home = places::home();
        let now = tokio::task::block_in_place(|| close::item_now(home.as_deref(), &b, chat));
        let Some(now) = now else { return };
        self.finished
            .lock()
            .unwrap()
            .was
            .insert(chat.to_string(), now.status.clone());
        self.item_went(chat, b.item(), &now, was);
    }

    /// The item of `chat` (its last worker chat, or not) went from `was` to `now`: a chat whose
    /// item finished is closed soon, one whose item is working again is not.
    fn item_went(self: &Arc<Self>, chat: &str, item: &str, now: &ItemNow, was: &str) {
        if !now.last_worker {
            return;
        }
        // Sent back to work (reopened by a review): its chat is working again.
        if WORKING.contains(&now.status.as_str()) {
            self.finished.lock().unwrap().closing.remove(chat);
            return;
        }
        if !FINISHED.contains(&now.status.as_str())
            || !WORKING.contains(&was)
            || !self.close_finished()
        {
            return;
        }
        let open = self.with_chat(chat, |e| !e.chat.closed).unwrap_or(false);
        if !open {
            return;
        }
        (self.say)(
            "projects.finished_chat",
            json!({"chat": chat, "item": item, "status": now.status}),
        );
        self.close_soon(chat);
    }

    /// The hub started again: the item chats it bound before are bound again, as the items'
    /// runtime names them ([`close::bound_chats`]), each open chat of its own with its item's
    /// status as seen now, so the item finishing later closes it. Read off the hub's threads.
    pub fn rebind_item_chats(&self) {
        let folders = self.projects_watch.lock().unwrap().folders.clone();
        let home = places::home();
        for (chat, b, status) in close::bound_chats(home.as_deref(), &folders) {
            let open = self
                .chats
                .lock()
                .unwrap()
                .get(&chat)
                .map(|e| !e.chat.closed);
            if open != Some(true) {
                continue;
            }
            let mut bound = self.item_chats.lock().unwrap();
            if bound.contains_key(&chat) {
                continue;
            }
            bound.insert(chat.clone(), b.clone());
            drop(bound);
            self.set_work_project(&chat, &b);
            self.finished
                .lock()
                .unwrap()
                .was
                .entry(chat)
                .or_insert(status);
        }
    }

    /// A turn of `chat` ended (v2's `turnEnded`): a chat waiting to be closed is tried again.
    pub(super) fn finished_turn(self: &Arc<Self>, chat: &str) {
        if self.finished.lock().unwrap().closing.contains_key(chat) {
            self.close_soon(chat);
        }
    }

    /// v2's `closeSoon`: tried [`CLOSE_AFTER`] from now, in place of a try before it.
    fn close_soon(self: &Arc<Self>, chat: &str) {
        let n = {
            let mut f = self.finished.lock().unwrap();
            f.next += 1;
            let n = f.next;
            f.closing.insert(chat.to_string(), n);
            n
        };
        let me = self.clone();
        let chat = chat.to_string();
        tokio::spawn(async move {
            tokio::time::sleep(CLOSE_AFTER).await;
            me.close_if_done(&chat, n);
        });
    }

    /// v2's `closeIfDone`: the chat is closed, and its row in the item's runtime says so,
    /// unless its item is not finished any more, the setting is off, the chat is gone or
    /// closed, or the user wrote to it (it is let go); or something keeps it open (it waits
    /// for the end of a turn).
    fn close_if_done(self: &Arc<Self>, chat: &str, n: u64) {
        if self.finished.lock().unwrap().closing.get(chat) != Some(&n) {
            return;
        }
        let forget = || {
            self.finished.lock().unwrap().closing.remove(chat);
        };
        let Some(b) = self.item_chats.lock().unwrap().get(chat).cloned() else {
            return forget();
        };
        let home = places::home();
        let now = tokio::task::block_in_place(|| close::item_now(home.as_deref(), &b, chat));
        let Some(now) = now.filter(|n| FINISHED.contains(&n.status.as_str())) else {
            return forget();
        };
        if !self.close_finished() {
            return forget();
        }
        let seen = self
            .with_chat(chat, |e| {
                let c = chat_now(e);
                (
                    e.chat.closed,
                    close::user_wrote(&c),
                    close::keeps_open(&c, &now),
                )
            })
            .filter(|(closed, ..)| !closed);
        let Some((_, wrote, keeps)) = seen else {
            return forget();
        };
        if wrote {
            return forget();
        }
        if !keeps.is_empty() {
            return;
        }
        forget();
        (self.say)(
            "projects.finished_chat_closed",
            json!({"chat": chat, "item": b.item()}),
        );
        if let Err(e) = tokio::task::block_in_place(|| close::closed(home.as_deref(), &b, chat)) {
            (self.say)(
                "projects.closed_chat_unmarked",
                json!({"chat": chat, "error": e.message}),
            );
        }
        let args = json!({"chat": chat});
        if let Err(e) = self.close_chat(args.as_object().expect("an object")) {
            (self.say)(
                "projects.finished_chat_open",
                json!({"chat": chat, "error": e.message}),
            );
        }
    }
}
