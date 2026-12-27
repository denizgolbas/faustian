//! The team's tools beyond the first four (g19yb1), each a thin wrapper of what the hub does
//! already, with the team's rules checked here on every call:
//!
//! - `team.wait {messageId, timeoutSeconds?}` (`wait_reply`) → as `team.send` with `wait`: the
//!   answer to a team message the caller sent earlier (`send_message` or `start_agent` without
//!   `wait`, or one whose wait ran out), when it comes within `timeoutSeconds`; else
//!   `status: "waiting"` and it comes to the caller's chat as a message, as before. Refused:
//!   `team_unknown_message {messageId}` (none waits for its answer: not the caller's, answered
//!   already, or never sent; the three are not told apart), `team_already_waiting
//!   {messageId}` (another call waits for it), `team_circle {chat}`.
//! - `team.stopTurn {chat}` (`stop`) → `{chat, state}`: stops the turn another team chat is
//!   running, as the user's stop does (its open permission questions are cancelled, its chain
//!   of team messages is cut; the messages waiting in it stay), and a running turn's chat
//!   says who stopped it (a `stopped_by {name, chat}` notice). Refused: `team_unknown_chat
//!   {chat}` (a chat outside the team is refused as one that does not exist),
//!   `team_own_chat {}`, `team_closed {chat}`.
//! - `team.flag {chat, flag, on}` (`set_chat_flag`) → `{chat, flag, on}`: marks a team chat
//!   (the caller's own among them) for the user, as the user's `chat.flag` does: `starred`
//!   (followed) or `important`. Refused: `team_unknown_chat {chat}`, `team_closed {chat}`,
//!   `team_bad_args {arg}` (a flag that is neither, an `on` that is no boolean).
//! - `team.accounts {}` (`list_accounts`) → `{accounts: [...]}`: the user's accounts as the
//!   hub's `accounts.list` gives them, with only the fields of [`ACCOUNT_FIELDS`] (v2's: no
//!   folder, email, token or sign-in command); one not signed in says so in words
//!   (`signInNote`).

use super::{Answer, Hub, closed, limits, team_chat, team_off, unknown_chat};
use crate::chats::Notice;
use serde_json::{Map, Value, json};
use std::sync::Arc;

/// What an agent sees of an account (`list_accounts`), as v2 gave it: its name and card, its
/// plan and models, and its usage limits (percent used, when they reset). Never its folder
/// (the sign-in command names it), the words its sign-in says (an email, say) or what this
/// computer lacks (`setup`, commands with paths).
const ACCOUNT_FIELDS: [&str; 20] = [
    "id",
    "label",
    "tool",
    "toolName",
    "color",
    "group",
    "plan",
    "signedIn",
    "defaultModel",
    "defaultEffort",
    "running",
    "model",
    "models",
    "level",
    "levels",
    "limit",
    "resetsAt",
    "rateLimit",
    "balanceEmpty",
    "balanceNote",
];

/// An account row as an agent sees it.
fn shown_account(row: &Value) -> Value {
    let mut shown: Map<String, Value> = ACCOUNT_FIELDS
        .iter()
        .filter_map(|k| row.get(*k).map(|v| ((*k).to_string(), v.clone())))
        .collect();
    if row["signedIn"] == false {
        shown.insert(
            "signInNote".into(),
            json!("Not signed in: the user signs it in from Faustian; its agents cannot start until then."),
        );
    }
    Value::Object(shown)
}
use tokio::sync::oneshot;

/// The messageId as given: the string `send_message` gave, or the number.
fn message_id(args: &Map<String, Value>) -> Option<u64> {
    match args.get("messageId")? {
        Value::String(s) => s.trim().parse().ok(),
        v => v.as_u64(),
    }
}

fn unknown_message(id: &Value) -> Notice {
    Notice::new(
        "team_unknown_message",
        json!({"messageId": id}),
        format!(
            "No answer to message {id} is waiting for you: it is not yours, its answer came already (to your chat, as a message), or there is none."
        ),
    )
}

