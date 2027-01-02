//! An agent's work items (`create_items`, `update_items`; dvvkc0), and the user asked past v2's
//! limits (v2's `askMore`, the window's `moreItems`):
//!
//! - `team.createItems {project?, parent?, items, draft?}` (`create_items`) and
//!   `team.updateItems {project?, items}` (`update_items`) are v2's `items.create` and
//!   `items.update` from the calling chat's agent ([`crate::projects::agent`]), as the item its
//!   chat works on and its role let it: a chat no item's runtime names changes none. The
//!   projects looked in are the app's and the chat's item's. A refusal keeps its code (v2's
//!   words: `items_not_allowed {action, item}`, `items_call_limit {count, most}`,
//!   `items_chat_limit {count, most}`, and the app's own, as `item_title_needed`), and
//!   `items_refused` for one with none; nothing is written on a refusal.
//! - A call past a limit (more than 50 items in it, or past 200 made in the chat) puts a card in
//!   the agent's own chat, as v2 did: a permission item (`kind: "permission"`, `code:
//!   "more_items"`, `args: {what: "call" | "chat", count, most, fromName}`, v2's English words
//!   as its `title`) with two options, `allow` (allow_once) and `reject` (reject_once). While it
//!   is open the chat's state is `permission`. The call waits for the answer: allowed, it runs
//!   again from the start past that limit (past the chat's, the chat's count starts again with
//!   it, as v2's did); denied, or with no answer in [`ask::ask_seconds`] (`expired`,
//!   `decidedBy: "timeout"`), it is refused with the limit's code and v2's words. Only the proven
//!   window answers it (`proven_window_only`, plan/19-pencere-kaniti-tr.md §3). The chat closed or
//!   deleted takes the card away (`cancelled`) and refuses the call; one open when the hub
//!   ended is refused when it starts again (`decidedBy: "restart"`).

use super::ask::{self, ask_seconds, settle};
use super::{Answer, Hub};
use crate::chats::Notice;
use crate::projects::agent::{self, Allowed};
use faustian_hub_wire::HubError;
use faustian_proto::ErrorCode;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;

/// A card's code.
pub const CODE: &str = "more_items";

/// The codes an agent's `create_items` or `update_items` is refused with as they are; any other
/// refusal is `items_refused`, in its own words.
const ITEM_CODES: [&str; 9] = [
    "items_not_allowed",
    "items_call_limit",
    "items_chat_limit",
    "items_not_a_list",
    "items_too_deep",
    "item_not_an_object",
    "item_title_needed",
    "item_no_parent",
    "folders_ui_only",
];

/// An open card: the chat it is in (the asking agent's own), its item, and the waiting call.
pub(in crate::hub) struct Card {
    chat: String,
    n: usize,
    tx: oneshot::Sender<bool>,
}

/// A refusal of the projects' as the agent hears it.
fn notice(e: HubError) -> Notice {
    let detail = e.detail.unwrap_or_default();
    let said = detail.get("code").and_then(Value::as_str);
    let code = ITEM_CODES
        .into_iter()
        .find(|c| Some(*c) == said)
        .unwrap_or("items_refused");
    let args = detail.get("args").cloned().unwrap_or_else(|| json!({}));
    Notice::new(code, args, e.message)
}

/// The card's English title, v2's (`mcpMoreItemsCall`, `mcpMoreItemsChat`, `mcpMoreNested`).
fn title(what: &str, name: &str, count: u64) -> String {
    if what == "call" {
        format!("{name} wants to change {count} work items in one go. Allow?")
    } else if what == "nested" {
        format!("{name} was started by another agent and wants to start an agent itself. Allow?")
    } else {
        format!(
            "{name} is about to reach {count} work items created in this chat. Let it create more?"
        )
    }
}

impl Hub {
    /// `team.createItems` or `team.updateItems` (`op`: `items.create`, `items.update`) from the
    /// agent of chat `me`.
    pub(in crate::hub) fn team_items(
        self: &Arc<Self>,
        me: &str,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        self.items_past(me, op, args, Allowed::default())
    }

    /// A planner's `faustian-items` block (`args`, an `items.create`), made as chat `me`'s
    /// agent's own call at the end of its turn, as v2's window makes it: within the same limits,
    /// the user asked past one in the chat's card. What it answered, once it did.
    pub(in crate::hub) async fn plan_items(
        self: Arc<Self>,
        me: String,
        args: Map<String, Value>,
    ) -> Result<Value, Notice> {
        settle(self.team_items(&me, "items.create", &args)).await
    }

