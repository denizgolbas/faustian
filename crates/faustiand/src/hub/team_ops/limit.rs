//! An agent changes a limit of the registry (MCP `set_limit`, item 0zx3k0; plan/18 §2):
//!
//! - [`Hub::team_set_limit`] takes `limits.set`'s arguments (`{key, value | values | choice}`)
//!   from the agent of chat `me`, checked as the owner's are (an unknown key: `limit_unknown
//!   {key}`; a value out of its range, or arguments it does not take: `limit_refused {key}`, the
//!   registry's words). A change that leaves the value as it is answers at once and is no line.
//! - A neutral limit (N) changes at once, and so does a protective or security one made tighter
//!   (in every part the way [`registry::LOOSE`] says lets less, [`registry::tighter`]): a line of
//!   the limit history with `who: agent`, `from: mcp`, `approval: none`.
//! - Every change an agent made (one that changed the value) leaves a line in its own chat, a
//!   notice `limit_set_by_agent {key, class, old, new, oldParts, newParts, approval: none |
//!   card}`; a refused one leaves its card as it was decided (`reject_once`, `expired`,
//!   `cancelled`).
//! - A row only the owner loosens ([`registry::Row::agent_tightens_only`]: `git.pushNeedsApproval`,
//!   `docker.destroyNeedsApproval`, "ajan için kapatılamaz") made looser is refused at once, with
//!   no card: `limit_refused {key, reason: "agent_cannot_loosen"}`, nothing written; its chat
//!   gets a line for the user, a notice `limit_refused_for_agent {key, class, old, wanted,
//!   oldParts, wantedParts, reason: agent_cannot_loosen}`.
//! - A protective (K) or security (G) limit made looser (or changed where no way is tighter)
//!   waits for the owner: a card in the agent's own chat,
//!   a permission item (`kind: "permission"`, `code: "set_limit"`, `args: {key, class, old, new,
//!   oldParts, newParts, fromName}`, its `title` the warning line: the class, the key, the value
//!   before and after in their units, and for a security limit that only the owner allows it), with `allow`
//!   (allow_once) and `reject` (reject_once). While it is open the chat's state is `permission`.
//!   Allowed, the change applies as asked, checked again against the values then (a line with
//!   `approval: card`); denied, with no answer in [`ask_seconds`] (`expired`, `decidedBy:
//!   "timeout"`), its chat closed (`cancelled`) or the hub ended meanwhile (`decidedBy:
//!   "restart"`), it is refused (`limit_not_allowed {key}`) and nothing is written. Only the app's
//!   own connection (role `ui`) answers it (`limit_answer_ui_only`).
//!
//! `old` and `new` are the values in the hub's English words ([`crate::limits::shown`]);
//! `oldParts` and `newParts` the same in parts, `[{n?, unit, of?}]`, for the window's own words
//! (closed lists [`crate::limits::PART_UNITS`] and [`crate::limits::PART_OF`],
//! [`crate::limits::shown_parts`]). The registry gives a limit no name of its own yet, so there is
//! no `label`: the window says the key. "The owner wrote it" (plan/18 §4) comes after.

use super::ask::{self, ask_seconds};
use super::{Answer, Hub};
use crate::chats::Notice;
use crate::hub::{LimitBy, limit_args};
use crate::limits::registry::{self, Class};
use faustian_hub_wire::{Conn, HubError};
use faustian_proto::{ErrorCode, Role};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;

/// A card's code.
pub const CODE: &str = "set_limit";

/// An open card: the chat it is in (the asking agent's own), its item, and the waiting call.
pub(in crate::hub) struct Card {
    chat: String,
    n: usize,
    tx: oneshot::Sender<bool>,
}

/// A refusal of the registry's as the agent hears it.
fn notice(key: &str, e: HubError) -> Notice {
    let code = if e.code == ErrorCode::NotFound {
        "limit_unknown"
    } else {
        "limit_refused"
    };
    Notice::new(code, json!({"key": key}), e.message)
}

/// A row an agent may only make tighter ([`registry::Row::agent_tightens_only`]), made looser.
fn cannot_loosen(key: &str) -> Notice {
    Notice::new(
        "limit_refused",
        json!({"key": key, "reason": "agent_cannot_loosen"}),
        format!(
            "An agent cannot loosen {key}: only the user does, in Faustian's settings or its CLI. \
             It is as it was; you may only make it tighter."
        ),
    )
}

