//! What v2's shell page draws, built from the hub's data, and what it asks for, read back.
//!
//! The page (`assets/v2/shell`, through `assets/shell/compat.js`) draws one `state` message
//! with every top-level key it reads (v2's `extension/shell/window.js` `refresh` and
//! `shellSummary`); here only the agents area (`ajanlar`) has data. Its rows are faustiand's
//! `chats.list` / `chat.list` summaries; its accounts `accounts.list`'s.
//!
//! What the page asks comes as v2 messages (`shell.pageMsg {page: "v2", msg}`): the agents area's
//! `areaMsg {area: "ajanlar", msg: {op, …}}` and the pano's `openChat` / `newChat` (bridge rows
//! of their own). [`ask`] reads the ones Ü0 carries out.

use faustian_hub_client::Account;
use serde_json::{Value, json};
use std::path::Path;

/// The agents area: the only area drawn in Ü0.
pub const AREA: &str = "ajanlar";

/// The colour of a chat or account row that has none of its own (v2's claude colour).
const CLAUDE_COLOR: &str = "#d97757";

/// The shell's data: the hub's chats and accounts, and the chat shown.
#[derive(Debug, Default, Clone)]
pub struct Shell {
    /// `chats.list` / `chat.list` rows (faustiand's ChatSummary).
    pub chats: Vec<Value>,
    pub accounts: Vec<Account>,
    /// The chat shown in the agents area's middle column.
    pub shown: Option<String>,
}

/// One chat row as v2's shell reads it (its `state.chats` entries).
pub fn chat_row(c: &Value) -> Value {
    let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
    let last = c["lastActivity"].as_u64().unwrap_or(0);
    let tool = if c["tool"].is_string() {
        s("tool")
    } else {
        "claude".into()
    };
    json!({
        "id": s("key"),
        "name": s("nickname"),
        "title": s("title"),
        // A chat kept from an earlier run and not running now: v2 draws it as "Uyuyor".
        "state": if c["sleeping"] == true { "sleeping".to_string() } else { s("state") },
        "tool": tool,
        "logo": tool,
        "toolName": s("toolName"),
        "account": s("account"),
        "accountId": s("account"),
        "color": CLAUDE_COLOR,
        "project": s("project"),
        "since": last,
        "last": last,
        "outcome": s("outcome"),
        "outcomeText": "",
        "resumable": c["sleeping"] == true,
        "starred": c["starred"] == true,
        "important": c["important"] == true,
        "trail": [],
        // A count on a row (v2 writes "N alt ajan" when it is truthy; `[]` would be).
        "subagents": 0,
        "live": null,
        "ask": null,
        "under": "",
        "orphan": false,
        "kids": 0,
        "kidsWaiting": 0,
        "kidsRunning": 0,
    })
}

/// An account's sign-in as `accounts.list` says it, if it does.
fn signed_in(a: &Account) -> Option<bool> {
    a.raw["signedIn"].as_bool()
}

/// The accounts the page offers: the hub's, or `claude` on a new root (the folder agent.start
/// makes; sign it in with `CLAUDE_CONFIG_DIR=<root>/accounts/claude claude`).
fn accounts_or_claude(accounts: &[Account]) -> Vec<(String, String, Option<bool>)> {
    let mut out: Vec<_> = accounts
        .iter()
        .map(|a| {
            (
                a.id.clone(),
                a.label.clone().unwrap_or_else(|| a.id.clone()),
                signed_in(a),
            )
        })
        .collect();
    if out.is_empty() {
        out.push(("claude".into(), "claude".into(), None));
    }
    out
}

impl Shell {
    /// The key of the chat named `name` in the list (names are unique in a hub).
    pub fn key_of(&self, name: &str) -> Option<String> {
        self.chats
            .iter()
            .find(|c| c["nickname"] == name)
            .and_then(|c| c["key"].as_str())
            .map(str::to_string)
    }

