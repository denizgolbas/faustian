//! The hub's side of the team socket ([`crate::team`]): a team chat's token for each session,
//! and the ops its agent calls through `faustiand mcp`.
//!
//! - `team.list {}` → `{chats: [{chat, nickname, state, account, folder, closed, you}]}`: the
//!   team chats (started with the team on); a chat without it is not there.
//! - `team.send {chat, text, wait?, timeoutSeconds?}` → `{messageId, chat, nickname, status}`:
//!   the text goes to another open team chat as a message, its user item saying whose
//!   (`label`: the sender's nickname, `from`: its key), waiting its turn as the user's would
//!   (never into a running turn). The turn that takes it answers it: the answer comes back to
//!   the sender as a message the same way; with `wait`, in this call (`status: "answered"`,
//!   `answer`) when it comes within `timeoutSeconds`, else as a message (`status: "waiting"`).
//!   Refused: `team_own_chat {}`, `team_closed {chat}`, `team_empty {}`, `team_too_long {max}`,
//!   `team_hops {max}` (the chat says the chain stopped), `team_rate {max, seconds}`,
//!   `team_pending {max}`, `team_circle {chat}` (that chat waits for this one's answer). A chat
//!   the user stops, closes or deletes cuts its chain: what it waits for ends at once
//!   (`team_stopped {chat}`, `team_closed {chat}`), what it sent that has not gone is dropped,
//!   and no answer comes back to it; a message the user takes back says so (`team_taken_back
//!   {chat}`).
//! - `team.read {chat, tail?}` → `{chat, nickname, state, items: [{kind, text|title, from?}],
//!   more}`: a team chat's latest messages (user and agent texts; a message another agent or
//!   the hub wrote says `from`) and the titles of its tool calls; never a permission question,
//!   an attachment or a kept image's place. At most [`limits::READ_TAIL`] items and
//!   [`limits::READ_CHARS`] characters; `more` when earlier ones were left out. A chat that is
//!   not a team chat is refused as one that does not exist (`team_unknown_chat {chat}`).
//!
//! Every op is refused `team_off {}` once the caller's token opens nothing.
//!
//! Its limits are [`crate::team::limits`]; a chain of agents' messages is counted as
//! [`crate::team`] says.

use super::{Entry, Hub, Waiting, set_waiting};
use crate::chats::Notice;
use crate::team::{self, LINE_MAX, limits};
use faustian_hub_wire::Listener;
use faustian_link::discover::Address;
use faustian_link::transport::BoxIo;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncWriteExt, BufReader, WriteHalf};
use tokio::sync::oneshot;

/// Who a waiting message came from (another team chat), and the team message it is when an
/// answer is due (none: it is an answer).
pub(super) struct From {
    pub key: String,
    pub name: String,
    pub msg: Option<u64>,
}

type Waiter = oneshot::Sender<Result<Value, Notice>>;

/// A team message waiting for its answer.
struct Pending {
    from: String,
    to: String,
    hops: u32,
    /// The `send_message` call waiting for it (`wait`).
    waiter: Option<Waiter>,
}

/// The team messages waiting for their answers (locked after the chats, never before).
#[derive(Default)]
pub(super) struct State {
    next: u64,
    pending: HashMap<u64, Pending>,
}

impl State {
    /// Whether `from` waits, through a chain of waiting calls, for `to`'s answer.
    fn waits_for(&self, from: &str, to: &str) -> bool {
        let mut seen = vec![from.to_string()];
        let mut at = 0;
        while at < seen.len() {
            let now = seen[at].clone();
            at += 1;
            for p in self
                .pending
                .values()
                .filter(|p| p.waiter.is_some() && p.from == now)
            {
                if p.to == to {
                    return true;
                }
                if !seen.contains(&p.to) {
                    seen.push(p.to.clone());
                }
            }
        }
        false
    }
}

/// What a team op answers: now, or once a team message's answer comes (`wait`).
pub(super) enum Answer {
    Now(Value),
    Wait {
        rx: oneshot::Receiver<Result<Value, Notice>>,
        seconds: u64,
        sent: Value,
    },
}

