//! The user is asked (g19yb1, plan/13 "Ajanların erişimi"): an agent's op on a chat that is not
//! on its work, with the user's setting `ask`, puts a card in that chat, a permission item
//! (`kind: "permission"`, `code: "reach_ask"`, `args: {from, fromName, op, …}`) with three
//! options, `allow_hour` (allow_once: the pair for an hour), `allow_always` (the pair for good,
//! kept in [`crate::reach_file`]) and `reject` (reject_once: the pair is refused for ten
//! minutes). The op waits for the answer; it then runs again from the start with the same token,
//! every check made again. Only the proven window answers a card (`proven_window_only`). One
//! unanswered for [`ask_seconds`] is refused (`expired`, `decidedBy: "timeout"`, a
//! `reach_timeout {from, fromName}` notice in the chat); one open when the hub ended is
//! refused when it starts again (`decidedBy: "restart"`). While a card is open its chat's state
//! is `permission`, its agent idle or not; a chat only a card holds so is not at work (it closes
//! without `stop`, it is not counted as running). A chat closed or deleted takes its cards away,
//! and those it asked for (`cancelled`): the waiting call is refused at once.
//!
//! `args` by op: `read`, `stop`; `message` with `text` (its first [`TEXT_SHOWN`] characters);
//! `flag` with `flag` (`starred` or `important`) and `on`; `option` with `settings` (`model`,
//! `effort`, `mode`: the values asked for) and `names` (their names, as the agent offers them).
//!
//! The caller is refused `reach_denied {chat}` (the user said no, or said it in the last ten
//! minutes), `reach_no_answer {chat}` (no answer in time), `reach_asking {chat}` (a card for the
//! two is open already).

use super::{Answer, Hub, closed};
use crate::chats::{Chat, Notice};
use crate::reach::Reach;
use crate::reach_file::{self, Pair, pair};
use faustian_hub_wire::HubError;
use faustian_proto::ErrorCode;
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

/// A card's code.
pub const CODE: &str = "reach_ask";
/// How much of a message the card shows.
pub const TEXT_SHOWN: usize = 300;
/// How long "Allow" lets the two reach each other.
const HOUR: Duration = Duration::from_secs(3600);
/// How long "Deny" (or no answer) keeps the two apart.
const DENIED: Duration = Duration::from_secs(600);

/// How long a card waits for its answer: 120 s, or `FAUSTIAN_REACH_ASK_SECONDS` (a test sets it
/// short).
pub fn ask_seconds() -> u64 {
    std::env::var("FAUSTIAN_REACH_ASK_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(120)
}

/// The user's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Allow,
    Deny,
}

/// An open card.
struct Ask {
    /// The chat it is in, and its item.
    chat: String,
    n: usize,
    pair: Pair,
    tx: oneshot::Sender<Decision>,
}

/// The user's reach setting and what the user said on cards (locked after `chats`, never
/// before; nothing is read or written on disk with it held).
pub(in crate::hub) struct ReachNow {
    pub(in crate::hub) saved: reach_file::Saved,
    hours: HashMap<Pair, Instant>,
    denials: HashMap<Pair, Instant>,
    asks: HashMap<String, Ask>,
    /// The open cards asking whether an agent may make more work items ([`super::more`]).
    pub(in crate::hub) more: HashMap<String, super::more::Card>,
    /// The open cards asking whether an agent may change a limit ([`super::limit`]).
    pub(in crate::hub) limit: HashMap<String, super::limit::Card>,
}

impl ReachNow {
    pub(in crate::hub) fn new(saved: reach_file::Saved) -> Self {
        ReachNow {
            saved,
            hours: HashMap::new(),
            denials: HashMap::new(),
            asks: HashMap::new(),
            more: HashMap::new(),
            limit: HashMap::new(),
        }
    }