    /// The `state` message the page draws (v2's every top-level key; the agents area drawn).
    pub fn state(&self) -> Value {
        let accounts: Vec<Value> = accounts_or_claude(&self.accounts)
            .into_iter()
            .map(|(id, label, signed)| {
                json!({
                    "id": id, "tool": "claude", "label": label, "plan": "", "used": 0,
                    "color": CLAUDE_COLOR, "h5": null, "week": null, "opens": [],
                    "signedIn": signed.unwrap_or(true), "expired": false, "noCredit": false,
                    "group": "", "groupKey": "",
                })
            })
            .collect();
        json!({
            "area": AREA,
            "drawn": ["pano", AREA],
            "logoBase": crate::shell::LOGO_BASE,
            "areaData": {
                "route": "chat",
                "chat": self.shown,
                "held": [],
                "detail": null,
            },
            "panel": null,
            "panelData": null,
            "panelBadges": {},
            "page": null,
            "pageData": null,
            "chats": self.chats.iter().map(chat_row).collect::<Vec<_>>(),
            "accounts": accounts,
            "questions": [],
            "badges": {},
            "stats": {"turns": 0, "tokens": 0, "hours": [0, 0, 0, 0, 0, 0, 0, 0]},
            "machines": {"here": "", "others": []},
            "later": [],
            "phones": false,
            "memory": {"total": 1, "free": 1, "parts": {}},
            "jobs": [],
        })
    }

    /// The new agent dialog's data (`areaMsg {op: "newAgent", data}`): the accounts, and the
    /// folder the app works in as the one place. A sign-in the hub does not report is not
    /// read (`read: false`), so the dialog does not refuse to start.
    pub fn new_agent(&self, folder: &Path) -> Value {
        let accounts: Vec<Value> = accounts_or_claude(&self.accounts)
            .into_iter()
            .map(|(id, label, signed)| {
                json!({
                    "id": id, "tool": "claude", "label": label, "plan": "",
                    "signedIn": signed.unwrap_or(true), "read": signed.is_some(),
                    "color": CLAUDE_COLOR, "running": 0, "models": [], "levels": [],
                })
            })
            .collect();
        let path = folder.display().to_string();
        let name = folder
            .file_name()
            .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
        json!({
            "accounts": accounts,
            "best": null,
            "places": [{"path": path, "name": name, "shown": path, "branch": "", "agents": 0}],
            "nickname": "",
            "machines": [],
            "here": "",
            "team": {"agents": true, "mayStart": true},
        })
    }
}

/// A message for the agents area, as the host sends it (`shell.pageMsg {page: "v2", msg}`).
pub fn area_msg(msg: Value) -> Value {
    json!({"type": "areaMsg", "area": AREA, "msg": msg})
}

/// `agent.start` from the new agent dialog (v2's `newStart`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub account: String,
    /// v2's `cwd`.
    pub folder: Option<String>,
    /// v2's `task`: the first message.
    pub prompt: Option<String>,
    pub nickname: Option<String>,
}

/// What the page asks that Ü0 carries out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Show this chat (a row clicked; the pano's "go to chat").
    Show(String),
    /// Open the new agent dialog.
    NewAgent,
    /// Start an agent.
    Start(Start),
    /// Close this chat (a row's X or its menu's "Sohbeti kapat"): `chat.close`, its agent
    /// ends. `stop` once v2 asked "Durdur ve kapat" for a chat at work (the hub refuses to
    /// close one at work without it).
    Close { chat: String, stop: bool },
    /// Go on with this chat's interrupted turn (a row's "Devam et").
    Continue(String),
    /// Give the chat named `name` (the hub keeps names unique) the name `nickname`: the row
    /// menu's "Yeniden adlandır" (`assets/shell/rowmenu.js`), `chat.rename`.
    Rename { name: String, nickname: String },
    /// Delete the chat named this, after the page asked: the row menu's "Sil", `chat.forget`.
    Forget(String),
    /// Anything else: nothing to do yet.
    Nothing,
}