/// What the agent gets for a waiting message: another agent's says whose it is.
pub(super) fn prompt_text(w: &Waiting) -> String {
    match &w.from {
        Some(f) if f.msg.is_some() => format!(
            "[A message from {} ({}), another agent of your team; your answer goes back to it.]\n{}",
            f.name, f.key, w.text
        ),
        Some(f) => format!(
            "[The answer from {} ({}) to your message.]\n{}",
            f.name, f.key, w.text
        ),
        None => w.text.clone(),
    }
}

/// The turn answered a team message: its answer goes back once the turn is over.
pub(super) fn answer_out(e: &mut Entry, answer: String) {
    if let Some(msg) = e.session.turn_msg.take() {
        e.session.reply_out = Some((msg, answer));
    }
}

pub(super) fn taken_back(chat: &str) -> Notice {
    Notice::new(
        "team_taken_back",
        json!({"chat": chat}),
        format!("The user took your message back in {chat} before it went."),
    )
}

fn stopped(chat: &str) -> Notice {
    Notice::new(
        "team_stopped",
        json!({"chat": chat}),
        format!("The user stopped {chat}: its chain of messages ends here."),
    )
}

fn closed(chat: &str) -> Notice {
    Notice::new(
        "team_closed",
        json!({"chat": chat}),
        format!("{chat} is closed; only the user opens it again."),
    )
}

/// The chain of agents' messages stopped at the most allowed: the chat says so.
fn chain_stopped(e: &mut Entry) -> Notice {
    let max = limits::hops();
    let n = Notice::new(
        "team_hops",
        json!({"max": max}),
        format!(
            "The agents' messages stopped here: {max} in a row is the most. Write to the agent to go on."
        ),
    );
    e.chat.notice(&n);
    n
}

/// A message waits in `e` and its agent starts if it has none (as `chat.send`).
fn wake(hub: &Arc<Hub>, e: &mut Entry) {
    if e.session.agent.is_none() && matches!(e.chat.state.as_str(), "idle" | "failed") {
        hub.start_again(e);
    }
}

fn team_off() -> Notice {
    Notice::new(
        "team_off",
        json!({}),
        "This chat may not use the team tools now: it was closed, its session ended, or Faustian started again.",
    )
}

fn unknown_chat(chat: &str) -> Notice {
    Notice::new(
        "team_unknown_chat",
        json!({"chat": chat}),
        format!("There is no team chat {chat:?}; list_chats gives them."),
    )
}

/// The chat `token` is the token of: a team chat, open, whose session gave it.
fn caller(chats: &BTreeMap<String, Entry>, token: &str) -> Option<String> {
    if token.is_empty() {
        return None;
    }
    chats
        .values()
        .find(|e| {
            e.chat.team
                && !e.chat.closed
                && e.session.agent.is_some()
                && e.session
                    .team_token
                    .as_deref()
                    .is_some_and(|t| team::same_token(t, token))
        })
        .map(|e| e.chat.key.clone())
}

/// The team chat named `name` (its key or nickname).
fn team_chat<'a>(chats: &'a BTreeMap<String, Entry>, name: &str) -> Option<&'a Entry> {
    chats.get(name).filter(|e| e.chat.team).or_else(|| {
        chats
            .values()
            .find(|e| e.chat.team && e.chat.nickname == name)
    })
}

fn number(key: &str) -> u64 {
    crate::store::number_of(key).unwrap_or(u64::MAX)
}

fn list(chats: &BTreeMap<String, Entry>, me: &str) -> Value {
    let mut rows: Vec<&Entry> = chats.values().filter(|e| e.chat.team).collect();
    rows.sort_by_key(|e| number(&e.chat.key));
    let rows: Vec<Value> = rows
        .into_iter()
        .map(|e| {
            let c = &e.chat;
            json!({"chat": c.key, "nickname": c.nickname, "state": c.state,
                "account": c.account, "folder": c.folder, "closed": c.closed, "you": c.key == me})
        })
        .collect();
    json!({"chats": rows})
}