    /// What the rules read now ([`super::target`]).
    pub(in crate::hub) fn seen(&mut self) -> Seen {
        let now = Instant::now();
        self.hours.retain(|_, until| *until > now);
        self.denials.retain(|_, until| *until > now);
        Seen {
            setting: self.saved.reach,
            open: self
                .saved
                .always
                .iter()
                .chain(self.hours.keys())
                .cloned()
                .collect(),
            denied: self.denials.keys().cloned().collect(),
            asking: self.asks.values().map(|a| a.pair.clone()).collect(),
            same: crate::limits::SameWork::default(),
            caps: crate::limits::Team::default(),
        }
    }
}

/// What the reach rules read at a call: the setting, and the pairs the user let through (for an
/// hour or for good), said no to, or is being asked about.
#[derive(Clone, Debug, Default)]
pub(in crate::hub) struct Seen {
    pub(in crate::hub) setting: Reach,
    pub(in crate::hub) open: BTreeSet<Pair>,
    pub(in crate::hub) denied: BTreeSet<Pair>,
    pub(in crate::hub) asking: BTreeSet<Pair>,
    /// The same work's rules (plan/18 `mcp.sameWorkFree`, `agents.sameWorkHourly`,
    /// `agents.sameWorkStarts`), as the limit registry has them at the call.
    pub(in crate::hub) same: crate::limits::SameWork,
    /// The team's other caps (`agents.waitingReplies`, `agents.nestedStart`,
    /// `agents.groupRunning`).
    pub(in crate::hub) caps: crate::limits::Team,
}

/// Held while the file is written, so two writes come one after the other (each writes what is
/// there when it runs).
pub(in crate::hub) static SAVING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The op's word on the card.
fn op_word(op: &str) -> &'static str {
    match op {
        "team.read" => "read",
        "team.send" => "message",
        "team.stopTurn" => "stop",
        "team.flag" => "flag",
        _ => "option",
    }
}

/// The name the agent gives a setting's value (its options' rows), if it gives one.
fn choice_name(rows: &[Value], kind: &str, value: &str) -> Option<String> {
    let row = rows.iter().find(|o| match kind {
        "model" => super::super::is_model_option(o),
        "effort" => !super::super::is_model_option(o) && super::super::is_level_option(o),
        _ => crate::options::is_mode(o),
    })?;
    row["choices"]
        .as_array()?
        .iter()
        .find(|c| c["value"] == value)?
        .get("name")?
        .as_str()
        .map(str::to_string)
}

/// The card's `args` and its English title, for `op` with `args` from `from` (`name`) on `to`.
fn card(from: &str, name: &str, op: &str, args: &Map<String, Value>, to: &Chat) -> (Value, String) {
    let word = op_word(op);
    let mut card = json!({"from": from, "fromName": name, "op": word});
    let s = |k: &str| args.get(k).and_then(Value::as_str);
    let title = match word {
        "read" => format!("{name} wants to read this chat's messages."),
        "message" => {
            let text = s("text").unwrap_or("");
            let mut shown: String = text.chars().take(TEXT_SHOWN).collect();
            if text.chars().count() > TEXT_SHOWN {
                shown.push('…');
            }
            card["text"] = json!(shown);
            format!("{name} wants to send this chat a message.")
        }
        "stop" => format!("{name} wants to stop this chat's turn."),
        "flag" => {
            let flag = s("flag").unwrap_or("");
            let on = args.get("on").and_then(Value::as_bool).unwrap_or(true);
            card["flag"] = json!(flag);
            card["on"] = json!(on);
            // In the app's own words: starred is "Follow", important is "Mark Important".
            match (flag == "starred", on) {
                (true, true) => format!("{name} wants to follow this chat."),
                (true, false) => format!("{name} wants to stop following this chat."),
                (false, true) => format!("{name} wants to mark this chat important."),
                (false, false) => format!("{name} wants to remove this chat's important mark."),
            }
        }
        _ => {
            let (mut settings, mut names) = (Map::new(), Map::new());
            for kind in ["model", "effort", "mode"] {
                if let Some(v) = s(kind) {
                    settings.insert(kind.into(), json!(v));
                    if let Some(n) = choice_name(&to.options, kind, v) {
                        names.insert(kind.into(), json!(n));
                    }
                }
            }
            card["settings"] = Value::Object(settings);
            card["names"] = Value::Object(names);
            format!("{name} wants to change this chat's model, effort or mode.")
        }
    };
    (card, title)
}