/// Reads a v2 message from the page (the `msg` of `shell.pageMsg {page: "v2"}`).
pub fn ask(m: &Value) -> Ask {
    let text = |v: &Value| {
        v.as_str()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    };
    match m["type"].as_str() {
        Some("areaMsg") if m["area"] == AREA => {
            let a = &m["msg"];
            match a["op"].as_str() {
                Some("show") => text(&a["chat"]).map_or(Ask::Nothing, Ask::Show),
                Some("newAgent") => Ask::NewAgent,
                Some("close") => text(&a["chat"]).map_or(Ask::Nothing, |chat| Ask::Close {
                    chat,
                    stop: a["stop"] == true,
                }),
                Some("rename") => match (text(&a["name"]), text(&a["nickname"])) {
                    (Some(name), Some(nickname)) => Ask::Rename { name, nickname },
                    _ => Ask::Nothing,
                },
                Some("forget") => text(&a["name"]).map_or(Ask::Nothing, Ask::Forget),
                Some("act") if a["act"] == "continue" => {
                    text(&a["chat"]).map_or(Ask::Nothing, Ask::Continue)
                }
                Some("newStart") => match text(&a["account"]) {
                    Some(account) => Ask::Start(Start {
                        account,
                        folder: text(&a["cwd"]),
                        prompt: text(&a["task"]),
                        nickname: text(&a["nickname"]),
                    }),
                    None => Ask::Nothing,
                },
                _ => Ask::Nothing,
            }
        }
        _ => Ask::Nothing,
    }
}