/// The line that refusal leaves in the agent's chat, for the user to see: the limit, its value
/// and what the agent wanted (in the hub's words and in parts), and why.
fn refused_line(row: &registry::Row, old: &[i64], wanted: &[i64]) -> Notice {
    let (was, would) = (
        crate::limits::shown(row.key, old),
        crate::limits::shown(row.key, wanted),
    );
    Notice::new(
        "limit_refused_for_agent",
        json!({"key": row.key, "class": row.class.word(), "old": was, "wanted": would,
            "oldParts": crate::limits::shown_parts(row.key, old),
            "wantedParts": crate::limits::shown_parts(row.key, wanted),
            "reason": "agent_cannot_loosen"}),
        format!(
            "This chat's agent wanted to change {} from {was} to {would}: refused, an agent \
             cannot loosen it; only you do, in the settings or the CLI.",
            row.key
        ),
    )
}

fn not_allowed(key: &str) -> Notice {
    Notice::new(
        "limit_not_allowed",
        json!({"key": key}),
        format!(
            "The user did not let you change {key} (or did not answer). It is as it was; ask the \
             user in your reply instead."
        ),
    )
}

/// The line an agent's change leaves in its chat.
fn changed(row: &registry::Row, old: &[i64], new: &[i64], approval: &str) -> Notice {
    let (was, will) = (
        crate::limits::shown(row.key, old),
        crate::limits::shown(row.key, new),
    );
    let how = match (approval, row.class) {
        ("card", _) => "the user allowed it on its card",
        (_, Class::Neutral) => "a neutral limit, changed at once",
        _ => "a tighter value, changed at once",
    };
    Notice::new(
        "limit_set_by_agent",
        json!({"key": row.key, "class": row.class.word(), "old": was, "new": will,
            "oldParts": crate::limits::shown_parts(row.key, old),
            "newParts": crate::limits::shown_parts(row.key, new),
            "approval": approval}),
        format!(
            "This chat's agent changed {} from {was} to {will}: {how}.",
            row.key
        ),
    )
}

/// The card's warning line: the class, the key, the value before and after.
pub fn title(name: &str, class: Class, key: &str, old: &str, new: &str) -> String {
    match class {
        Class::Security => format!(
            "{name} wants to change a security limit: {key} from {old} to {new}. Only you can \
             allow it. Allow?"
        ),
        _ => {
            format!("{name} wants to change a protective limit: {key} from {old} to {new}. Allow?")
        }
    }
}

impl Hub {
    /// MCP `set_limit` from the agent of chat `me`: `limits.set`'s arguments, applied at once
    /// for a neutral limit, after the owner's card for another ([`self`]); `{limit}` as
    /// `limits.set` answers.
    pub(super) fn team_set_limit(
        self: &Arc<Self>,
        me: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let key = args.get("key").and_then(Value::as_str).unwrap_or("");
        let Some(row) = registry::row_of(key) else {
            return Err(Notice::new(
                "limit_unknown",
                json!({"key": key}),
                format!("There is no limit {key:?}; get_limits lists them all."),
            ));
        };
        // Checked as the owner's change is, on a copy: refused, nothing is asked.
        let (old, new) = {
            let limits = self.limits.lock().unwrap();
            let mut next = limits.clone();
            limit_args(&mut next, row.key, args)
                .and_then(|r| r.map_err(|e| super::super::bad(e.to_string())))
                .map_err(|e| notice(row.key, e))?;
            (limits.kept(row.key), next.kept(row.key))
        };
        if old == new || row.class == Class::Neutral || registry::tighter(row.key, &old, &new) {
            return self.agent_changes(me, row, args, "none").map(Answer::Now);
        }
        // "Not for an agent to turn off" (plan/18 §2): refused at once, the owner not asked.
        if row.agent_tightens_only {
            self.with_chat(me, |e| e.chat.notice(&refused_line(row, &old, &new)));
            return Err(cannot_loosen(row.key));
        }
        let (rx, id) = {
            let mut chats = self.chats.lock().unwrap();
            let e = chats.get_mut(me).ok_or_else(super::team_off)?;
            if e.chat.closed {
                return Err(super::team_off());
            }
            let name = e.chat.nickname.clone();
            let (was, will) = (
                crate::limits::shown(row.key, &old),
                crate::limits::shown(row.key, &new),
            );
            let mut item = Map::new();
            item.insert("kind".into(), json!("permission"));
            item.insert("code".into(), json!(CODE));
            item.insert(
                "args".into(),
                json!({"key": row.key, "class": row.class.word(), "old": was, "new": will,
                    "oldParts": crate::limits::shown_parts(row.key, &old),
                    "newParts": crate::limits::shown_parts(row.key, &new),
                    "fromName": name}),
            );
            item.insert(
                "title".into(),
                json!(title(&name, row.class, row.key, &was, &will)),
            );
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
            self.reach.lock().unwrap().limit.insert(
                id.clone(),
                Card {
                    chat: me.to_string(),
                    n,
                    tx,
                },
            );
            (rx, id)
        };
        (self.say)(
            "limits.ask",
            json!({"chat": me, "key": row.key, "class": row.class.word()}),
        );
        let hub = self.clone();
        let (me, args) = (me.to_string(), args.clone());
        Ok(Answer::Later(Box::pin(async move {
            let mut rx = rx;
            let allow =
                match tokio::time::timeout(Duration::from_secs(ask_seconds()), &mut rx).await {
                    Ok(Ok(a)) => a,
                    // The chat closed or deleted took its card away.
                    Ok(Err(_)) => false,
                    Err(_) => !hub.limit_expired(&id) && rx.try_recv().unwrap_or(false),
                };
            (hub.say)(
                "limits.asked",
                json!({"chat": me, "key": row.key, "allowed": allow}),
            );
            if !allow {
                return Err(not_allowed(row.key));
            }
            hub.agent_changes(&me, row, &args, "card")
        })))
    }