/// A card is gone from `chat`: its state is the agent's again.
pub(super) fn closed_card(e: &mut super::Entry) {
    e.chat.asking = e.chat.asking.saturating_sub(1);
    if e.chat.asking == 0 && e.chat.state == "permission" && e.session.perms.is_empty() {
        e.chat
            .set_state(if e.session.busy { "running" } else { "idle" });
    }
}

fn denied(chat: &str) -> Notice {
    Notice::new(
        "reach_denied",
        json!({"chat": chat}),
        format!(
            "The user did not let you reach {chat} (or did not answer). Do not ask again for a \
             while; ask the user in your reply instead."
        ),
    )
}

fn no_answer(chat: &str) -> Notice {
    Notice::new(
        "reach_no_answer",
        json!({"chat": chat}),
        format!("The user did not answer whether you may reach {chat}; it counts as no."),
    )
}

fn asking(chat: &str) -> Notice {
    Notice::new(
        "reach_asking",
        json!({"chat": chat}),
        format!("The user is being asked already whether you may reach {chat}; wait for it."),
    )
}

/// The refusal while a card for the two is open, or after a no.
pub(super) fn refusal(chat: &str, seen: &Seen, pair: &Pair) -> Option<Notice> {
    if seen.denied.contains(pair) {
        return Some(denied(chat));
    }
    seen.asking.contains(pair).then(|| asking(chat))
}

/// Its result, once it is there.
pub(super) async fn settle(called: Result<Answer, Notice>) -> Result<Value, Notice> {
    match called {
        Ok(Answer::Now(v)) => Ok(v),
        Ok(Answer::Wait { rx, seconds, sent }) => super::waited(rx, seconds, sent).await,
        Ok(Answer::Later(f)) => f.await,
        Err(n) => Err(n),
    }
}

impl Hub {
    /// What the reach rules read now.
    pub(in crate::hub) fn seen(&self) -> Seen {
        // One lock at a time: the registry's, then the reach rules'.
        let (same, caps) = {
            let l = self.limits.lock().unwrap();
            (crate::limits::same_work(&*l), crate::limits::team(&*l))
        };
        let mut seen = self.reach.lock().unwrap().seen();
        seen.same = same;
        seen.caps = caps;
        seen
    }

    /// `me` (with `token`) called `op` with `args` on `to`, which the user is to be asked about:
    /// a card in `to`; the op runs again once the user lets it.
    pub(super) fn ask_user(
        self: &Arc<Self>,
        token: &str,
        me: &str,
        op: &str,
        args: &Map<String, Value>,
        to: &str,
    ) -> Result<Answer, Notice> {
        let (rx, id) = {
            let mut chats = self.chats.lock().unwrap();
            let name = chats
                .get(me)
                .map(|e| e.chat.nickname.clone())
                .ok_or_else(super::team_off)?;
            let e = chats.get_mut(to).ok_or_else(|| super::unknown_chat(to))?;
            if e.chat.closed {
                return Err(closed(to));
            }
            let p = pair(me, to);
            // Asked meanwhile by another call (every one takes the chats' lock first).
            if self
                .reach
                .lock()
                .unwrap()
                .asks
                .values()
                .any(|a| a.pair == p)
            {
                return Err(asking(to));
            }
            let (args_shown, title) = card(me, &name, op, args, &e.chat);
            let mut item = Map::new();
            item.insert("kind".into(), json!("permission"));
            item.insert("code".into(), json!(CODE));
            item.insert("args".into(), args_shown);
            item.insert("title".into(), json!(title));
            item.insert(
                "options".into(),
                json!([
                    {"id": "allow_hour", "name": "Allow for an hour", "kind": "allow_once"},
                    {"id": "allow_always", "name": "Always allow", "kind": "allow_always"},
                    {"id": "reject", "name": "Deny", "kind": "reject_once"},
                ]),
            );
            item.insert("state".into(), json!("open"));
            let (n, id) = e.chat.add_item(item);
            e.chat.asking += 1;
            if e.chat.state == "idle" {
                e.chat.set_state("permission");
            }
            let (tx, rx) = oneshot::channel();
            self.reach.lock().unwrap().asks.insert(
                id.clone(),
                Ask {
                    chat: to.to_string(),
                    n,
                    pair: p,
                    tx,
                },
            );
            (rx, id)
        };
        (self.say)(
            "reach.ask",
            json!({"from": me, "to": to, "op": op_word(op)}),
        );
        let me2 = self.clone();
        let (token, op, args, to) = (
            token.to_string(),
            op.to_string(),
            args.clone(),
            to.to_string(),
        );
        Ok(Answer::Later(Box::pin(async move {
            let mut rx = rx;
            let decision =
                match tokio::time::timeout(Duration::from_secs(ask_seconds()), &mut rx).await {
                    Ok(Ok(d)) => d,
                    Ok(Err(_)) => return Err(closed(&to)),
                    Err(_) => {
                        if me2.ask_expired(&id) {
                            return Err(no_answer(&to));
                        }
                        // Answered just now.
                        rx.try_recv().map_err(|_| no_answer(&to))?
                    }
                };
            match decision {
                Decision::Deny => Err(denied(&to)),
                Decision::Allow => settle(me2.team_call(&token, &op, &args)).await,
            }
        })))
    }

