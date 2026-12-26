//! The hub's side of the team socket ([`crate::team`]): a team chat's token for each session,
//! and the ops its agent calls through `faustiand mcp`.
//!
//! - `team.list {}` → `{chats: [{chat, nickname, state, account, folder, closed, you}]}`: the
//!   team chats (started with the team on); a chat without it is not there.
//! - `team.read {chat, tail?}` → `{chat, nickname, state, items: [{kind, text|title, from?}],
//!   more}`: a team chat's latest messages (user and agent texts; a message another agent or
//!   the hub wrote says `from`) and the titles of its tool calls; never a permission question,
//!   an attachment or a kept image's place. At most [`limits::READ_TAIL`] items and
//!   [`limits::READ_CHARS`] characters; `more` when earlier ones were left out. A chat that is
//!   not a team chat is refused as one that does not exist (`team_unknown_chat {chat}`).
//!
//! Every op is refused `team_off {}` once the caller's token opens nothing.

use super::{Entry, Hub};
use crate::chats::Notice;
use crate::team::{self, LINE_MAX, limits};
use faustian_hub_wire::Listener;
use faustian_link::discover::Address;
use faustian_link::transport::BoxIo;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader, WriteHalf};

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
            let answer = match self.team_call(&token, m["op"].as_str().unwrap_or(""), &args) {
                Ok(result) => json!({"id": m["id"], "result": result}),
                Err(n) => json!({"id": m["id"], "error": error_of(&n)}),
            };
            if write_line(&mut w, &answer).await.is_err() {
                break;
            }
        }
    }

    /// A team op called with `token` (checked again at every call).
    fn team_call(&self, token: &str, op: &str, args: &Map<String, Value>) -> Result<Value, Notice> {
        let chats = self.chats.lock().unwrap();
        let me = caller(&chats, token).ok_or_else(team_off)?;
        let to = args.get("chat").and_then(Value::as_str).unwrap_or("");
        (self.say)("team.call", json!({"op": op, "from": me, "to": to}));
        match op {
            "team.list" => Ok(list(&chats, &me)),
            "team.read" => read(&chats, args),
            _ => Err(Notice::new(
                "team_unknown_op",
                json!({"op": op}),
                format!("The team has no op {op:?}."),
            )),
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
}