    /// The call, past the limits `allowed`; past another, the user is asked first.
    fn items_past(
        self: &Arc<Self>,
        me: &str,
        op: &str,
        args: &Map<String, Value>,
        allowed: Allowed,
    ) -> Result<Answer, Notice> {
        let mut folders = self.projects_watch.lock().unwrap().folders.clone();
        let bound = self.item_chats.lock().unwrap().get(me).cloned();
        if let Some(b) = bound {
            folders.push(b.folder().to_string_lossy().into_owned());
        }
        let home = crate::places::home();
        let r = tokio::task::block_in_place(|| {
            agent::call(
                home.as_deref(),
                &folders,
                me,
                op,
                args,
                &self.item_counts,
                &self.projects_seq,
                allowed,
                self.item_limits(),
            )
        });
        let refusal = match r {
            Ok(v) => return Ok(Answer::Now(v)),
            Err(e) => notice(e),
        };
        let what = match refusal.code {
            "items_call_limit" if !allowed.call => "call",
            "items_chat_limit" if !allowed.chat => "chat",
            _ => return Err(refusal),
        };
        self.ask_more(me, op, args, allowed, what, refusal)
    }

    /// A card in `me` asking whether its agent may go past limit `what` (`refusal` says it); the
    /// call runs again once the user lets it.
    fn ask_more(
        self: &Arc<Self>,
        me: &str,
        op: &str,
        args: &Map<String, Value>,
        allowed: Allowed,
        what: &'static str,
        refusal: Notice,
    ) -> Result<Answer, Notice> {
        let count = refusal.args["count"].as_u64().unwrap_or(0);
        let most = refusal.args["most"].as_u64().unwrap_or(0);
        let Some((rx, id)) = self.open_card(me, what, count, most)? else {
            return Err(refusal);
        };
        (self.say)(
            "items.more_ask",
            json!({"chat": me, "what": what, "count": count}),
        );
        let hub = self.clone();
        let (me, op, args) = (me.to_string(), op.to_string(), args.clone());
        Ok(Answer::Later(Box::pin(async move {
            let allow = hub.card_answer(&id, rx).await;
            (hub.say)(
                "items.more",
                json!({"chat": me, "what": what, "count": count, "allowed": allow}),
            );
            if !allow {
                return Err(refusal);
            }
            let mut past = allowed;
            match what {
                "call" => past.call = true,
                _ => past.chat = true,
            }
            settle(hub.items_past(&me, &op, &args, past)).await
        })))
    }

    /// A card of this kind in `me` (the asking agent's own chat): `what` it is past (`call`,
    /// `chat`, `nested`), `count` and `most`. Its answer's receiver and its item's id; `None`
    /// when the chat is closed.
    pub(in crate::hub) fn open_card(
        &self,
        me: &str,
        what: &'static str,
        count: u64,
        most: u64,
    ) -> Result<Option<(oneshot::Receiver<bool>, String)>, Notice> {
        let mut chats = self.chats.lock().unwrap();
        let e = chats.get_mut(me).ok_or_else(super::team_off)?;
        if e.chat.closed {
            return Ok(None);
        }
        let name = e.chat.nickname.clone();
        let mut item = Map::new();
        item.insert("kind".into(), json!("permission"));
        item.insert("code".into(), json!(CODE));
        item.insert(
            "args".into(),
            json!({"what": what, "count": count, "most": most, "fromName": name}),
        );
        item.insert("title".into(), json!(title(what, &name, count)));
        item.insert(
            "options".into(),
            json!([
                {"id": "allow", "name": "Allow", "kind": "allow_once"},
                {"id": "reject", "name": "Deny", "kind": "reject_once"},
            ]),
        );
        item.insert("state".into(), json!("open"));
        let (n, id) = e.chat.add_item(item);
        e.chat.asking += 1;
        e.chat.set_state("permission");
        let (tx, rx) = oneshot::channel();
        self.reach.lock().unwrap().more.insert(
            id.clone(),
            Card {
                chat: me.to_string(),
                n,
                tx,
            },
        );
        Ok(Some((rx, id)))
    }