    /// The change, as the agent of `me` asked it and `approval` let it; one that changed the
    /// value leaves a line in its chat (`limit_set_by_agent {key, class, old, new, approval}`).
    fn agent_changes(
        &self,
        me: &str,
        row: &'static registry::Row,
        args: &Map<String, Value>,
        approval: &'static str,
    ) -> Result<Value, Notice> {
        let last = |hub: &Hub| {
            hub.limits
                .lock()
                .unwrap()
                .history(None)
                .last()
                .map(|c| c.id)
        };
        let before = last(self);
        let done = self
            .limits_change(LimitBy::agent(approval), row.key, None, |next| {
                limit_args(next, row.key, args)
            })
            .map_err(|e| notice(row.key, e))?;
        // Its line of the history, when it changed the value (none when it was as asked).
        let line = {
            let limits = self.limits.lock().unwrap();
            limits
                .history(Some(row.key))
                .filter(|c| Some(c.id) > before && c.who == "agent")
                .last()
                .map(|c| (c.old.clone(), c.new.clone()))
        };
        if let Some((old, new)) = line {
            self.with_chat(me, |e| e.chat.notice(&changed(row, &old, &new, approval)));
        }
        Ok(done)
    }

    /// Card `id` waited its time unanswered: refused. False when it was answered meanwhile.
    fn limit_expired(&self, id: &str) -> bool {
        let mut chats = self.chats.lock().unwrap();
        let Some(card) = self.reach.lock().unwrap().limit.remove(id) else {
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
    pub(in crate::hub) fn is_limit_card(&self, item: &str) -> bool {
        self.reach.lock().unwrap().limit.contains_key(item)
    }

    /// `permission.answer` of card `item` in `e`: the user's only (role `ui`).
    pub(in crate::hub) fn answer_limit(
        &self,
        conn: &Conn,
        e: &mut super::Entry,
        item: &str,
        option: &str,
    ) -> Result<Value, HubError> {
        let mut r = self.reach.lock().unwrap();
        let Some(card) = r.limit.get(item).filter(|c| c.chat == e.chat.key) else {
            return Err(HubError::new(
                ErrorCode::NotFound,
                format!(
                    "no open permission question {item:?} in chat {:?}",
                    e.chat.key
                ),
            ));
        };
        if conn.role() != Role::Ui {
            return Err(super::super::refused(
                ErrorCode::Refused,
                Notice::new(
                    "limit_answer_ui_only",
                    json!({}),
                    "Only the user answers whether an agent may change a limit, in Faustian.",
                ),
            ));
        }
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
        let card = r.limit.remove(item).expect("found above");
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
    pub(in crate::hub) fn cancel_limit_cards(
        &self,
        chats: &mut std::collections::BTreeMap<String, super::Entry>,
        key: &str,
    ) {
        let gone: Vec<Card> = {
            let mut r = self.reach.lock().unwrap();
            let ids: Vec<String> = r
                .limit
                .iter()
                .filter(|(_, c)| c.chat == key)
                .map(|(id, _)| id.clone())
                .collect();
            ids.iter().filter_map(|id| r.limit.remove(id)).collect()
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

    /// The warning line names the class, the key and both values; a security limit's says only
    /// the owner allows it.
    #[test]
    fn the_cards_warning_line_names_the_class_the_key_and_both_values() {
        let k = title(
            "Chat 1",
            Class::Protective,
            "agents.messagesPerHour",
            "30 messages/h",
            "100 messages/h",
        );
        assert_eq!(
            k,
            "Chat 1 wants to change a protective limit: agents.messagesPerHour from 30 messages/h \
             to 100 messages/h. Allow?"
        );
        let g = title("Chat 1", Class::Security, "crash.send", "ask", "always");
        assert!(
            g.contains("a security limit: crash.send from ask to always")
                && g.contains("Only you can allow it."),
            "{g}"
        );
    }
}