    /// Card `id` waited its time unanswered: refused, its chat says so. False when it was
    /// answered meanwhile.
    fn ask_expired(&self, id: &str) -> bool {
        let mut chats = self.chats.lock().unwrap();
        let Some(ask) = self.reach.lock().unwrap().take(id, None) else {
            return false;
        };
        if let Some(e) = chats.get_mut(&ask.chat) {
            let args = e.chat.items[ask.n]["args"].clone();
            e.chat.update_item(ask.n, |it| {
                it.insert("state".into(), json!("expired"));
                it.insert("decision".into(), json!("reject_once"));
                it.insert("decidedBy".into(), json!("timeout"));
            });
            let name = args["fromName"].as_str().unwrap_or("");
            e.chat.notice(&Notice::new(
                "reach_timeout",
                json!({"from": args["from"], "fromName": name}),
                format!("No answer came: {name} did not reach this chat."),
            ));
            closed_card(e);
        }
        true
    }

    /// `permission.answer` of card `item` in `e`, asked by the proven window (`answer_permission`). An error when `e`
    /// has no such card open.
    pub(in crate::hub) fn answer_reach(
        &self,
        e: &mut super::Entry,
        item: &str,
        option: &str,
    ) -> Result<Value, HubError> {
        let mut r = self.reach.lock().unwrap();
        let Some(ask) = r.asks.get(item).filter(|a| a.chat == e.chat.key) else {
            return Err(HubError::new(
                ErrorCode::NotFound,
                format!(
                    "no open permission question {item:?} in chat {:?}",
                    e.chat.key
                ),
            ));
        };
        let kind = e.chat.items[ask.n]["options"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|o| o["id"] == option)
            .and_then(|o| o["kind"].as_str())
            .ok_or_else(|| {
                super::super::bad(format!("question {item:?} has no option {option:?}"))
            })?
            .to_string();
        let decision = if kind == "reject_once" {
            Decision::Deny
        } else {
            Decision::Allow
        };
        let ask = r.take(item, Some(&kind)).expect("found above");
        drop(r);
        e.chat.update_item(ask.n, |it| {
            it.insert("state".into(), json!("decided"));
            it.insert("chosenId".into(), json!(option));
            it.insert("decision".into(), json!(kind));
            it.insert("decidedBy".into(), json!("you"));
        });
        closed_card(e);
        let _ = ask.tx.send(decision);
        if kind == "allow_always" {
            self.save_reach_soon();
            self.reach_changed();
        }
        Ok(json!({"chat": e.chat.key, "decision": kind, "decidedBy": "you"}))
    }