impl Hub {
    /// `team.wait` from `me`.
    pub(in crate::hub) fn team_wait(
        self: &Arc<Self>,
        me: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let asked = args.get("messageId").cloned().unwrap_or(Value::Null);
        let id = message_id(args).ok_or_else(|| unknown_message(&asked))?;
        let seconds = args
            .get("timeoutSeconds")
            .and_then(Value::as_u64)
            .unwrap_or(limits::WAIT_DEFAULT)
            .clamp(1, limits::WAIT_MAX);
        // The chats before the team's state, as everywhere.
        let chats = self.chats.lock().unwrap();
        chats.get(me).ok_or_else(team_off)?;
        let mut st = self.team.lock().unwrap();
        let to = match st.pending.get(&id) {
            Some(p) if p.from == me => p.to.clone(),
            _ => return Err(unknown_message(&json!(id.to_string()))),
        };
        if st.waits_for(&to, me) {
            return Err(Notice::new(
                "team_circle",
                json!({"chat": to}),
                format!("{to} is waiting for your answer; answer in your reply instead."),
            ));
        }
        let p = st.pending.get_mut(&id).expect("found above");
        if p.waiter.as_ref().is_some_and(|w| !w.is_closed()) {
            return Err(Notice::new(
                "team_already_waiting",
                json!({"messageId": id.to_string()}),
                format!("Another call waits for the answer to message {id} already."),
            ));
        }
        let (tx, rx) = oneshot::channel();
        p.waiter = Some(tx);
        let nickname = chats
            .get(&to)
            .map_or_else(|| to.clone(), |e| e.chat.nickname.clone());
        let sent = json!({"messageId": id.to_string(), "chat": to, "nickname": nickname,
            "status": "sent"});
        Ok(Answer::Wait { rx, seconds, sent })
    }

    /// `team.stopTurn` from `me`.
    pub(in crate::hub) fn team_stop_turn(
        &self,
        me: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
        let (key, running, by) = {
            let chats = self.chats.lock().unwrap();
            let by = chats
                .get(me)
                .map(|e| e.chat.nickname.clone())
                .ok_or_else(team_off)?;
            let target = team_chat(&chats, name).ok_or_else(|| unknown_chat(name))?;
            if target.chat.key == me {
                return Err(Notice::new(
                    "team_own_chat",
                    json!({}),
                    "That is your own chat; end your turn instead.",
                ));
            }
            if target.chat.closed {
                return Err(closed(&target.chat.key));
            }
            (target.chat.key.clone(), target.session.busy, by)
        };
        let mut by_key = Map::new();
        by_key.insert("chat".into(), json!(key));
        let answer = self.stop_turn(&by_key).map_err(|e| {
            Notice::new(
                "team_stop_failed",
                json!({"error": e.message}),
                format!("The turn could not be stopped: {}", e.message),
            )
        })?;
        // The user sees who stopped it.
        if running {
            self.with_chat(&key, |e| {
                e.chat.notice(&Notice::new(
                    "stopped_by",
                    json!({"name": by, "chat": me}),
                    format!("{by} stopped this turn: an agent of the team."),
                ));
            });
        }
        Ok(Answer::Now(answer))
    }

    /// `team.flag`: whoever calls it, the mark is the user's (their chat list shows it).
    pub(in crate::hub) fn team_flag(&self, args: &Map<String, Value>) -> Result<Answer, Notice> {
        let bad = |arg: &str, says: &str| {
            Notice::new("team_bad_args", json!({"arg": arg}), says.to_string())
        };
        let flag = args.get("flag").and_then(Value::as_str).unwrap_or("");
        if !matches!(flag, "starred" | "important") {
            return Err(bad("flag", "flag is starred or important."));
        }
        let on = args
            .get("on")
            .and_then(Value::as_bool)
            .ok_or_else(|| bad("on", "on is true (set the mark) or false (clear it)."))?;
        let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
        let key = {
            let chats = self.chats.lock().unwrap();
            let target = team_chat(&chats, name).ok_or_else(|| unknown_chat(name))?;
            if target.chat.closed {
                return Err(closed(&target.chat.key));
            }
            target.chat.key.clone()
        };
        let mut by_key = Map::new();
        by_key.insert("chat".into(), json!(key));
        by_key.insert("flag".into(), json!(flag));
        by_key.insert("on".into(), json!(on));
        self.flag_chat(&by_key).map(Answer::Now).map_err(|e| {
            Notice::new(
                "team_flag_failed",
                json!({"error": e.message}),
                format!("The mark could not be set: {}", e.message),
            )
        })
    }

    /// `team.accounts`.
    pub(in crate::hub) fn team_accounts(&self) -> Answer {
        let rows: Vec<Value> = self.accounts().iter().map(shown_account).collect();
        Answer::Now(json!({"accounts": rows}))
    }
}