/// The new agent dialog's answer: started, or why not (`areaMsg {op: "newDone"}`).
pub fn new_done(error: Option<&str>) -> Value {
    match error {
        None => area_msg(json!({"op": "newDone", "ok": true})),
        Some(e) => area_msg(json!({"op": "newDone", "ok": false, "error": e})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str, raw: Value) -> Account {
        Account {
            id: id.into(),
            label: None,
            tool: None,
            raw,
        }
    }

    fn summary() -> Value {
        json!({"key": "hub:3", "window": "hub", "nickname": "Chat 3", "tool": "claude",
            "toolName": "Claude Code", "account": "work", "folder": "/w", "state": "running",
            "waitingPermission": false, "sleeping": false, "outcome": "working",
            "lastActivity": 1_700_000_000_000u64})
    }

    #[test]
    fn a_chat_row_has_what_v2s_list_reads() {
        let r = chat_row(&summary());
        assert_eq!(r["id"], "hub:3");
        assert_eq!(r["name"], "Chat 3");
        assert_eq!(r["state"], "running");
        assert_eq!(r["outcome"], "working");
        assert_eq!(r["last"], 1_700_000_000_000u64);
        assert_eq!(r["account"], "work");
        // Read without a check by v2 (Pano reads trail.length, the list the kids' counts).
        assert!(r["trail"].as_array().unwrap().is_empty());
        assert_eq!(
            (r["title"].as_str(), r["project"].as_str()),
            (Some(""), Some(""))
        );
        assert!(r["ask"].is_null() && r["live"].is_null());
        assert_eq!(r["resumable"], false);
        assert_eq!(r["subagents"], 0, "a count, falsy when there are none");
    }

    #[test]
    fn a_chat_kept_from_an_earlier_run_is_listed_as_sleeping() {
        let mut c = summary();
        c["state"] = json!("idle");
        c["sleeping"] = json!(true);
        let r = chat_row(&c);
        assert_eq!(r["state"], "sleeping");
        assert_eq!(r["resumable"], true);
    }

    #[test]
    fn a_chat_is_found_by_its_name() {
        let shell = Shell {
            chats: vec![summary()],
            ..Shell::default()
        };
        assert_eq!(shell.key_of("Chat 3").as_deref(), Some("hub:3"));
        assert_eq!(shell.key_of("Chat 4"), None);
    }

    #[test]
    fn the_state_draws_the_agents_area_with_the_chat_shown() {
        let shell = Shell {
            chats: vec![summary()],
            accounts: vec![account("work", json!({"signedIn": false}))],
            shown: Some("hub:3".into()),
        };
        let s = shell.state();
        assert_eq!(s["area"], AREA);
        assert!(s["drawn"].as_array().unwrap().contains(&json!(AREA)));
        assert_eq!(s["areaData"]["chat"], "hub:3");
        assert_eq!(s["areaData"]["route"], "chat");
        assert_eq!(s["chats"][0]["id"], "hub:3");
        assert_eq!(s["accounts"][0]["signedIn"], false);
        for key in [
            "panel",
            "page",
            "badges",
            "questions",
            "stats",
            "machines",
            "later",
            "memory",
            "jobs",
        ] {
            assert!(s.get(key).is_some(), "no {key}");
        }
        // A new root: no account yet, `claude` offered.
        let empty = Shell::default().state();
        assert_eq!(empty["accounts"][0]["id"], "claude");
        assert!(empty["areaData"]["chat"].is_null());
    }

    #[test]
    fn the_new_agent_dialog_offers_the_accounts_and_the_apps_folder() {
        let shell = Shell {
            accounts: vec![
                account("work", json!({})),
                account("home", json!({"signedIn": true})),
            ],
            ..Shell::default()
        };
        let d = shell.new_agent(Path::new("/w/proj"));
        assert_eq!(d["accounts"][0]["id"], "work");
        // Not reported: not read, so the dialog does not ask for a sign-in.
        assert_eq!(d["accounts"][0]["read"], false);
        assert_eq!(d["accounts"][1]["read"], true);
        assert_eq!(d["places"][0]["path"], "/w/proj");
        assert_eq!(d["places"][0]["name"], "proj");
    }

    #[test]
    fn the_pages_asks_are_read() {
        let area = |m: Value| json!({"type": "areaMsg", "area": AREA, "msg": m});
        assert_eq!(
            ask(&area(json!({"op": "show", "chat": "hub:2"}))),
            Ask::Show("hub:2".into())
        );
        assert_eq!(ask(&area(json!({"op": "newAgent"}))), Ask::NewAgent);
        assert_eq!(
            ask(&area(
                json!({"op": "newStart", "account": "work", "cwd": "/w",
                "task": " do it ", "nickname": "", "files": []})
            )),
            Ask::Start(Start {
                account: "work".into(),
                folder: Some("/w".into()),
                prompt: Some("do it".into()),
                nickname: None,
            })
        );
        assert_eq!(ask(&area(json!({"op": "newStart"}))), Ask::Nothing);
        assert_eq!(
            ask(&area(json!({"op": "close", "chat": "hub:2", "stop": true}))),
            Ask::Close {
                chat: "hub:2".into(),
                stop: true
            }
        );
        assert_eq!(
            ask(&area(json!({"op": "close", "chat": "hub:2"}))),
            Ask::Close {
                chat: "hub:2".into(),
                stop: false
            }
        );
        assert_eq!(
            ask(&area(
                json!({"op": "act", "act": "continue", "chat": "hub:2"})
            )),
            Ask::Continue("hub:2".into())
        );
        assert_eq!(
            ask(&area(
                json!({"op": "rename", "name": "Chat 2", "nickname": " yeni ad "})
            )),
            Ask::Rename {
                name: "Chat 2".into(),
                nickname: "yeni ad".into()
            }
        );
        assert_eq!(
            ask(&area(
                json!({"op": "rename", "name": "Chat 2", "nickname": "  "})
            )),
            Ask::Nothing
        );
        assert_eq!(
            ask(&area(json!({"op": "forget", "name": "Chat 2"}))),
            Ask::Forget("Chat 2".into())
        );
        // Not bound yet (and hidden on the page, `assets/shell/app.css`).
        assert_eq!(
            ask(&area(
                json!({"op": "act", "act": "handover", "chat": "hub:2"})
            )),
            Ask::Nothing
        );
        assert_eq!(
            ask(&area(json!({"op": "frame", "chat": "hub:2"}))),
            Ask::Nothing
        );
        assert_eq!(
            ask(&json!({"type": "areaMsg", "area": "isler", "msg": {"op": "show"}})),
            Ask::Nothing
        );
        assert_eq!(ask(&json!({"type": "timing", "painted": 3})), Ask::Nothing);
        assert_eq!(new_done(None)["msg"]["ok"], true);
        assert_eq!(new_done(Some("no"))["msg"]["error"], "no");
    }
}