    /// The user's answer to card `id` ([`Self::open_card`]): false when denied, when the chat
    /// closed or was deleted, or with no answer in [`ask_seconds`].
    pub(in crate::hub) async fn card_answer(
        &self,
        id: &str,
        mut rx: oneshot::Receiver<bool>,
    ) -> bool {
        match tokio::time::timeout(Duration::from_secs(ask_seconds()), &mut rx).await {
            Ok(Ok(a)) => a,
            // The chat closed or deleted took its card away.
            Ok(Err(_)) => false,
            Err(_) => !self.more_expired(id) && rx.try_recv().unwrap_or(false),
        }
    }

    /// Card `id` waited its time unanswered: refused. False when it was answered meanwhile.
    fn more_expired(&self, id: &str) -> bool {
        let mut chats = self.chats.lock().unwrap();
        let Some(card) = self.reach.lock().unwrap().more.remove(id) else {
            return false;
        };
        if let Some(e) = chats.get_mut(&card.chat) {
            e.chat.update_item(card.n, |it| {
                it.insert("state".into(), json!("expired"));
                it.insert("decision".into(), json!("reject_once"));
                it.insert("decidedBy".into(), json!("timeout"));
            });
            ask::closed_card(e);
        }
        true
    }

    /// Whether `item` is an open card of this kind.
    pub(in crate::hub) fn is_more_card(&self, item: &str) -> bool {
        self.reach.lock().unwrap().more.contains_key(item)
    }

    /// `permission.answer` of card `item` in `e`, asked by the proven window (`answer_permission`).
    pub(in crate::hub) fn answer_more(
        &self,
        e: &mut super::Entry,
        item: &str,
        option: &str,
    ) -> Result<Value, HubError> {
        let mut r = self.reach.lock().unwrap();
        let Some(card) = r.more.get(item).filter(|c| c.chat == e.chat.key) else {
            return Err(HubError::new(
                ErrorCode::NotFound,
                format!(
                    "no open permission question {item:?} in chat {:?}",
                    e.chat.key
                ),
            ));
        };
        let kind = e.chat.items[card.n]["options"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|o| o["id"] == option)
            .and_then(|o| o["kind"].as_str())
            .ok_or_else(|| {
                super::super::bad(format!("question {item:?} has no option {option:?}"))
            })?
            .to_string();
        let card = r.more.remove(item).expect("found above");
        drop(r);
        e.chat.update_item(card.n, |it| {
            it.insert("state".into(), json!("decided"));
            it.insert("chosenId".into(), json!(option));
            it.insert("decision".into(), json!(kind));
            it.insert("decidedBy".into(), json!("you"));
        });
        ask::closed_card(e);
        let _ = card.tx.send(kind != "reject_once");
        Ok(json!({"chat": e.chat.key, "decision": kind, "decidedBy": "you"}))
    }

    /// Chat `key` is closed or deleted: its cards go (`state: "cancelled"`), and the calls
    /// waiting for them are refused at once.
    pub(in crate::hub) fn cancel_more_cards(
        &self,
        chats: &mut std::collections::BTreeMap<String, super::Entry>,
        key: &str,
    ) {
        let gone: Vec<Card> = {
            let mut r = self.reach.lock().unwrap();
            let ids: Vec<String> = r
                .more
                .iter()
                .filter(|(_, c)| c.chat == key)
                .map(|(id, _)| id.clone())
                .collect();
            ids.iter().filter_map(|id| r.more.remove(id)).collect()
        };
        if let Some(e) = chats.get_mut(key) {
            for card in &gone {
                e.chat.update_item(card.n, |it| {
                    it.insert("state".into(), json!("cancelled"));
                });
                ask::closed_card(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::Chat;

    /// A card open when the hub ended is refused when it starts again, as a reach card is; one
    /// answered stays as it was.
    #[test]
    fn a_card_open_when_the_hub_ended_is_refused_when_it_starts_again() {
        let mut chat = Chat::new(
            "w:1".into(),
            "Chat 1".into(),
            "claude".into(),
            "/w".into(),
            0,
        );
        let card = |state: &str| {
            let mut item = Map::new();
            item.insert("kind".into(), json!("permission"));
            item.insert("code".into(), json!(CODE));
            item.insert("state".into(), json!(state));
            item
        };
        let (open, _) = chat.add_item(card("open"));
        let (decided, _) = chat.add_item(card("decided"));
        ask::expire_on_load(&mut chat);
        assert_eq!(
            (
                &chat.items[open]["state"],
                &chat.items[open]["decision"],
                &chat.items[open]["decidedBy"]
            ),
            (&json!("expired"), &json!("reject_once"), &json!("restart"))
        );
        assert_eq!(chat.items[decided]["state"], json!("decided"));
    }
}