/// An item as `team.read` gives it; none for what it leaves out.
fn read_item(i: &Value) -> Option<Value> {
    let text = i["text"].as_str().unwrap_or("");
    match i["kind"].as_str()? {
        "user" => {
            let mut v = json!({"kind": "user", "text": text});
            if let Some(from) = i["label"].as_str() {
                v["from"] = json!(from);
            }
            Some(v)
        }
        "agent" => Some(json!({"kind": "agent", "text": text})),
        "tool" => Some(json!({"kind": "tool", "title": i["title"].as_str().unwrap_or("")})),
        _ => None,
    }
}

fn read(chats: &BTreeMap<String, Entry>, args: &Map<String, Value>) -> Result<Value, Notice> {
    let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
    let e = team_chat(chats, name).ok_or_else(|| unknown_chat(name))?;
    let tail = args
        .get("tail")
        .and_then(Value::as_u64)
        .map_or(limits::READ_DEFAULT, |t| t as usize)
        .clamp(1, limits::READ_TAIL);
    let all: Vec<Value> = e.chat.items.iter().filter_map(read_item).collect();
    let mut more = all.len() > tail;
    // From the newest back, within the characters allowed.
    let mut left = limits::READ_CHARS;
    let mut items = Vec::new();
    for mut item in all.into_iter().rev().take(tail) {
        let field = if item["kind"] == "tool" {
            "title"
        } else {
            "text"
        };
        let n = item[field].as_str().map_or(0, |t| t.chars().count());
        if n > left {
            more = true;
            if items.is_empty() {
                // The newest alone is too long: its latest part.
                let t = item[field].as_str().unwrap_or("");
                let cut: String = t.chars().skip(n - left).collect();
                item[field] = json!(format!("…{cut}"));
                items.push(item);
            }
            break;
        }
        left -= n;
        items.push(item);
    }
    items.reverse();
    Ok(
        json!({"chat": e.chat.key, "nickname": e.chat.nickname, "state": e.chat.state,
        "items": items, "more": more}),
    )
}

async fn write_line(w: &mut WriteHalf<BoxIo>, v: &Value) -> std::io::Result<()> {
    let mut line = v.to_string();
    line.push('\n');
    w.write_all(line.as_bytes()).await?;
    w.flush().await
}

fn error_of(n: &Notice) -> Value {
    json!({"code": n.code, "args": n.args, "message": n.text})
}

impl Hub {
    /// Where the team socket listens: from now on team chats get the team tools.
    pub fn set_team_address(&self, address: Address) {
        let _ = self.team_address.set(address);
    }

    /// A team chat's MCP servers for the session it opens now (with a new token, which
    /// replaces any earlier one); none for any other chat, or when the team socket is not
    /// there.
    pub(super) fn team_servers(&self, key: &str) -> Vec<Value> {
        let team = self.with_chat(key, |e| {
            e.session.team_token = None;
            e.chat.team
        });
        let Some(address) = self.team_address.get().filter(|_| team == Some(true)) else {
            return Vec::new();
        };
        let (Ok(exe), Ok(token)) = (std::env::current_exe(), faustian_link::auth::new_nonce())
        else {
            return Vec::new();
        };
        self.with_chat(key, |e| e.session.team_token = Some(token.clone()));
        vec![json!({
            "name": "faustian",
            "command": exe.to_string_lossy(),
            "args": ["mcp"],
            "env": [
                {"name": team::TOKEN_ENV, "value": token},
                {"name": team::ADDRESS_ENV, "value": team::address_text(address)},
            ],
        })]
    }