    /// Chat `key` is closed or deleted: the cards it is in, or asked for, go (`state:
    /// "cancelled"`), and the call waiting for one hears that its chat is closed at once.
    pub(in crate::hub) fn cancel_cards(
        &self,
        chats: &mut std::collections::BTreeMap<String, super::Entry>,
        key: &str,
    ) {
        let gone: Vec<Ask> = {
            let mut r = self.reach.lock().unwrap();
            let ids: Vec<String> = r
                .asks
                .iter()
                .filter(|(_, a)| a.pair.0 == key || a.pair.1 == key)
                .map(|(id, _)| id.clone())
                .collect();
            ids.iter().filter_map(|id| r.asks.remove(id)).collect()
        };
        for ask in gone {
            if let Some(e) = chats.get_mut(&ask.chat) {
                e.chat.update_item(ask.n, |it| {
                    it.insert("state".into(), json!("cancelled"));
                });
                closed_card(e);
            }
            // Its sender dropped: the waiting call ends now.
            drop(ask.tx);
        }
        self.cancel_more_cards(chats, key);
        self.cancel_limit_cards(chats, key);
    }

    /// Chat `key` is deleted: the pairs it is in, allowed for good, go with it (the file and
    /// `reach.changed` say so).
    pub(in crate::hub) fn forget_pairs(&self, key: &str) {
        let gone = {
            let mut r = self.reach.lock().unwrap();
            let before = r.saved.always.len();
            r.saved.always.retain(|(a, b)| a != key && b != key);
            r.saved.always.len() < before
        };
        if gone {
            self.save_reach_soon();
            self.reach_changed();
        }
    }

    /// Writes the reach file with what is there when it runs, off the caller's locks.
    fn save_reach_soon(&self) {
        let hub = self.arc();
        tokio::task::spawn_blocking(move || {
            let _saving = SAVING.lock().unwrap_or_else(|e| e.into_inner());
            let saved = hub.reach.lock().unwrap().saved.clone();
            if let Err(e) = reach_file::save(&hub.root, &saved) {
                (hub.say)("reach.save_failed", json!({"error": format!("{e:?}")}));
            }
        });
    }
}

impl ReachNow {
    /// Card `id`, taken out; what the user said of it (`kind`; none: no answer) counts for its
    /// pair from now on.
    fn take(&mut self, id: &str, kind: Option<&str>) -> Option<Ask> {
        let ask = self.asks.remove(id)?;
        let now = Instant::now();
        match kind {
            Some("allow_once") => {
                self.hours.insert(ask.pair.clone(), now + HOUR);
            }
            Some("allow_always") => {
                self.saved.always.insert(ask.pair.clone());
            }
            _ => {
                self.denials.insert(ask.pair.clone(), now + DENIED);
            }
        }
        Some(ask)
    }
}

/// A chat back from disk: a card open when the hub ended is refused (a reach card, or one
/// asking for more work items, [`super::more`]).
pub(in crate::hub) fn expire_on_load(chat: &mut Chat) {
    let open: Vec<usize> = chat
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| {
            i["kind"] == "permission"
                && (i["code"] == CODE
                    || i["code"] == super::more::CODE
                    || i["code"] == super::limit::CODE)
                && i["state"] == "open"
        })
        .map(|(n, _)| n)
        .collect();
    for n in open {
        chat.update_item(n, |it| {
            it.insert("state".into(), json!("expired"));
            it.insert("decision".into(), json!("reject_once"));
            it.insert("decidedBy".into(), json!("restart"));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flag card says it in the app's own words: "Follow" for starred, "Mark Important".
    #[test]
    fn a_flag_card_says_follow_and_important_as_the_app_does() {
        let to = Chat::new(
            "w:2".into(),
            "Chat 2".into(),
            "claude".into(),
            "/w".into(),
            0,
        );
        let title = |flag: &str, on: bool| {
            let args = json!({"chat": "w:2", "flag": flag, "on": on});
            card("w:1", "Chat 1", "team.flag", args.as_object().unwrap(), &to).1
        };
        assert_eq!(
            [
                title("starred", true),
                title("starred", false),
                title("important", true),
                title("important", false),
            ],
            [
                "Chat 1 wants to follow this chat.",
                "Chat 1 wants to stop following this chat.",
                "Chat 1 wants to mark this chat important.",
                "Chat 1 wants to remove this chat's important mark.",
            ]
        );
    }
}
