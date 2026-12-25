//! What v2's shell page draws, built from the hub's data, and what it asks for, read back
//! (moved from faustian-app's `shell_state`).
//!
//! The page (v2's `shell.js` and its areas, through the host's shell compat script) draws one
//! `state` message with every top-level key it reads (v2's `extension/shell/window.js`
//! `refresh` and `shellSummary`); here only the agents area (`ajanlar`) has data. Its rows are
//! faustiand's `chats.list` / `chat.list` summaries; its accounts `accounts.list`'s rows.
//!
//! What the page asks comes as v2 messages (`shell.pageMsg {page: "v2", msg}`): the agents area's
//! `areaMsg {area: "ajanlar", msg: {op, …}}` and the pano's `openChat` / `newChat` (bridge rows
//! of their own). [`ask`] reads the ones carried out.

use serde_json::{Value, json};

/// The agents area: the only area drawn so far.
pub const AREA: &str = "ajanlar";

/// The colour of a chat or account row that has none of its own (v2's claude colour).
const CLAUDE_COLOR: &str = "#d97757";

/// An account as `accounts.list` gives it: its id (what `agent.start {account}` takes), the
/// name the user gave it, its sign-in when the hub says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub label: Option<String>,
    pub signed_in: Option<bool>,
}

impl Account {
    /// An `accounts.list` row (`{id, label?, signedIn?, …}`); a row with neither an id nor a
    /// label is none.
    pub fn of(row: &Value) -> Option<Account> {
        let s = |k: &str| row[k].as_str().map(str::to_string);
        let label = s("label");
        Some(Account {
            id: s("id").or_else(|| label.clone())?,
            label,
            signed_in: row["signedIn"].as_bool(),
        })
    }

    /// The rows of an `accounts.list` answer (`{accounts: [...]}` or the array itself).
    pub fn list(answer: &Value) -> Vec<Account> {
        answer
            .get("accounts")
            .and_then(Value::as_array)
            .or_else(|| answer.as_array())
            .into_iter()
            .flatten()
            .filter_map(Account::of)
            .collect()
    }
}

/// The shell's data: the hub's chats and accounts, and the chat shown.
#[derive(Debug, Default, Clone)]
pub struct Shell {
    /// `chats.list` / `chat.list` rows (faustiand's ChatSummary).
    pub chats: Vec<Value>,
    pub accounts: Vec<Account>,
    /// The chat shown in the agents area's middle column.
    pub shown: Option<String>,
    /// Where the page finds the tools' logos (v2's state `logoBase`; the host serves them).
    pub logo_base: String,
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
        "subagents": [],
        "live": null,
        "ask": null,
        "under": "",
        "orphan": false,
        "kids": 0,
        "kidsWaiting": 0,
        "kidsRunning": 0,
    })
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
                a.signed_in,
            )
        })
        .collect();
    if out.is_empty() {
        out.push(("claude".into(), "claude".into(), None));
    }
    out
}

impl Shell {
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
            "logoBase": self.logo_base,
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
    pub fn new_agent(&self, folder: &str) -> Value {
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
        let path = folder.to_string();
        let name = folder
            .trim_end_matches(['/', '\\'])
            .rsplit(['/', '\\'])
            .next()
            .filter(|n| !n.is_empty())
            .unwrap_or(folder)
            .to_string();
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