    /// Accepts team connections until the hub ends.
    pub async fn serve_team(self: Arc<Self>, mut listener: Listener) {
        loop {
            match listener.accept().await {
                Ok(io) => {
                    let me = self.clone();
                    tokio::spawn(async move { me.team_conn(io).await });
                }
                // Out of handles, say: not a busy loop.
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    }

    async fn team_conn(self: Arc<Self>, io: BoxIo) {
        let (r, mut w) = tokio::io::split(io);
        let mut r = BufReader::new(r);
        let Ok(Some(first)) = team::read_line(&mut r, LINE_MAX).await else {
            return;
        };
        let token = serde_json::from_str::<Value>(&first)
            .ok()
            .and_then(|v| v["token"].as_str().map(str::to_string))
            .unwrap_or_default();
        if caller(&self.chats.lock().unwrap(), &token).is_none() {
            let _ = write_line(&mut w, &json!({"error": error_of(&team_off())})).await;
            return;
        }
        if write_line(&mut w, &json!({"ok": true})).await.is_err() {
            return;
        }
        while let Ok(Some(line)) = team::read_line(&mut r, LINE_MAX).await {
            let Ok(m) = serde_json::from_str::<Value>(&line) else {
                break;
            };
            let args = m["args"].as_object().cloned().unwrap_or_default();
            let result = match self.team_call(&token, m["op"].as_str().unwrap_or(""), &args) {
                Ok(Answer::Now(v)) => Ok(v),
                Ok(Answer::Wait { rx, seconds, sent }) => waited(rx, seconds, sent).await,
                Err(n) => Err(n),
            };
            let answer = match result {
                Ok(result) => json!({"id": m["id"], "result": result}),
                Err(n) => json!({"id": m["id"], "error": error_of(&n)}),
            };
            if write_line(&mut w, &answer).await.is_err() {
                break;
            }
        }
    }

    /// A team op called with `token` (checked again at every call).
    fn team_call(
        self: &Arc<Self>,
        token: &str,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let me = caller(&self.chats.lock().unwrap(), token).ok_or_else(team_off)?;
        let to = args.get("chat").and_then(Value::as_str).unwrap_or("");
        (self.say)("team.call", json!({"op": op, "from": me, "to": to}));
        match op {
            "team.list" => Ok(Answer::Now(list(&self.chats.lock().unwrap(), &me))),
            "team.read" => read(&self.chats.lock().unwrap(), args).map(Answer::Now),
            "team.send" => self.team_send(&me, args),
            _ => Err(Notice::new(
                "team_unknown_op",
                json!({"op": op}),
                format!("The team has no op {op:?}."),
            )),
        }
    }
}

/// A waiting `send_message`'s result: the answer, or after `seconds` what was sent (the answer
/// then comes as a message).
async fn waited(
    mut rx: oneshot::Receiver<Result<Value, Notice>>,
    seconds: u64,
    mut sent: Value,
) -> Result<Value, Notice> {
    match tokio::time::timeout(Duration::from_secs(seconds), &mut rx).await {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => Err(team_off()),
        Err(_) => {
            // Came just now: taken; else it comes as a message.
            if let Ok(r) = rx.try_recv() {
                return r;
            }
            sent["status"] = json!("waiting");
            sent["note"] = json!(format!(
                "No answer within {seconds} s; it comes to your chat as a new message when it is ready."
            ));
            Ok(sent)
        }
    }
}

impl Hub {
    /// `team.send` from `me`.
    fn team_send(self: &Arc<Self>, me: &str, args: &Map<String, Value>) -> Result<Answer, Notice> {
        let text = args.get("text").and_then(Value::as_str).unwrap_or("");
        if text.trim().is_empty() {
            return Err(Notice::new(
                "team_empty",
                json!({}),
                "The message has no text.",
            ));
        }
        if text.chars().count() > limits::TEXT_MAX {
            let max = limits::TEXT_MAX;
            return Err(Notice::new(
                "team_too_long",
                json!({"max": max}),
                format!("A message is at most {max} characters."),
            ));
        }
        let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
        let wait = args.get("wait").and_then(Value::as_bool) == Some(true);
        let seconds = args
            .get("timeoutSeconds")
            .and_then(Value::as_u64)
            .unwrap_or(limits::WAIT_DEFAULT)
            .clamp(1, limits::WAIT_MAX);
        let mut chats = self.chats.lock().unwrap();
        let target = team_chat(&chats, name).ok_or_else(|| unknown_chat(name))?;
        let (to, to_name) = (target.chat.key.clone(), target.chat.nickname.clone());
        if to == me {
            return Err(Notice::new(
                "team_own_chat",
                json!({}),
                "That is your own chat; answer in your reply instead.",
            ));
        }
        if target.chat.closed {
            return Err(closed(&to));
        }
        let mut st = self.team.lock().unwrap();
        if wait && st.waits_for(&to, me) {
            return Err(Notice::new(
                "team_circle",
                json!({"chat": to}),
                format!("{to} is waiting for your answer; answer in your reply instead."),
            ));
        }
        let from = chats.get_mut(me).ok_or_else(team_off)?;
        let hops = from.session.turn_hops + 1;
        if hops > limits::hops() {
            return Err(chain_stopped(from));
        }
        if st.pending.values().filter(|p| p.from == me).count() >= limits::PENDING {
            let max = limits::PENDING;
            return Err(Notice::new(
                "team_pending",
                json!({"max": max}),
                format!("{max} of your messages wait for their answers already."),
            ));
        }
        if !team::may_send(&mut from.session.team_sent, Instant::now()) {
            let (max, seconds) = (limits::RATE, limits::RATE_SECONDS);
            return Err(Notice::new(
                "team_rate",
                json!({"max": max, "seconds": seconds}),
                format!("A chat sends at most {max} messages in {seconds} s."),
            ));
        }
        let from_name = from.chat.nickname.clone();
        st.next += 1;
        let id = st.next;
        let (tx, rx) = if wait {
            let (tx, rx) = oneshot::channel();
            (Some(tx), Some(rx))
        } else {
            (None, None)
        };
        st.pending.insert(
            id,
            Pending {
                from: me.to_string(),
                to: to.clone(),
                hops,
                waiter: tx,
            },
        );
        drop(st);
        let e = chats.get_mut(&to).expect("found above");
        e.session.queue.push_back(Waiting {
            from: Some(From {
                key: me.to_string(),
                name: from_name,
                msg: Some(id),
            }),
            hops,
            ..Waiting::new(text, false)
        });
        wake(self, e);
        let queued = e.session.busy || e.session.session_id.is_none();
        drop(chats);
        self.next_turn(&to);
        self.with_chat(&to, set_waiting);
        let mut sent = json!({"messageId": id, "chat": to, "nickname": to_name,
            "status": if queued { "queued" } else { "sent" }});
        match rx {
            Some(rx) => Ok(Answer::Wait { rx, seconds, sent }),
            None => {
                sent["note"] =
                    json!("Its answer comes to your chat as a new message when it is ready.");
                Ok(Answer::Now(sent))
            }
        }
    }

    /// The answer `out` of chat `key`'s turn to a team message goes back to who sent it: to its
    /// waiting call, else as a message (one more in the chain).
    pub(super) fn team_answer(self: &Arc<Self>, key: &str, out: (u64, String)) {
        let (msg, text) = out;
        let mut chats = self.chats.lock().unwrap();
        let Some(p) = self.team.lock().unwrap().pending.remove(&msg) else {
            return;
        };
        let name = chats
            .get(key)
            .map_or_else(|| key.to_string(), |e| e.chat.nickname.clone());
        let answer = json!({"messageId": msg, "chat": key, "nickname": name,
            "status": "answered", "answer": text});
        if let Some(w) = p.waiter
            && w.send(Ok(answer)).is_ok()
        {
            return;
        }
        let Some(e) = chats
            .get_mut(&p.from)
            .filter(|e| e.chat.team && !e.chat.closed)
        else {
            return;
        };
        let hops = p.hops + 1;
        if hops > limits::hops() {
            chain_stopped(e);
            return;
        }
        let text = if text.trim().is_empty() {
            "(no answer)".to_string()
        } else {
            text
        };
        e.session.queue.push_back(Waiting {
            from: Some(From {
                key: key.to_string(),
                name,
                msg: None,
            }),
            hops,
            ..Waiting::new(text, false)
        });
        wake(self, e);
        drop(chats);
        self.next_turn(&p.from);
        self.with_chat(&p.from, set_waiting);
    }

    /// Team message `msg` will get no answer (the user took it back): its waiting call hears
    /// `why`.
    pub(super) fn team_drop(&self, msg: u64, why: Notice) {
        if let Some(p) = self.team.lock().unwrap().pending.remove(&msg)
            && let Some(w) = p.waiter
        {
            let _ = w.send(Err(why));
        }
    }

    /// The user stopped chat `key` (`closing`: closed or deleted it): its chain is cut. What it
    /// waits for ends; what it sent that has not gone is dropped and gets no answer; the
    /// answers waiting in it go. Closing, the team messages waiting in it end too.
    pub(super) fn team_cut(&self, chats: &mut BTreeMap<String, Entry>, key: &str, closing: bool) {
        let mut st = self.team.lock().unwrap();
        let cut: Vec<u64> = st
            .pending
            .iter()
            .filter(|(_, p)| p.from == key || (closing && p.to == key))
            .map(|(&id, _)| id)
            .collect();
        for id in cut {
            let p = st.pending.remove(&id).expect("listed");
            if let Some(w) = p.waiter {
                let why = if p.from == key {
                    stopped(key)
                } else {
                    closed(key)
                };
                let _ = w.send(Err(why));
            }
            if let Some(t) = chats.get_mut(&p.to) {
                let before = t.session.queue.len();
                t.session
                    .queue
                    .retain(|w| w.from.as_ref().and_then(|f| f.msg) != Some(id));
                if t.session.queue.len() != before {
                    set_waiting(t);
                }
                // A turn answering it: its answer goes nowhere.
                if t.session.turn_msg == Some(id) {
                    t.session.turn_msg = None;
                }
            }
        }
        if let Some(e) = chats.get_mut(key) {
            let before = e.session.queue.len();
            e.session
                .queue
                .retain(|w| w.from.as_ref().is_none_or(|f| f.msg.is_some() && !closing));
            if e.session.queue.len() != before {
                set_waiting(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_read_by_the_team_gives_messages_and_tool_titles_only() {
        let items = [
            json!({"kind": "user", "text": "look", "attachments": [{"kind": "image",
                "path": "/h/attachments/1-0-a.png"}]}),
            json!({"kind": "permission", "title": "touch /secret", "state": "open"}),
            json!({"kind": "thought", "text": "hmm"}),
            json!({"kind": "tool", "title": "`ls`", "status": "completed", "content": "a\nb"}),
            json!({"kind": "user", "text": "summarize", "label": "Handover"}),
            json!({"kind": "agent", "text": "Done."}),
        ];
        let got: Vec<Value> = items.iter().filter_map(read_item).collect();
        assert_eq!(
            got,
            vec![
                json!({"kind": "user", "text": "look"}),
                json!({"kind": "tool", "title": "`ls`"}),
                json!({"kind": "user", "text": "summarize", "from": "Handover"}),
                json!({"kind": "agent", "text": "Done."}),
            ]
        );
    }

    #[test]
    fn a_chat_waits_for_another_through_a_chain_of_waiting_calls() {
        let mut st = State::default();
        let mut wait = |id: u64, from: &str, to: &str, waits: bool| {
            let waiter = waits.then(|| oneshot::channel().0);
            st.pending.insert(
                id,
                Pending {
                    from: from.into(),
                    to: to.into(),
                    hops: 1,
                    waiter,
                },
            );
        };
        wait(1, "a", "b", true);
        wait(2, "b", "c", true);
        wait(3, "c", "d", false);
        assert!(st.waits_for("a", "c"), "a waits for b, who waits for c");
        assert!(!st.waits_for("c", "a"));
        assert!(!st.waits_for("a", "d"), "c does not wait for d's answer");
    }
}
