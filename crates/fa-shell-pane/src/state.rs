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
//! of their own). [`ask`] reads the ones carried out. v2's page has no rename or delete; `rename
//! {chat | name, nickname}` and `forget {chat | name}` are read too, as the host's row menu
//! (`assets/shell/rowmenu.js`) sends them.

use std::sync::atomic::{AtomicBool, Ordering};

pub use fa_chat_pane::outcome::Lang;
use jiff::{Timestamp, tz::TimeZone};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// The language of the words this pane writes into the shell page (a row with no message, a
/// permission that waits, an account that is signed out, the dialog's "busy"): the app gives
/// the shell page's once, when it starts. Turkish until then, as v2's shell page is.
pub fn set_language(lang: Lang) {
    ENGLISH.store(lang == Lang::En, Ordering::Relaxed);
}

/// The language of this pane's words.
pub fn language() -> Lang {
    if ENGLISH.load(Ordering::Relaxed) {
        Lang::En
    } else {
        Lang::Tr
    }
}

/// `tr` or `en`, by [`language`].
pub(crate) fn say(tr: &'static str, en: &'static str) -> &'static str {
    if language() == Lang::Tr { tr } else { en }
}

/// The agents area: the only area drawn so far.
pub const AREA: &str = "ajanlar";

/// The colour of a chat or account row that has none of its own (v2's claude colour).
const CLAUDE_COLOR: &str = "#d97757";

/// An account as `accounts.list` gives it: its id (what `agent.start {account}` takes), the
/// name the user gave it, its sign-in and its tool when the hub says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Account {
    pub id: String,
    pub label: Option<String>,
    /// `signedIn`: false when the account's folder on the hub's root has no sign-in.
    pub signed_in: Option<bool>,
    /// `tool` (`claude`, …).
    pub tool: Option<String>,
    /// `toolName`: its tool as the user reads it ("Codex"), as the hub names it.
    pub tool_name: Option<String>,
    /// `signIn {command, then}` for one signed out: the command to paste into a terminal, and
    /// what to type in the tool once it opens (`/login`; none when it opens its sign-in by itself).
    pub sign_in: Option<Value>,
    /// `plan`: the sign-in's plan ("Claude Max"), when the hub can tell; else how its agents
    /// last said it is signed in ([`signed_in_as`]).
    pub plan: Option<String>,
    /// `running`: how many of its open chats are at work (starting, running, permission).
    pub running: u64,
    /// `models: [{value, name}]`, `model`: the models its agents offered last and the one they
    /// were on (`""`: none known); `levels`, `level` the same for the reasoning effort.
    pub models: Vec<Value>,
    pub model: String,
    pub levels: Vec<Value>,
    pub level: String,
    /// `limit`: its last turn to end stopped at its usage limit, which has not opened since;
    /// `resetsAt` (ms) when its agent said when it opens.
    pub limit: bool,
    pub resets_at: Option<i64>,
    /// `rateLimit {status, type?, utilization?, resetsAt?, seenAt, windows?}`: what its agents
    /// last said of its rate limit (none read from the service; `allowed` again, without
    /// `utilization`, once its reset has passed). `windows {<type>: {utilization?, resetsAt?,
    /// status?}}`: each window its agents said, emptied on its own once its reset has passed.
    pub rate_limit: Option<Value>,
    /// `usage [{name: win5h | winWeek, group?, percent, resetsAt}]`: its limits as its agents
    /// last said them, as the hub lists them for Faustian 2's bars (the five-hour window first,
    /// then the week, then a model's week, `group` its model); none until its agents say a use.
    /// The bars are read from it alone ([`Account::usage`]).
    pub usage: Vec<Value>,
    /// `defaultModel`: the model its new chats start on when they ask for none (its card's, set
    /// in the settings' "Hesap başına varsayılan model"); none: the tool's own.
    pub default_model: Option<String>,
    /// `quotaWarn {at, name, group?, percent, resetsAt}` (srgfc4's): the window past the
    /// highest share of `accounts.quotaWarn` it passed; none while no use past one was said.
    pub quota_warn: Option<Value>,
}

/// A `[{value, name}]` list of choices: those with a string value (named by it when nameless).
fn choices(list: &Value) -> Vec<Value> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let value = c["value"].as_str()?;
            let name = c["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or(value);
            Some(json!({ "value": value, "name": name }))
        })
        .collect()
}

/// How an account's agents last said it is signed in (`auth {kind, label}`, faustiand #587), as
/// the dialog's card says it beside the name where the hub has no `plan`: the adapter's own
/// words for a sign-in ("Claude Max"), "API anahtarı" for a key; none while it is not signed in
/// (the card says that) or the agents have not said.
fn signed_in_as(auth: &Value) -> Option<String> {
    let label = auth["label"]
        .as_str()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string);
    // An e-mail never goes to the page (v2's rule): a label with one is not said.
    let label = label.filter(|l| !l.contains('@'));
    match auth["kind"].as_str()? {
        "api_key" => Some(say("API anahtarı", "API key").into()),
        "account" | "gateway" | "external" => label,
        _ => None,
    }
}

impl Account {
    /// An `accounts.list` row (`{id, label?, tool?, signedIn?, …}`); a row with neither an id
    /// nor a label is none.
    pub fn of(row: &Value) -> Option<Account> {
        let s = |k: &str| row[k].as_str().map(str::to_string);
        let label = s("label");
        Some(Account {
            id: s("id").or_else(|| label.clone())?,
            label,
            signed_in: row["signedIn"].as_bool(),
            tool: s("tool").filter(|t| !t.is_empty()),
            tool_name: s("toolName").filter(|t| !t.trim().is_empty()),
            sign_in: row.get("signIn").filter(|v| v.is_object()).cloned(),
            plan: s("plan")
                .filter(|p| !p.trim().is_empty())
                .or_else(|| signed_in_as(&row["auth"])),
            running: row["running"].as_u64().unwrap_or(0),
            // "Varsayılan model" for the one the agent picks itself ("Default (recommended)").
            models: choices(&row["models"])
                .into_iter()
                .map(|mut c| {
                    let value = c["value"].as_str().unwrap_or("").to_string();
                    let name = c["name"].as_str().unwrap_or("").to_string();
                    c["name"] = json!(fa_chat_pane::notice::model_name(language(), &value, &name));
                    c
                })
                .collect(),
            model: s("model").unwrap_or_default(),
            // The reasoning efforts in the user's language ("yüksek"; the agent says "High").
            levels: choices(&row["levels"])
                .into_iter()
                .map(|mut c| {
                    let value = c["value"].as_str().unwrap_or("").to_string();
                    let name = c["name"].as_str().unwrap_or("").to_string();
                    c["name"] = json!(fa_chat_pane::notice::effort_name(language(), &value, &name));
                    c
                })
                .collect(),
            level: s("level").unwrap_or_default(),
            limit: row["limit"] == true,
            resets_at: row["resetsAt"].as_i64().filter(|_| row["limit"] == true),
            rate_limit: row
                .get("rateLimit")
                .filter(|r| r["status"].is_string())
                .cloned(),
            usage: row["usage"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|w| w["percent"].as_f64().is_some_and(f64::is_finite))
                .cloned()
                .collect(),
            default_model: s("defaultModel").filter(|m| !m.is_empty()),
            quota_warn: row
                .get("quotaWarn")
                .filter(|w| w["percent"].as_f64().is_some_and(f64::is_finite))
                .cloned(),
        })
    }

    /// At its usage limit: its last turn stopped there, or its agents said the rate limit
    /// refuses (`rateLimit.status: "rejected"`).
    pub fn full(&self) -> bool {
        self.limit
            || self
                .rate_limit
                .as_ref()
                .is_some_and(|r| r["status"] == "rejected")
    }

    /// When its usage limit opens (ms), as its agent said: the stopped turn's, else the rate
    /// limit's; none while it is not full.
    pub fn opens(&self) -> Option<i64> {
        if !self.full() {
            return None;
        }
        self.resets_at.or_else(|| {
            self.rate_limit
                .as_ref()
                .and_then(|r| r["resetsAt"].as_i64())
        })
    }

    /// The use its agents last said, as the hub lists it (`usage`, Faustian 2's bars): `{h5,
    /// week, windows, usageSeen}`, the percent used of the five-hour window and of the week, a
    /// model's own windows (`windows: [{name, group, percent, resetsAt}]`, "Opus" for the week's
    /// limit of Opus), and when its agents said it (`rateLimit.seenAt`, ms). A window not said is
    /// null: its bar says the use is not known; none is guessed from another.
    pub fn usage(&self) -> Value {
        let mut out = json!({ "h5": null, "week": null, "windows": [], "usageSeen": null });
        if self.usage.is_empty() {
            return out;
        }
        let percent = |w: &Value| {
            let p = w["percent"].as_f64().unwrap_or(0.0);
            json!(p.round().clamp(0.0, 999.0) as u64)
        };
        let mut models = Vec::new();
        for w in &self.usage {
            let key = match w["name"].as_str() {
                Some("win5h") => "h5",
                Some("winWeek") => "week",
                _ => continue,
            };
            match w["group"].as_str().filter(|g| !g.is_empty()) {
                Some(group) => models.push(json!({
                    "name": w["name"], "group": group, "percent": percent(w),
                    "resetsAt": w["resetsAt"],
                })),
                None if out[key].is_null() => out[key] = percent(w),
                None => {}
            }
        }
        if out["h5"].is_null() && out["week"].is_null() && models.is_empty() {
            return out;
        }
        out["windows"] = json!(models);
        out["usageSeen"] = self
            .rate_limit
            .as_ref()
            .map_or(Value::Null, |r| r["seenAt"].clone());
        out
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
#[derive(Debug, Clone)]
pub struct Shell {
    /// `chats.list` / `chat.list` rows (faustiand's ChatSummary).
    pub chats: Vec<Value>,
    pub accounts: Vec<Account>,
    /// The chat shown in the agents area's middle column.
    pub shown: Option<String>,
    /// Where the page finds the tools' logos (v2's state `logoBase`; the host serves them).
    pub logo_base: String,
    /// The agents area's view (v2's `areaData.route`): the chats, or the closed ones.
    pub route: Route,
    /// `chats.history` rows (closed chats, newest first), as last fetched.
    pub history: Vec<Value>,
    /// The closed chat picked in the history (its key).
    pub pick: Option<String>,
    /// The history's period in days (v2's 1, 7 or 30).
    pub days: u32,
    /// `usage.history` for [`Shell::days`] once it answered (what each account spent per day,
    /// the turns and chats): the history's figures; none before it answers or when it fails.
    pub usage: Option<Value>,
    /// What the history's search box asks for now (`historySearch`, trimmed; empty: nothing).
    pub search: String,
    /// What `chats.search` found for [`Shell::search`] once it answered: the closed chats, each
    /// `{id, where, snippet}` ([`found_row`]); none before it answers.
    pub found: Option<Vec<Value>>,
    /// The shown chat's right panel (v2's `areaData.detail`, [`detail`]); null until read.
    pub detail: Value,
    /// `places.list`'s folders as the new agent dialog lists them ([`hub_places`]), as last read.
    pub places: Vec<Value>,
    /// The accounts view's ([`Route::Accounts`]).
    pub accounts_view: AccountsView,
    /// The projects view's ([`Route::Projects`]).
    pub projects: Projects,
    /// The settings' ([`Route::Settings`]).
    pub settings: SettingsView,
    /// The review's ([`Route::Review`]).
    pub review: ReviewView,
    /// Bekleyenler's ([`Route::Pending`]): the decisions being written, and why the last one
    /// was refused.
    pub pending: PendingView,
    /// Chats in panes (the window's ⌘\\, two to [`MAX_PANES`]): in their order, the one at work
    /// and how they are laid out (`areaData.panes`); none with one chat.
    pub panes: Option<Panes>,
    /// Folders picked in the dialog that are in a git repository (the host looked): v2 offers a
    /// new worktree in them though the hub does not list them.
    pub git_picked: Vec<String>,
    /// Folders picked in the dialog with their real paths (links resolved, as git names the
    /// repository of the hub's worktrees), where the host gave one: a picked folder's standing
    /// worktrees are found by either.
    pub real_paths: Vec<(String, String)>,
    /// `places.list`'s worktrees, the ones the hub made for chats (`{folder, branch, repo, …}`),
    /// as last read: a chat working in one shows its repository and branch.
    pub worktrees: Vec<Value>,
    /// This computer's name ([`machine_name`]): v2's `machines.here`, "Bu <name>" in the new
    /// agent dialog; empty when not known ("Bu bilgisayar").
    pub here: String,
    /// What this computer still lacks to run an agent ([`setup_of`]), as last read: the app's
    /// own first screen says it before how to sign in.
    pub setup: Vec<Value>,
    /// The projects agents made that the user is told of ([`made_by_agent`]), oldest first,
    /// until each is opened, closed or deleted; at most [`MADE_MAX`]. Each gets `dir` (where its
    /// files are, from `project.snapshot`) once read, `deleting` while its "Sil" waits for the
    /// hub, and `error` (why it was not deleted) after a refusal.
    pub made: Vec<Value>,
    /// The shown chat's MCP servers (98k3ly: the head's "MCP N" chip and its panel).
    pub mcp: McpView,
}

/// The shown chat's MCP servers as the head's "MCP N" chip and its panel have them (98k3ly,
/// `assets/shell/mcp.js`; `areaData.mcp`): `chat.mcp`'s answer for [`McpView::chat`], read when
/// the chat is shown, when its state changes (a choice waiting for its turn goes to its agent
/// then, and it starts again), when the hub says its choices changed (`chat.mcpChanged`) and
/// when a server's settings did (`mcpServers.changed`).
#[derive(Debug, Clone, Default)]
pub struct McpView {
    /// Whose servers [`McpView::data`] are (a key); none before the first reading.
    pub chat: Option<String>,
    /// `chat.mcp`'s answer: `{chat, servers, agent, reloads, pending, waitsFor?}`; null until
    /// read, and when the reading failed.
    pub data: Value,
    /// Why the last reading failed.
    pub error: Option<String>,
    /// The chat's state when it was read: another one reads it again.
    pub at: Value,
    /// Read again at the next step whatever its state (the hub said it changed).
    pub due: bool,
    /// The choice on its way (`chat.mcpSet`): `{key, on}`, or `{refresh: true}` for "Araçları
    /// yenile" (`chat.mcpRefresh`); none.
    pub busy: Option<Value>,
    /// What came of the last one: `{key, on, applies}` (now, waits, next, same), `{refresh:
    /// true, queued}`, or `{key?, refresh?, error}` with why the hub refused it; none.
    pub note: Option<Value>,
}

impl McpView {
    /// `areaData.mcp`: the panel's data while it is `shown`'s, else null.
    pub fn data(&self, shown: Option<&str>) -> Value {
        if shown.is_none() || self.chat.as_deref() != shown {
            return Value::Null;
        }
        let d = &self.data;
        json!({
            "chat": self.chat,
            "servers": if d["servers"].is_array() { d["servers"].clone() } else { Value::Null },
            "agent": d["agent"],
            "reloads": d["reloads"],
            "pending": d["pending"],
            "waitsFor": d["waitsFor"],
            "busy": self.busy,
            "note": self.note,
            "error": self.error,
        })
    }
}

impl Default for Shell {
    fn default() -> Self {
        Shell {
            chats: Vec::new(),
            accounts: Vec::new(),
            shown: None,
            logo_base: String::new(),
            route: Route::Chat,
            history: Vec::new(),
            pick: None,
            days: 7,
            usage: None,
            search: String::new(),
            found: None,
            detail: Value::Null,
            places: Vec::new(),
            accounts_view: AccountsView::default(),
            projects: Projects::default(),
            settings: SettingsView::default(),
            review: ReviewView::default(),
            pending: PendingView::default(),
            panes: None,
            git_picked: Vec::new(),
            real_paths: Vec::new(),
            worktrees: Vec::new(),
            here: String::new(),
            setup: Vec::new(),
            made: Vec::new(),
            mcp: McpView::default(),
        }
    }
}

/// The `setup` rows of an `accounts.list` answer (`[{what, command?, url?}]`: `node`,
/// `adapter`, `claude`, in the order to install them), as the page gets them: a row whose
/// `what` is not one of these is left out, and only the text fields are kept. None from a hub
/// that does not say.
pub fn setup_of(answer: &Value) -> Vec<Value> {
    answer["setup"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| matches!(n["what"].as_str(), Some("node" | "adapter" | "claude")))
        .take(3)
        .map(|n| {
            let mut row = json!({ "what": n["what"] });
            for k in ["command", "url"] {
                if let Some(v) = n[k].as_str().filter(|v| !v.trim().is_empty()) {
                    row[k] = json!(v);
                }
            }
            row
        })
        .collect()
}

/// A chat's mark (the hub's `chat.flag {flag}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    /// "Takip et".
    Starred,
    /// "Önemli".
    Important,
}

impl Flag {
    /// Its name, as v2 and the hub write it.
    pub fn name(self) -> &'static str {
        match self {
            Flag::Starred => "starred",
            Flag::Important => "important",
        }
    }
}

/// The agents area's view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The open chats, one shown (v2's `chat`).
    Chat,
    /// The closed chats (v2's `history`, 12-gecmis.html).
    History,
    /// The projects and their work items (design/'s `projeler`), beside the rail.
    Projects,
    /// The accounts (design/'s `hesaplar`), beside the rail: each one's state and use, and
    /// "Hesap ekle".
    Accounts,
    /// The settings (design/'s `ayarlar`), beside the rail, opened from the rail's gear or ⌘,:
    /// so far "Ajanlar arası erişim", whom agents may reach and the chats allowed for good.
    Settings,
    /// The review (v2's `review`): the open chats whose agents changed files, one of them with
    /// its changes line by line, its test commands and the notes left on its lines.
    Review,
    /// Bekleyenler (design/'s `bekleyenler`, ⌘I), beside the rail: the permission questions the
    /// open chats wait on and the questions work items' agents asked (`ITEM: ask`), oldest
    /// first, each answered there (a permission as on its card in the chat).
    Pending,
}

/// Bekleyenler's own ([`Route::Pending`]). Its list is the chats' rows ([`pending_of`]); here
/// only what the page cannot read from them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PendingView {
    /// The questions whose answer is on its way, by their row's key ([`pending_key`]): each
    /// one's row says so and waits, a permission until the hub's chats list no longer has it
    /// open, an item's question until `item.answer` answered.
    pub writing: Vec<String>,
    /// The last refused answer: `{item, error}`, `item` the row's key.
    pub note: Option<Value>,
}

/// A Bekleyenler row's key: a permission question's `item`, an item's question
/// `q:<project>:<item>` (pending.js's `keyOf`; an item's id may be a permission's).
pub fn pending_key(project: &str, item: &str) -> String {
    format!("q:{project}:{item}")
}

/// The most an answer to an item's question may be, in UTF-16 units as v2's page counts
/// (`m.text.length <= 4000`): a longer one is not sent.
pub const ITEM_ANSWER_MAX: usize = 4000;

/// What waits on the user, as Bekleyenler lists it, oldest first (`askedAt`).
///
/// The permission questions the open chats wait on: each one's chat (`chat`, `name`,
/// `project`), the question (`item`, `title`, `detail`, `toolKind`, `askedAt`, `options`; a hub
/// card's `code` too, its title and option names in the user's words), whether its answer is on
/// its way (`writing`) and why the last answer to it was refused (`error`). A row whose question
/// has no option to answer with is not listed.
///
/// The questions work items' agents asked (`ITEM: ask`, the item's `runtime.question` in its
/// project's `project.snapshot`, `projects`), as v2's `questions` has them: `kind: "question"`,
/// the project (`project`, `projectTitle`), the item (`item`, `title`), the question (`text`,
/// `askedAt`, none unless a number, as v2's `Number(q.at) || null`), the chat of the item's last worker (`chat` when it is open, else none; `name`),
/// `writing` and `error`. An item that could not be read (`error`) is not listed.
pub fn pending_of(rows: &[Value], view: &PendingView, projects: &[(String, Value)]) -> Vec<Value> {
    let mut list: Vec<Value> = rows
        .iter()
        .filter_map(|c| {
            let p = &c["permission"];
            let item = p["item"].as_str().filter(|i| !i.is_empty())?;
            // A card of the hub's own (`reach_ask`, `more_items`): its question and answers in
            // the user's words, as the chat's card says them (fa-chat-pane's notice words); the
            // hub's English title and names when they are not known there.
            let code = p["code"]
                .as_str()
                .filter(|c| matches!(*c, "reach_ask" | "more_items"))
                .unwrap_or("");
            let lang = language();
            let title = Some(code)
                .filter(|c| !c.is_empty())
                .and_then(|c| fa_chat_pane::notice::words_in(lang, c, &p["args"]))
                .map_or_else(|| p["title"].clone(), Value::from);
            let options: Vec<Value> = p["options"]
                .as_array()?
                .iter()
                .filter(|o| o["id"].is_string() && o["kind"].is_string())
                .map(|o| {
                    let kind = o["kind"].as_str().unwrap_or("");
                    let name = fa_chat_pane::notice::reach_option_in(lang, code, kind)
                        .map_or_else(|| o["name"].clone(), Value::from);
                    json!({"id": o["id"], "name": name, "kind": o["kind"]})
                })
                .collect();
            if options.is_empty() {
                return None;
            }
            let error = view
                .note
                .as_ref()
                .filter(|n| n["item"] == item)
                .map_or(Value::Null, |n| n["error"].clone());
            let mut row = json!({
                "chat": c["key"], "name": c["nickname"], "project": c["project"],
                "item": item, "title": title, "detail": p["detail"],
                "toolKind": p["toolKind"], "askedAt": p["askedAt"], "options": options,
                "writing": view.writing.iter().any(|w| w == item), "error": error,
            });
            if !code.is_empty() {
                row["code"] = json!(code);
            }
            Some(row)
        })
        .collect();
    let cut =
        |v: &Value, n: usize| -> String { v.as_str().unwrap_or("").chars().take(n).collect() };
    for (id, snap) in projects {
        let project_title = cut(snap.get("title").unwrap_or(&json!(id)), 40);
        for it in snap["items"].as_array().into_iter().flatten() {
            let q = &it["runtime"]["question"];
            let (Some(item), Some(text)) = (
                it["id"].as_str(),
                q["text"].as_str().filter(|t| !t.is_empty()),
            ) else {
                continue;
            };
            // v2: `if (… || it.error) continue`.
            let e = &it["error"];
            if !(e.is_null() || *e == false || *e == "" || *e == 0) {
                continue;
            }
            let mut ran = it["runtime"]["chats"].as_array().into_iter().flatten();
            let worker = ran.rfind(|c| c["role"] == "worker");
            let open = worker
                .and_then(|w| w["chat"].as_str())
                .and_then(|k| rows.iter().find(|c| c["key"] == k));
            let name = match open {
                Some(c) => c["nickname"].clone(),
                None => json!(cut(worker.map_or(&Value::Null, |w| &w["nickname"]), 40)),
            };
            let key = pending_key(id, item);
            let error = view
                .note
                .as_ref()
                .filter(|n| n["item"] == key.as_str())
                .map_or(Value::Null, |n| n["error"].clone());
            list.push(json!({
                "kind": "question", "chat": open.map_or(Value::Null, |c| c["key"].clone()),
                "name": name, "project": id, "projectTitle": project_title, "item": item,
                "title": cut(&it["title"], 120), "text": text.chars().take(400).collect::<String>(),
                "askedAt": q["at"].as_u64().map_or(Value::Null, Value::from),
                "writing": view.writing.contains(&key), "error": error,
            }));
        }
    }
    list.sort_by_key(|q| q["askedAt"].as_u64().unwrap_or(u64::MAX));
    list
}

/// The review's own ([`Route::Review`]): the chat picked in its queue, and what each open chat
/// changed as last read (`chat.page`'s diffs and commands, [`review_of`]) with the
/// `lastActivity` it was read at: a chat is read again when it did something since.
#[derive(Debug, Clone, Default)]
pub struct ReviewView {
    /// The chat picked (`route: "review", chat`); the queue's first when none, or when it left.
    pub pick: Option<String>,
    /// `(chat, lastActivity, review_of)` for each open chat read.
    pub read: Vec<(String, u64, Value)>,
    /// `project.snapshot` of the projects the review reads (the open chats' first), by id: a chat
    /// an item's agent works in (its `runtime.chats[].chat`) is reviewed as that item.
    pub projects: Vec<(String, Value)>,
    /// The folders the open chats worked in when the review last asked for their projects.
    pub asked: Vec<String>,
    /// The chat whose item is being accepted or reopened; the page waits for it.
    pub deciding: Option<String>,
    /// Why the last decision was not written: `{chat, text}` (the hub's words).
    pub note: Option<Value>,
}

impl ReviewView {
    /// The work item a chat's agent works on, as its project's snapshot has it: the project's
    /// id and title and the item. The one the chat started on last when it worked on more.
    pub fn item_of(&self, chat: &str) -> Option<(&str, &str, &Value)> {
        let mut best: Option<(u64, (&str, &str, &Value))> = None;
        for (id, snap) in &self.projects {
            let title = snap["title"].as_str().unwrap_or(id);
            for item in snap["items"].as_array().into_iter().flatten() {
                let ran = item["runtime"]["chats"].as_array().into_iter().flatten();
                for c in ran.filter(|c| c["chat"] == chat) {
                    let at = c["started"].as_u64().unwrap_or(0);
                    if best.as_ref().is_none_or(|(b, _)| at >= *b) {
                        best = Some((at, (id.as_str(), title, item)));
                    }
                }
            }
        }
        best.map(|(_, found)| found)
    }
}

/// The settings' own (`areaData.settings`): the hub's reach setting as `reach.get` gives it
/// (`{reach, always, chats}`), why it could not be read, the change on its way and what the
/// last one said.
#[derive(Debug, Clone, Default)]
pub struct SettingsView {
    /// `reach.get`'s answer once it came.
    pub reach: Option<Value>,
    /// The hub's words when it could not give it.
    pub error: Option<String>,
    /// The change on its way: `{reach}` (`reach.set`) or `{unlink: [a, b]}` (`reach.unlink`);
    /// the page waits for it.
    pub busy: Option<Value>,
    /// What the last change said: `{removed: [a, b]}`, `{model: id}` (an account's default
    /// model written), or `{error}` when it was refused, until another is made or the settings
    /// open again.
    pub note: Option<Value>,
    /// "MCP istemcileri": `mcpClients.list`'s answer once it came (`{clients}`), never a token.
    pub clients: Option<Value>,
    /// The hub's words when it could not give them.
    pub clients_error: Option<String>,
    /// The client change on its way: `{add: name}`, `{grants: id}` or `{remove: id}`; the
    /// section waits for it.
    pub clients_busy: Option<Value>,
    /// What the last client change said: `{removed: name}`, `{saved: id}`, or `{error}` (with
    /// `add` when connecting failed).
    pub clients_note: Option<Value>,
    /// The client just connected, as `mcpClients.add` answered (`{id, name, token, command,
    /// args}`): its token shown this once, until the user closes it or the settings are left.
    pub connected: Option<Value>,
    /// "Biten maddenin sohbeti kapansın" (v2's `faustian.projects.closeFinishedChats`): the
    /// limit registry's `projects.closeFinishedChats` as `limits.list` gives it (on or off),
    /// once it came.
    pub close_finished: Option<bool>,
    /// The hub's words when it could not be read.
    pub close_error: Option<String>,
    /// Görünüm's "Yazı boyutu": the limit registry's `ui.fontSize` (px) as `limits.list` gives
    /// it, once it came; the whole app is drawn at it (the window is told, `App::FontSize`).
    pub font_size: Option<i64>,
    /// "MCP sunucuları" (98k3ly): `mcpServers.list`'s answer once it came (`{servers}`), never a
    /// key's value.
    pub servers: Option<Value>,
    /// The hub's words when it could not give them.
    pub servers_error: Option<String>,
    /// The server change on its way: `{key}` (`mcpServers.set`), `{add: name}` or `{remove:
    /// key}`; the section waits for it. Never what a server was added with.
    pub servers_busy: Option<Value>,
    /// What the last server change said: `{added: name}`, `{removed: name}`, or `{error}` (with
    /// `add` when adding failed).
    pub servers_note: Option<Value>,
    /// The projects' folders the list was read with: "Sunucu ekle"'s "Nerede" offers them.
    pub servers_folders: Vec<String>,
}

/// "Yazı boyutu"'s range in the settings (design/: a slider from 12 to 18 px) and the size the
/// app is drawn at until the hub said it (the registry's default).
pub const FONT_SIZE_MIN: i64 = 12;
/// See [`FONT_SIZE_MIN`].
pub const FONT_SIZE_MAX: i64 = 18;
/// See [`FONT_SIZE_MIN`].
pub const FONT_SIZE_DEFAULT: i64 = 13;

/// A `ui.fontSize` row's size (`limits.list` / `limits.set`): its one part's value.
pub fn font_size_of(row: &Value) -> Option<i64> {
    row["parts"][0]["value"].as_i64()
}

/// Whether a `projects.closeFinishedChats` row of `limits.list` / `limits.set` is on: its one
/// choice part's value, 1 for "on" (its `choices` are `["off", "on"]`).
pub fn close_finished_of(row: &Value) -> Option<bool> {
    row["parts"][0]["value"].as_i64().map(|v| v == 1)
}

impl SettingsView {
    /// The settings as the page reads them (`areaData.settings`): `reach` null until the hub
    /// answered; `accounts`, for "Hesap başına varsayılan model", each Claude account's id, name,
    /// `defaultModel` (null: the tool's own), the models its agents offered last and the one
    /// they were on.
    pub fn data(&self, accounts: &[Account]) -> Value {
        let server_accounts: Vec<Value> = accounts
            .iter()
            .map(|a| json!({ "id": a.id, "label": a.label.as_deref().unwrap_or(&a.id), "tool": a.tool }))
            .collect();
        let accounts: Vec<Value> = accounts
            .iter()
            .filter(|a| a.tool.as_deref().is_none_or(|t| t == "claude"))
            .map(|a| {
                json!({
                    "id": a.id, "label": a.label.as_deref().unwrap_or(&a.id),
                    "defaultModel": a.default_model, "models": a.models, "model": a.model,
                })
            })
            .collect();
        json!({
            "reach": self.reach,
            "error": self.error,
            "busy": self.busy,
            "note": self.note,
            "accounts": accounts,
            "clients": self.clients,
            "clientsError": self.clients_error,
            "clientsBusy": self.clients_busy,
            "clientsNote": self.clients_note,
            "connected": self.connected,
            "closeFinished": self.close_finished,
            "closeError": self.close_error,
            "fontSize": self.font_size,
            "servers": self.servers,
            "serversError": self.servers_error,
            "serversBusy": self.servers_busy,
            "serversNote": self.servers_note,
            "serverFolders": self.servers_folders,
            // "MCP sunucuları"'s account chips: every account, of any tool.
            "serverAccounts": server_accounts,
        })
    }
}

/// The accounts view's own (`areaData.accountsView`): an account being added (`accounts.add`
/// is out), the one added last (its id), or why it was not; an account being removed
/// (`accounts.remove` is out, its id), the one removed last and where its folder went in the
/// data root (`trash`, none when it had no folder), or why it was not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountsView {
    pub adding: bool,
    pub added: Option<String>,
    pub error: Option<String>,
    pub removing: Option<String>,
    pub removed: Option<String>,
    pub trash: Option<String>,
    pub remove_error: Option<String>,
}

/// The projects view's data: the hub's projects (`project.list`), the one picked and its work
/// items as the hub keeps them (`project.snapshot`), or why they could not be read.
#[derive(Debug, Clone, Default)]
pub struct Projects {
    /// `project.list`'s answer once it came (`{id, title, folder, items, progress}` each).
    pub list: Option<Vec<Value>>,
    /// The project shown (its id).
    pub pick: Option<String>,
    /// `project.snapshot` of [`Projects::pick`] once it came (`{id, title, folder, rootId,
    /// items: [...]}`, the items flat, each with its parent and order).
    pub snapshot: Option<Value>,
    /// The hub's words when it could not give them (a hub without the projects service).
    pub error: Option<String>,
    /// The item whose status is being written (the detail's buttons wait).
    pub writing: Option<String>,
    /// Why the last status written was refused: `{item, text}` (the item changed meanwhile, or
    /// the hub's words), until another is written or another project is shown. An item's
    /// settings refused (`item.set`) say each one by its field too (`fields {model: …}`).
    pub note: Option<Value>,
    /// The settings `item.set` refused, by field ([`item_set_fields_refused`]), until its
    /// answer makes them [`Projects::note`]'s `fields`.
    pub refused_fields: Option<Value>,
    /// The id of the item made last (`items.create`'s answer): the page picks it once the
    /// project read again has it.
    pub made: Option<String>,
    /// The folder picked for a new project ("Klasör seç…"), until it is made.
    pub folder: Option<String>,
    /// A new project is being made (`project.create` sent, not answered).
    pub creating: bool,
    /// How many `project.create` answers came: the page knows its own was answered (made or
    /// not) though the state said in between was drawn with the answer's.
    pub create_answers: u32,
    /// Why the last new project was not made, in the user's language where the pane has
    /// words for it.
    pub create_note: Option<String>,
    /// The project already in the folder the last new one was asked for (`project_exists`'s
    /// `id`): the page offers to open it when it is on the list.
    pub create_exists: Option<String>,
    /// The project made last: `{id, title, restored}` (v2's "… projesi hazır.", or its
    /// "olduğu gibi geri geldi" for one taken off the list before).
    pub created: Option<Value>,
    /// The draft versions of each item asked about (`(project, item)`: `plan.versions`, kept
    /// as the hub answers).
    pub plans: BTreeMap<(String, String), Vec<Value>>,
    /// The items whose versions are being read or kept now.
    pub plans_busy: BTreeSet<(String, String)>,
    /// How many answers came to a chat started on an item (its agent's, its planner's, its
    /// reviewer's) or continued: the page knows its own was answered though the state said in
    /// between was drawn with the answer's.
    pub start_answers: u32,
    /// The shown project's files are being committed ("Proje değişikliklerini işle":
    /// `project.commit` sent, not answered).
    pub committing: bool,
    /// What the last commit came to: `{project, ok, text}` ([`project_committed`], or why not,
    /// [`project_commit_refusal`]), until another is asked for.
    pub commit_note: Option<Value>,
    /// The project being taken off the list or deleted ("Projeyi kaldır": `project.forget` or
    /// `project.delete` sent, not answered).
    pub removing: Option<String>,
    /// What the last "Projeyi kaldır" came to: `{project, ok, text}` ([`project_removed`], or
    /// why not), until another is asked for.
    pub remove_note: Option<Value>,
}

impl Projects {
    /// The shown project's items whose versions were read: each one's [`crate::plans::view`]
    /// with its drafts now.
    fn plans_data(&self) -> Value {
        let (Some(pick), Some(snap)) = (self.pick.as_deref(), self.snapshot.as_ref()) else {
            return json!({});
        };
        let mut out = Map::new();
        for ((p, item), versions) in &self.plans {
            if p == pick {
                let cur = crate::plans::draft_tree(snap, item);
                let mut v = crate::plans::view(versions, &cur);
                // Being read or kept now: "Geri al" waits for it.
                v["busy"] = json!(self.plans_busy.contains(&(p.clone(), item.clone())));
                out.insert(item.clone(), v);
            }
        }
        Value::Object(out)
    }

    /// The projects as the page reads them (`areaData.projects`): `list` null until the hub
    /// answered, `snap` the picked project's items when they came.
    pub fn data(&self) -> Value {
        json!({
            "list": self.list,
            "pick": self.pick,
            "snap": self.snapshot,
            "error": self.error,
            "writing": self.writing,
            "note": self.note,
            "made": self.made,
            "newFolder": self.folder,
            "creating": self.creating,
            "createAnswers": self.create_answers,
            "createNote": self.create_note,
            "createExists": self.create_exists,
            "created": self.created,
            "startAnswers": self.start_answers,
            "committing": self.committing,
            "commitNote": self.commit_note,
            "removing": self.removing,
            "removeNote": self.remove_note,
            "plans": self.plans_data(),
        })
    }

    /// The hub's projects came: the one shown stays if it is still there, else the one whose
    /// folder is `folder` (the app's), else the first. The project to read, if any.
    pub fn listed(&mut self, answer: &Value, folder: &str) -> Option<String> {
        let list: Vec<Value> = answer
            .get("projects")
            .unwrap_or(answer)
            .as_array()
            .cloned()
            .unwrap_or_default();
        let id = |p: &Value| p["id"].as_str().map(str::to_string);
        let pick = self
            .pick
            .clone()
            .filter(|k| list.iter().any(|p| id(p).as_deref() == Some(k)))
            .or_else(|| list.iter().find(|p| p["folder"] == folder).and_then(id))
            .or_else(|| list.first().and_then(id));
        if pick != self.pick {
            self.snapshot = None;
        }
        self.pick = pick.clone();
        self.list = Some(list);
        self.error = None;
        pick
    }
}

/// The history's figures from `usage.history`'s answer, as v2's page reads them; none when the
/// period has no turn logged. Spending is said as its cost when a turn said one (`money`), else
/// as its tokens. Each account of the period a colour of its own, in the order the hub gives
/// them; each day a bar (`at`: its local midnight, ms), what each account spent in it.
pub fn usage_figures(u: &Value) -> Option<Map<String, Value>> {
    let total = &u["total"];
    let turns = total["turns"].as_i64().unwrap_or(0);
    if turns <= 0 {
        return None;
    }
    let cost = total["cost"].as_f64().unwrap_or(0.0);
    let money = cost > 0.0;
    let value = |a: &Value| {
        if money {
            a["cost"].as_f64().unwrap_or(0.0)
        } else {
            a["tokens"].as_f64().unwrap_or(0.0)
        }
    };
    let legend: Vec<Value> = u["accounts"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, a)| {
            let id = a["id"].as_str()?;
            let name = a["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(id);
            let color = fa_chat_pane::pane::agent_color(&(i + 1).to_string());
            Some(json!({"id": id, "name": name, "color": color}))
        })
        .collect();
    let tz = jiff::tz::TimeZone::system();
    let bars: Vec<Value> = u["days"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let day: jiff::civil::Date = d["day"].as_str()?.parse().ok()?;
            let at = day.to_zoned(tz.clone()).ok()?.timestamp().as_millisecond();
            let mut by = Map::new();
            for a in d["accounts"].as_array().into_iter().flatten() {
                if let Some(id) = a["account"].as_str() {
                    by.insert(id.to_string(), json!(value(a)));
                }
            }
            Some(json!({"at": at, "byAccount": by}))
        })
        .collect();
    let mut out = Map::new();
    for (k, v) in [
        ("figures", json!(true)),
        ("money", json!(money)),
        (
            "total",
            json!(if money {
                cost
            } else {
                total["tokens"].as_f64().unwrap_or(0.0)
            }),
        ),
        ("tokens", json!(total["tokens"].as_i64().unwrap_or(0))),
        ("turns", json!(turns)),
        ("chatsInPeriod", json!(total["chats"].as_i64().unwrap_or(0))),
        ("legend", json!(legend)),
        ("bars", json!(bars)),
        ("bucket", json!(86_400_000)),
        // Not in the log: left out by the page.
        ("before", Value::Null),
        ("top", Value::Null),
        ("ms", Value::Null),
        ("most", Value::Null),
        ("accepted", Value::Null),
        ("reopened", json!(0)),
        ("projects", Value::Null),
        ("topChats", Value::Null),
    ] {
        out.insert(k.to_string(), v);
    }
    Some(out)
}

/// One closed chat as v2's history list reads it (its `history.chats` entries).
pub fn history_row(c: &Value) -> Value {
    let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
    json!({
        "id": s("key"),
        // What it is about ([`about`]); none before a message (v2's empty-chat words).
        "title": Some(about(c)).filter(|t| !t.is_empty()).unwrap_or(say("Henüz mesaj yok", "No message yet")),
        "name": s("nickname"),
        "account": s("account"),
        "accountName": s("account"),
        "project": s("project"),
        "color": fa_chat_pane::pane::agent_color(&s("key")),
        "at": c["lastActivity"].as_u64().unwrap_or(0),
        "ms": 0,
        "open": false,
    })
}

/// A closed chat `chats.search` found (`{chat, closed, match {where, item?, snippet}}`) as the
/// history list reads it: `{id, where, snippet}`, where is `name`, `user` or `agent`. An open
/// one is none: the history lists the closed chats.
pub fn found_row(r: &Value) -> Option<Value> {
    if r["closed"] != true {
        return None;
    }
    let id = r["chat"]["key"].as_str().filter(|k| !k.is_empty())?;
    Some(json!({
        "id": id,
        "where": r["match"]["where"].as_str().unwrap_or("name"),
        "snippet": r["match"]["snippet"].as_str().unwrap_or(""),
    }))
}

/// The picked closed chat as v2's history's right column reads it (`history.pick`).
fn history_pick(c: &Value) -> Value {
    let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
    // v2 reads the last turn's stop reason; the hub says where the work stood.
    let stop = match s("outcome").as_str() {
        "done" => json!("end_turn"),
        "interrupted" => json!("error"),
        _ => Value::Null,
    };
    let mut row = history_row(c);
    // The model it worked with, as its settings say; "Default (recommended)" names none (v2's
    // accounts panel skips it the same way).
    let models: Vec<Value> = c["options"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["category"] == "model" || o["id"] == "model")
        .filter_map(|o| o["currentName"].as_str().map(str::trim))
        .filter(|n| !n.is_empty() && !n.to_lowercase().starts_with("default"))
        .take(1)
        .map(|n| json!(n))
        .collect();
    // Its first message: the hub's `first` when it gives one, else the title (that message's
    // first line); a chat with none says so, not v2's "could not be read".
    let first = c["first"]
        .as_str()
        .or_else(|| c["title"].as_str())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(say("Henüz mesaj yok.", "No message yet."));
    let more = json!({
        "tool": if c["tool"].is_string() { s("tool") } else { "claude".into() },
        "models": models,
        "cwd": s("folder"),
        "cost": 0,
        "stop": stop,
        "first": first,
        "turns": 0,
        "tokens": 0,
    });
    if let (Some(r), Some(m)) = (row.as_object_mut(), more.as_object()) {
        r.extend(m.clone());
    }
    row
}

/// The list line under an outcome v2's row tags (`OUTCOME_TAG`: "YARIM KALDI", "LİMİT DOLDU"):
/// the chat page's words for it ([`fa_chat_pane::outcome::words_in`]), in the shell page's
/// language ([`set_language`]).
pub fn outcome_text(
    outcome: &str,
    resets_at: Option<i64>,
    now: Timestamp,
    tz: &TimeZone,
) -> String {
    fa_chat_pane::outcome::words_in(language(), outcome, resets_at, now, tz)
}

/// The list line of a chat whose agent never started (faustiand's outcome `not_started`, its
/// `notStarted` the code of the notice that says why): "Başlamadı · giriş gerekli" (or "kurulum
/// gerekli" while something is not installed yet), in the shell
/// page's language; only "Başlamadı" for a code it does not know. The chat page's notice says the
/// rest (what to run, the agent's own words).
pub fn not_started_text(code: &str) -> String {
    let why = match code {
        "sign_in_needed" => say("giriş gerekli", "sign-in needed"),
        "setup_needed" => say("kurulum gerekli", "setup needed"),
        "agent_did_not_start" => say("ajan açılmadı", "the agent did not open"),
        "agent_too_slow" => say("ajan geç kaldı", "the agent was too slow"),
        "start_failed" => say("başlatma hatası", "start error"),
        "session_failed" => say("oturum başlatılamadı", "no session opened"),
        "auto_mode_stuck" => say("otomatik kipten çıkılamadı", "could not leave auto mode"),
        _ => "",
    };
    let head = say("Başlamadı", "Not started");
    if why.is_empty() {
        head.into()
    } else {
        format!("{head} · {why}")
    }
}

/// One chat row as v2's shell reads it (its `state.chats` entries).
/// The question a chat waits on, as v2's row reads it (`ask {title, detail, item}`: "İzin:
/// <title>" with the waiting mark, the "Seni bekliyor" group): none when it waits on none. The
/// hub's row says only that it waits (`waitingPermission`, state `permission`, outcome
/// `waiting`); a `permission {title, item}` there is read when it comes.
pub fn permission_ask(c: &Value) -> Value {
    let waits =
        c["waitingPermission"] == true || c["state"] == "permission" || c["outcome"] == "waiting";
    if !waits {
        return Value::Null;
    }
    let title = c["permission"]["title"]
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(say(PERMISSION_WAITS, "waits for your approval"));
    json!({ "title": title, "detail": "", "item": c["permission"]["item"].clone() })
}

/// A permission question's words in the row when the hub gives no title for it.
pub const PERMISSION_WAITS: &str = "onayını bekliyor";

/// What a chat is about, as v2's `title` (the row's second line, the card, the history): the
/// title its agent gave it (`agentTitle`, Claude's adapter's, in the agent's language) once it
/// gave one, else its first message's first line (`title`); "" before either. The name
/// (`nickname`) stays as it is beside it.
fn about(c: &Value) -> &str {
    [&c["agentTitle"], &c["title"]]
        .into_iter()
        .filter_map(|t| t.as_str().map(str::trim))
        .find(|t| !t.is_empty())
        .unwrap_or("")
}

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
        "title": about(c),
        // A chat kept from an earlier run and not running now: v2 draws it as "Uyuyor".
        "state": if c["sleeping"] == true { "sleeping".to_string() } else { s("state") },
        "tool": tool,
        "logo": tool,
        "toolName": s("toolName"),
        "account": s("account"),
        "accountId": s("account"),
        "color": fa_chat_pane::pane::agent_color(&s("key")),
        "project": s("project"),
        // The rail groups the chats by it (the hub's: a worktree's chats under their
        // repository); its folder where the hub does not say it.
        "projectPath": c["projectPath"].as_str().filter(|p| !p.is_empty()).map_or_else(|| s("folder"), str::to_string),
        "since": last,
        "last": last,
        "outcome": s("outcome"),
        "outcomeText": if s("outcome") == "not_started" {
            not_started_text(&s("notStarted"))
        } else {
            outcome_text(
                &s("outcome"),
                c["resetsAt"].as_i64(),
                Timestamp::now(),
                &TimeZone::system(),
            )
        },
        "resumable": c["sleeping"] == true,
        "starred": c["starred"] == true,
        "important": c["important"] == true,
        // Its team is on ("Ekip"; `assets/shell/team.js` says so in its header). Not v2's.
        "team": c["team"] == true,
        // Whom its agent may write to (the hub's `peers`, nicknames only: `{nick, ask}`), for its
        // header's "Konuşabilir: N ajan" (`assets/shell/team.js`). Not v2's (v2 asked the list).
        "peers": peers(c),
        "trail": [],
        // How many of its subagents run now (v2 writes "· N alt ajan" for a truthy one).
        "subagents": c["subagents"].as_u64().unwrap_or(0),
        // How full its context is, in percent (the hub's `ctx`, rounded as the bottom bar rounds
        // it), for v2's "Bağlam N%" chip; null when its agent has not said it, as in v2.
        "ctx": c["ctx"].as_u64(),
        "live": null,
        "ask": permission_ask(c),
        "under": "",
        "orphan": false,
        "kids": 0,
        "kidsWaiting": 0,
        "kidsRunning": 0,
    })
}

/// A row's `peers` as the hub says them: `{nick, ask}` each, nothing else; none for a row with
/// none.
fn peers(c: &Value) -> Value {
    let rows = c["peers"].as_array().map(Vec::as_slice).unwrap_or_default();
    Value::Array(
        rows.iter()
            .filter_map(|p| {
                let nick = p["nick"].as_str().filter(|n| !n.is_empty())?;
                Some(json!({ "nick": nick, "ask": p["ask"] == true }))
            })
            .collect(),
    )
}

/// The accounts the page offers: the hub's, or `claude` on a new root (the folder agent.start
/// makes; sign it in with `CLAUDE_CONFIG_DIR=<root>/accounts/claude claude`).
fn accounts_or_claude(accounts: &[Account]) -> Vec<(String, String, Option<bool>, String)> {
    let mut out: Vec<_> = accounts
        .iter()
        .map(|a| {
            (
                a.id.clone(),
                a.label.clone().unwrap_or_else(|| a.id.clone()),
                a.signed_in,
                a.tool.clone().unwrap_or_else(|| "claude".into()),
            )
        })
        .collect();
    if out.is_empty() {
        out.push(("claude".into(), "claude".into(), None, "claude".into()));
    }
    out
}

/// How to sign `account` in, as the hub says it (`accounts.list`'s `signIn {command, then}`):
/// none for an account it gives none for, or one it does not list.
fn sign_in_of(accounts: &[Account], account: &str) -> Value {
    accounts
        .iter()
        .find(|a| a.id == account)
        .and_then(|a| a.sign_in.clone())
        .unwrap_or(Value::Null)
}

impl Shell {
    /// The `state` message the page draws (v2's every top-level key; the agents area drawn).
    pub fn state(&self) -> Value {
        let accounts: Vec<Value> = accounts_or_claude(&self.accounts)
            .into_iter()
            .map(|(id, label, signed, tool)| {
                // Its use as its agents last said it ([`Account::usage`]): the rail's bars.
                let account = self.accounts.iter().find(|a| a.id == id);
                let usage = account.map_or_else(|| json!({}), Account::usage);
                // Past a share of its limit: the accounts view's line under its bars.
                let warn = account.and_then(|a| a.quota_warn.as_ref());
                let quota = warn
                    .and_then(|w| fa_chat_pane::notice::quota_line(language(), w, None))
                    .map_or(Value::Null, Value::String);
                let near = warn.is_some_and(|w| w["at"].as_i64().unwrap_or(0) >= 90);
                // Its tool as the user reads it ("Codex"): the card's, under its name.
                let tool_name = account.and_then(|a| a.tool_name.clone());
                json!({
                    "signIn": sign_in_of(&self.accounts, &id),
                    "id": id, "tool": tool, "toolName": tool_name, "label": label, "plan": "", "used": 0,
                    "color": CLAUDE_COLOR, "h5": usage["h5"], "week": usage["week"],
                    "windows": usage["windows"], "quotaWarn": quota, "quotaNear": near,
                    "opens": [], "signedIn": signed.unwrap_or(true), "read": signed.is_some(),
                    "expired": false, "noCredit": false, "group": "", "groupKey": "",
                })
            })
            .collect();
        json!({
            "area": AREA,
            "drawn": ["pano", AREA],
            "logoBase": self.logo_base,
            "areaData": {
                "route": match self.route {
                    Route::Chat => "chat",
                    Route::History => "history",
                    Route::Projects => "projects",
                    Route::Accounts => "accounts",
                    Route::Settings => "settings",
                    Route::Review => "review",
                    Route::Pending => "pending",
                },
                "chat": self.shown,
                "held": [],
                "detail": self.shown_detail(),
                // The shown chat's MCP servers (98k3ly: the head's chip and its panel).
                "mcp": self.mcp.data(self.shown.as_deref()),
                "history": match self.route {
                    Route::History => self.history_data(),
                    _ => Value::Null,
                },
                "accountsView": match self.route {
                    Route::Accounts => json!({
                        "adding": self.accounts_view.adding,
                        "added": self.accounts_view.added,
                        "error": self.accounts_view.error,
                        "removing": self.accounts_view.removing,
                        "removed": self.accounts_view.removed,
                        "trash": self.accounts_view.trash,
                        "removeError": self.accounts_view.remove_error,
                    }),
                    _ => Value::Null,
                },
                "projects": match self.route {
                    // With the accounts "Ajan başlat" may start the item's agent with.
                    Route::Projects => {
                        let mut d = self.projects.data();
                        d["accounts"] = self
                            .accounts
                            .iter()
                            .map(|a| json!({"id": a.id, "label": a.label, "signedIn": a.signed_in}))
                            .collect();
                        d
                    }
                    _ => Value::Null,
                },
                "settings": match self.route {
                    Route::Settings => self.settings.data(&self.accounts),
                    _ => Value::Null,
                },
                // v2's review: its queue and the chat picked in it, with what it changed.
                "queue": match self.route {
                    Route::Review => Value::Array(self.review_queue()),
                    _ => Value::Null,
                },
                "review": match self.route {
                    Route::Review => self.review_data(),
                    _ => Value::Null,
                },
                // The rail's count beside "İnceleme", on every page.
                "reviewFiles": self.review_files(),
                // Bekleyenler's list while it is shown; its count beside it in the rail, on
                // every page.
                "pending": match self.route {
                    Route::Pending => Value::Array(pending_of(&self.chats, &self.pending,
                        &self.review.projects)),
                    _ => Value::Null,
                },
                "pendingCount": pending_of(&self.chats, &self.pending, &self.review.projects).len(),
                // The page lays the chats in panes out, each under its own head.
                "panes": match (&self.route, &self.panes) {
                    (Route::Chat, Some(p)) => json!({"chats": p.chats, "focused": p.focused,
                        "layout": p.layout.name()}),
                    _ => Value::Null,
                },
            },
            "panel": null,
            "panelData": null,
            "panelBadges": {},
            "page": null,
            "pageData": null,
            "chats": self.chats.iter().map(|c| self.row_of(c)).collect::<Vec<_>>(),
            "accounts": accounts,
            // The app's own (firstrun.js): what to install before signing in.
            "setup": self.setup,
            // The app's own (made.js): the projects agents made, told until opened or closed.
            "made": self.made,
            "questions": [],
            "badges": {},
            "stats": {"turns": 0, "tokens": 0, "hours": [0, 0, 0, 0, 0, 0, 0, 0]},
            "machines": {"here": self.here, "others": []},
            "later": [],
            "phones": false,
            "memory": {"total": 1, "free": 1, "parts": {}},
            "jobs": [],
        })
    }

    /// The history view's data (v2's `areaData.history`): the closed chats and the picked one,
    /// and the period's figures from the hub's token log (`usage.history`, [`Shell::usage`]):
    /// what was spent (its cost when one was said, else its tokens), the turns, the chats, and
    /// each day's by account. With no turn logged in the period `figures` is false and the page
    /// draws none of them. What the log does not keep (the agents' time, the period before,
    /// the projects, the chats that used most) is null, and the page leaves it out.
    pub fn history_data(&self) -> Value {
        let mut accounts: Vec<(String, u64)> = Vec::new();
        for c in &self.history {
            let a = c["account"].as_str().unwrap_or("").to_string();
            match accounts.iter_mut().find(|(id, _)| *id == a) {
                Some((_, n)) => *n += 1,
                None => accounts.push((a, 1)),
            }
        }
        let accounts: Vec<Value> = accounts
            .into_iter()
            .filter(|(id, _)| !id.is_empty())
            .map(|(id, n)| json!({"id": id, "name": id, "color": CLAUDE_COLOR, "n": n}))
            .collect();
        let pick = self
            .pick
            .as_deref()
            .and_then(|k| self.history.iter().find(|c| c["key"] == k))
            .map_or(Value::Null, history_pick);
        let mut out = json!({
            "chats": self.history.iter().map(history_row).collect::<Vec<_>>(),
            "accounts": accounts,
            "legend": [],
            "pick": pick,
            "days": self.days,
            // The hub's search for the box's text: v2 keeps the chats it found (by their name or
            // a message) and quotes the message.
            "found": match &self.found {
                Some(rows) if !self.search.is_empty() => json!({"text": self.search, "rows": rows}),
                _ => Value::Null,
            },
            "here": self.here,
            "chatsInPeriod": self.history.len(),
        });
        if let Some(fig) = self.usage.as_ref().and_then(usage_figures) {
            for (k, v) in fig {
                out[k] = v;
            }
        } else {
            out["figures"] = json!(false);
        }
        out
    }

    /// The new agent dialog's accounts (its `data.accounts`, `newAccounts`' `accounts`). A
    /// sign-in the hub does not report is not read (`read: false`), so the dialog does not
    /// refuse to start; one signed out (`signedIn: false`) gets "Giriş yap" instead of
    /// "Başlat" (`newSignIn`, [`Ask::SignIn`]). But one whose folder Claude Code has been run
    /// with (its sign-in is `/login`, the hub's `signIn.then`) may be signed in with what the
    /// folder does not show, a key in the keychain: `tryStart`, and the dialog offers "Başlat"
    /// beside "Giriş yap" (the hub tries; without a key the agent says `sign_in_needed`).
    ///
    /// Its plan, how many of its agents work now, and the models and reasoning levels its agents
    /// offered last (the hub's): the dialog's model chip is a menu of them, and what is picked
    /// goes to `agent.start` ([`Ask::StartWith`]). `model` is the current one's name, as v2's
    /// chip and card say it.
    /// The accounts the hand-over menu offers a chat of account `own`: every other one, as
    /// `{id, name, color, off, opens, h5, week}`. `off` says why one cannot be picked:
    /// `"signedOut"`, or `"limit"` at its usage limit ([`Account::full`]; `opens`: when it opens,
    /// if the hub knows); null when it can. `h5`, `week`: the percent of its 5-hour window and
    /// of its week used, as its agents last said ([`Account::usage`]); null when unknown.
    pub fn handover_accounts(&self, own: &str) -> Vec<Value> {
        self.accounts
            .iter()
            .filter(|a| a.id != own)
            .map(|a| {
                let off = if a.signed_in == Some(false) {
                    json!("signedOut")
                } else if a.full() {
                    json!("limit")
                } else {
                    Value::Null
                };
                let usage = a.usage();
                json!({
                    "id": a.id,
                    "name": a.label.clone().unwrap_or_else(|| a.id.clone()),
                    "color": CLAUDE_COLOR,
                    "off": off,
                    "opens": a.opens(),
                    "h5": usage["h5"],
                    "week": usage["week"],
                })
            })
            .collect()
    }

    /// Whether the hand-over menu lets `account` be picked for a chat of account `own`.
    pub fn can_hand_to(&self, own: &str, account: &str) -> bool {
        self.handover_accounts(own)
            .iter()
            .any(|a| a["id"] == account && a["off"].is_null())
    }

    pub fn dialog_accounts(&self) -> Vec<Value> {
        accounts_or_claude(&self.accounts)
            .into_iter()
            .map(|(id, label, signed, tool)| {
                let a = self.accounts.iter().find(|a| a.id == id);
                let models = a.map(|a| a.models.clone()).unwrap_or_default();
                let current = a.map(|a| a.model.as_str()).unwrap_or("");
                let model = models
                    .iter()
                    .find(|m| m["value"] == current)
                    .map(|m| m["name"].clone())
                    .or_else(|| (!current.is_empty()).then(|| json!(current)))
                    .unwrap_or(Value::Null);
                let mut row = json!({
                    "id": id, "tool": tool, "label": label,
                    "plan": a.and_then(|a| a.plan.clone()).unwrap_or_default(),
                    "signedIn": signed.unwrap_or(true), "read": signed.is_some(),
                    "tryStart": signed == Some(false)
                        && a.and_then(|a| a.sign_in.as_ref())
                            .is_some_and(|s| s["then"] == "/login"),
                    "color": CLAUDE_COLOR,
                    "running": a.map_or(0, |a| a.running),
                    "models": models,
                    "model": model,
                    "levels": a.map(|a| a.levels.clone()).unwrap_or_default(),
                    "level": a.map(|a| a.level.clone()).unwrap_or_default(),
                    // At its limit: v2's card says "Limit doldu" and when it opens, and the
                    // dialog picks another account first.
                    "full": a.is_some_and(Account::full),
                    "opens": a.and_then(Account::opens),
                    // What this computer lacks first for it ([`Shell::setup_step`]): the dialog
                    // says it instead of "Giriş yap" or "Başlat".
                    "setup": self.setup_step(signed == Some(true)),
                });
                // The bars (5 hours, week), from what its agents last said of the rate limit.
                if let (Some(a), Some(row)) = (a, row.as_object_mut()) {
                    row.extend(a.usage().as_object().cloned().unwrap_or_default());
                }
                row
            })
            .collect()
    }

    /// What this computer lacks first for an agent of an account (signed in or not) to start,
    /// in the hub's order: the `claude` command while it is not signed in (signing in runs it;
    /// signed in, the adapter has its own copy), Node.js, then the adapter. `text`: the step as
    /// the dialog says it; none when nothing is
    /// lacking (or the hub does not say). `{what, text, command}`: `command` is what to run (or,
    /// without one, the page that says how), drawn on its own (`.fa-cmd`, to copy).
    pub fn setup_step(&self, signed_in: bool) -> Option<Value> {
        let need = ["claude", "node", "adapter"]
            .into_iter()
            .filter(|w| *w != "claude" || !signed_in)
            .find_map(|w| self.setup.iter().find(|n| n["what"] == w))?;
        let what = need["what"].as_str().unwrap_or("");
        let lacks = match what {
            "claude" => say(
                "Önce Claude Code kurulmalı: bu bilgisayarda `claude` komutu yok; giriş için gerekli.",
                "Claude Code comes first: this computer has no `claude` command; signing in needs it.",
            ),
            "node" => say(
                "Önce Node.js kurulmalı: bu bilgisayarda `node` yok, Claude Code'un bağdaştırıcısı onunla çalışıyor.",
                "Node.js comes first: this computer has no `node`, and Claude Code's adapter runs on it.",
            ),
            _ => say(
                "Önce Claude Code'un ACP bağdaştırıcısı kurulmalı: Faustian ajanla onun üzerinden konuşuyor.",
                "Claude Code's ACP adapter comes first: Faustian talks with the agent through it.",
            ),
        };
        let (how, command) = match (need["command"].as_str(), need["url"].as_str()) {
            (Some(c), _) => (
                say(
                    "Bir terminalde şunu çalıştır, sonra buraya dön:",
                    "Run this in a terminal, then come back here:",
                ),
                json!(c),
            ),
            (None, Some(u)) => (
                say("Nasıl kurulacağı şurada:", "How to install it:"),
                json!(u),
            ),
            (None, None) => (
                say("Kur, sonra buraya dön.", "Install it, then come back here."),
                Value::Null,
            ),
        };
        Some(json!({ "what": what, "text": format!("{lacks} {how}"), "command": command }))
    }

    /// The new agent dialog's data (`areaMsg {op: "newAgent", data}`): the accounts, and the
    /// folder the app works in as the one place.
    pub fn new_agent(&self, folder: &str) -> Value {
        self.new_agent_with(folder, &[], None)
    }

    /// The review's queue (v2's `areaData.queue`): the open chats whose agents changed files, as
    /// their rows with `files` (how many) and, for a chat a work item's agent works in, its
    /// item's `criteria` (`{done, total}`; none when it has none), the one that did something
    /// last first.
    pub fn review_queue(&self) -> Vec<Value> {
        let mut queue: Vec<(u64, Value)> = self
            .chats
            .iter()
            .filter_map(|c| {
                let key = c["key"].as_str()?;
                let (_, _, r) = self.review.read.iter().find(|(k, _, _)| k == key)?;
                let files = r["count"].as_u64().filter(|n| *n > 0)?;
                let mut row = self.row_of(c);
                row["files"] = json!(files);
                row["criteria"] = match self.review.item_of(key) {
                    Some((_, _, item)) => {
                        let list = item["criteria"].as_array().filter(|l| !l.is_empty());
                        list.map_or(Value::Null, |l| {
                            let done = l.iter().filter(|c| c["done"] == true).count();
                            json!({"done": done, "total": l.len()})
                        })
                    }
                    None => Value::Null,
                };
                Some((c["lastActivity"].as_u64().unwrap_or(0), row))
            })
            .collect();
        queue.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        queue.into_iter().map(|(_, row)| row).collect()
    }

    /// The chat the review shows (v2's `areaData.review`): the one picked when it is in the
    /// queue, else the queue's first; its row, its branch, and what it changed ([`review_of`]).
    /// A chat a work item's agent works in has its `item` (`{project, id, number, title, status,
    /// criteria, rev, canDecide}`): it may be accepted or reopened while it waits for review
    /// (`toReview` or `done`) and no decision is on its way (`deciding`); `note` says why the
    /// last one was not written. Any other chat has none: the page offers "Ajana gönder".
    pub fn review_data(&self) -> Value {
        let queue = self.review_queue();
        let picked = self
            .review
            .pick
            .as_deref()
            .and_then(|p| queue.iter().find(|q| q["id"] == p))
            .or_else(|| queue.first());
        let Some(row) = picked else {
            return Value::Null;
        };
        let key = row["id"].as_str().unwrap_or("");
        let Some((_, _, r)) = self.review.read.iter().find(|(k, _, _)| k == key) else {
            return Value::Null;
        };
        let mut out = row.clone();
        let folder = self
            .chats
            .iter()
            .find(|c| c["key"] == key)
            .and_then(|c| c["folder"].as_str())
            .unwrap_or("");
        out["branch"] = self
            .worktree_of(folder)
            .map_or(Value::Null, |w| w["branch"].clone());
        for k in ["files", "more", "add", "del", "count", "tests"] {
            out[k] = r[k].clone();
        }
        let deciding = self.review.deciding.as_deref() == Some(key);
        out["item"] = match self.review.item_of(key) {
            Some((_, project, item)) => {
                let status = item["status"].as_str().unwrap_or("");
                json!({
                    "project": project,
                    "id": item["id"],
                    "number": item["number"],
                    "title": item["title"],
                    "status": status,
                    "criteria": item["criteria"].as_array().cloned().unwrap_or_default(),
                    "rev": item["rev"],
                    "canDecide": matches!(status, "toReview" | "done") && !deciding,
                })
            }
            None => Value::Null,
        };
        out["deciding"] = json!(deciding);
        out["note"] = match &self.review.note {
            Some(n) if n["chat"] == key => n["text"].clone(),
            _ => Value::Null,
        };
        out["previews"] = json!(0);
        out
    }

    /// How many files the review's queue has, as last read (design/'s count beside "İnceleme"
    /// in the rail): the open chats' changed files, read while the review is shown.
    pub fn review_files(&self) -> u64 {
        self.review_queue()
            .iter()
            .filter_map(|q| q["files"].as_u64())
            .sum()
    }

    /// A chat's row ([`chat_row`]); working in a worktree the hub made, its card's chip names the
    /// repository (v2's `project`; the branch beside it is the panel's, [`Shell::shown_detail`])
    /// and its row has the branch (`branch`, said under it in the list).
    fn row_of(&self, c: &Value) -> Value {
        let mut row = chat_row(c);
        self.team_place(c, &mut row);
        let Some(w) = self.worktree_of(c["folder"].as_str().unwrap_or("")) else {
            return row;
        };
        if let Some(repo) = w["repo"].as_str()
            && row["project"].as_str().is_none_or(str::is_empty)
        {
            row["project"] = place(repo)["name"].clone();
        }
        // Its branch, said under its row in the list (the app's `worktree.js`).
        if let Some(branch) = w["branch"].as_str().filter(|b| !b.is_empty()) {
            row["branch"] = json!(branch);
        }
        row
    }

    /// Where a chat an agent started stands in v2's list (the hub's `startedBy {chat, name,
    /// closed?}`): folded under the chat that started it while that one is open (`under`, its
    /// key; `starter`, its name: "↳ <name> başlattı" when it stands in the list itself), else in
    /// the agents' own group, "Ajanların açtığı sohbetler" (`orphan`; `assets/shell/team.js`
    /// says "başlatanı kapandı"). A starter's row counts the chats folded under it (`kids`),
    /// those waiting for the user (`kidsWaiting`) and those at work (`kidsRunning`).
    fn team_place(&self, c: &Value, row: &mut Value) {
        let by = &c["startedBy"];
        if let Some(starter) = by["chat"].as_str().filter(|k| !k.is_empty()) {
            let open = by["closed"] != true && self.chats.iter().any(|o| o["key"] == starter);
            row["starter"] = json!(by["name"].as_str().unwrap_or(starter));
            if open {
                row["under"] = json!(starter);
            } else {
                row["orphan"] = json!(true);
            }
        }
        let key = c["key"].as_str().unwrap_or("");
        let kids: Vec<&Value> = self
            .chats
            .iter()
            .filter(|k| {
                !key.is_empty() && k["startedBy"]["chat"] == key && k["startedBy"]["closed"] != true
            })
            .collect();
        let waits = |k: &&&Value| !permission_ask(k).is_null() || k["state"] == "failed";
        let works = |k: &&&Value| matches!(k["state"].as_str(), Some("running" | "starting"));
        row["kids"] = json!(kids.len());
        row["kidsWaiting"] = json!(kids.iter().filter(waits).count());
        row["kidsRunning"] = json!(kids.iter().filter(works).count());
    }

    /// The shown chat's panel ([`Shell::detail`]) with the branch of the worktree it works in
    /// (v2 draws it beside the repository on the chat's card).
    fn shown_detail(&self) -> Value {
        let mut d = self.detail.clone();
        let folder = self
            .chats
            .iter()
            .find(|c| c["key"] == d["id"])
            .and_then(|c| c["folder"].as_str())
            .unwrap_or("");
        if let (Some(w), Some(o)) = (self.worktree_of(folder), d.as_object_mut()) {
            o.insert("branch".into(), w["branch"].clone());
        }
        d
    }

    /// A folder as the new agent dialog lists it: as the hub knows it (its branch, its agents)
    /// when it does; else [`place`], whose branch is not known, so no new worktree is offered
    /// for it (one is only for a git folder), unless it was picked and is in a repository (its
    /// branch then "", v2's "git", the worktree made from HEAD).
    pub fn place_card(&self, path: &str) -> Value {
        let mut card = self
            .places
            .iter()
            .find(|p| p["path"] == path)
            .cloned()
            .unwrap_or_else(|| {
                let mut card = place(path);
                if self.git_picked.iter().any(|p| p == path) {
                    card["branch"] = json!("");
                }
                card
            });
        let standing = self.standing_worktrees(path);
        if !standing.is_empty() {
            card["worktrees"] = json!(standing);
        }
        card
    }

    /// The worktrees the hub made of the repository `path` is in (its top or a folder under it),
    /// still on the disk, as the dialog shows them under "Çalışma yeri" (the app's
    /// `worktree.js`): the worktree's folder name, its branch, whether it holds work not
    /// committed, how many commits only its branch has, how many open chats work in it. Only
    /// shown; nothing removes one.
    pub fn standing_worktrees(&self, path: &str) -> Vec<Value> {
        let real = self
            .real_paths
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, r)| r.as_str());
        let paths: Vec<String> = [Some(path), real]
            .into_iter()
            .flatten()
            .map(path_key)
            .collect();
        self.worktrees
            .iter()
            .filter(|w| {
                w["repo"]
                    .as_str()
                    .map(path_key)
                    .is_some_and(|repo| !repo.is_empty() && paths.iter().any(|p| within(p, &repo)))
            })
            .map(|w| {
                let folder = w["folder"].as_str().unwrap_or("");
                json!({
                    "name": place(folder)["name"],
                    "folder": folder,
                    "branch": w["branch"].as_str().unwrap_or(""),
                    "uncommitted": w["uncommitted"] == true,
                    "unmerged": w["unmerged"].as_u64().unwrap_or(0),
                    "chats": w["chats"].as_u64().unwrap_or(0),
                })
            })
            .collect()
    }

    /// The worktree the hub made that `folder` is in (the worktree's own folder or one under it).
    pub fn worktree_of(&self, folder: &str) -> Option<&Value> {
        if folder.is_empty() {
            return None;
        }
        let folder = path_key(folder);
        self.worktrees.iter().find(|w| {
            w["folder"]
                .as_str()
                .is_some_and(|top| within(&folder, &path_key(top)))
        })
    }

    /// [`Shell::new_agent`] with the folders picked earlier ("Klasör seç…", newest first)
    /// first, then the hub's in its order ([`Shell::places`], the most recently used first),
    /// then the app's (the one picked when none was); each once, the first the one picked. A
    /// folder an agent worked in last opens the dialog, not the app's, which may be the home.
    /// The `home` folder has one card, v2's own last one, "Ev klasörü" (a chat with no folder
    /// works there): it is not listed again, picked or the app's or the hub's. When the home
    /// comes first, the dialog opens on "Ev klasörü" (`home: true`; v2 would pick the first
    /// card it lists, so `assets/shell/dialog.js` picks "Ev klasörü" then).
    pub fn new_agent_with(&self, folder: &str, picked: &[String], home: Option<&str>) -> Value {
        let accounts = self.dialog_accounts();
        // Each folder once, as the hub knows it (its branch, its agents) when it does.
        let card = |path: &str| self.place_card(path);
        let home = home.map(path_key);
        let is_home = |p: &str| home.as_deref() == Some(path_key(p).as_str());
        let hub = self.places.iter().filter_map(|p| p["path"].as_str());
        let order: Vec<&str> = picked
            .iter()
            .map(String::as_str)
            .chain(hub)
            .chain([folder])
            .filter(|p| !p.is_empty())
            .collect();
        let home_first = order.first().is_some_and(|p| is_home(p));
        let mut paths: Vec<&str> = Vec::new();
        for path in order {
            if !is_home(path) && !paths.contains(&path) {
                paths.push(path);
            }
        }
        let places: Vec<Value> = paths.into_iter().map(card).collect();
        json!({
            "accounts": accounts,
            "best": null,
            "places": places,
            "nickname": "",
            "machines": [],
            "here": self.here,
            "team": {"agents": true, "mayStart": true},
            "home": home_first,
        })
    }
}

/// A path as it is compared with another, never shown nor sent: Windows' verbatim prefix
/// (`\\?\`, which the host's real paths carry there) dropped, its separators as `/` (git names a
/// repository `C:/…` there), no `/` at its end, and on Windows in one case (its file system
/// does not tell them apart).
pub fn path_key(path: &str) -> String {
    let p = match path.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_string(),
    };
    let p = p.replace('\\', "/");
    let p = p.trim_end_matches('/');
    if cfg!(windows) {
        p.to_lowercase()
    } else {
        p.to_string()
    }
}

/// Whether the path `key` is the folder `top` or one under it (both [`path_key`]s).
fn within(key: &str, top: &str) -> bool {
    key == top
        || key
            .strip_prefix(top)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// `places.list`'s answer as the new agent dialog lists it: `{path, name, shown, branch,
/// agents}`, `branch` null for a folder that is not a repository's top (v2's "git yok").
pub fn hub_places(v: &Value) -> Vec<Value> {
    v["places"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let path = p["path"].as_str().filter(|p| !p.is_empty())?;
            let mut card = place(path);
            for k in ["name", "shown"] {
                if let Some(t) = p[k].as_str().filter(|t| !t.is_empty()) {
                    card[k] = json!(t);
                }
            }
            card["branch"] = p.get("branch").cloned().unwrap_or(Value::Null);
            card["agents"] = json!(p["agents"].as_u64().unwrap_or(0));
            Some(card)
        })
        .collect()
}

/// The computer's name as v2 says it (`machines.here`): its host name without ".local", at
/// most 40 characters.
pub fn machine_name(host: &str) -> String {
    let host = host.trim();
    let host = host.strip_suffix(".local").unwrap_or(host);
    host.chars().take(40).collect()
}

/// A folder as the new agent dialog lists it (v2's `places` entry; `newPlace {place}`): its path,
/// its last name, the path shown; no agents known, and no branch: whether it is a git folder is
/// not known, so v2 offers no new worktree in it ("git yok").
pub fn place(path: &str) -> Value {
    let name = path
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|n| !n.is_empty())
        .unwrap_or(path);
    json!({"path": path, "name": name, "shown": path, "branch": null, "agents": 0})
}

/// What the new agent dialog says when "Giriş yap" is pressed for an account: how to sign it in
/// (the hub's `signIn {command, then}`, the command on a line of its own to copy), or that the
/// hub says nothing of it.
pub fn sign_in_text(sign_in: Option<&Value>) -> String {
    let field = |k: &str| {
        sign_in
            .and_then(|v| v[k].as_str())
            .map(str::trim)
            .filter(|t| !t.is_empty())
    };
    match field("command") {
        // `then` only when Claude does not open its sign-in by itself (a fresh account folder).
        Some(command) => match (field("then"), language() == Lang::Tr) {
            (Some(then), true) => format!(
                "Bu hesabın oturumu kapalı. Bir terminalde şunu çalıştır, Claude açılınca {then} yaz, sonra kutuyu yeniden aç:\n{command}"
            ),
            (Some(then), false) => format!(
                "This account is signed out. Run this in a terminal, type {then} when Claude opens, then open the dialog again:\n{command}"
            ),
            (None, true) => format!(
                "Bu hesabın oturumu kapalı. Bir terminalde şunu çalıştır; Claude giriş ekranını açar. Girişi tamamlayınca kutuyu yeniden aç:\n{command}"
            ),
            (None, false) => format!(
                "This account is signed out. Run this in a terminal; Claude opens on its sign-in. Once signed in, open the dialog again:\n{command}"
            ),
        },
        None => say(
            "Bu hesabın oturumu kapalı; giriş komutu alınamadı.",
            "This account is signed out; how to sign in could not be read.",
        )
        .into(),
    }
}

/// The hub's sign-in command with the user's home folder said as `$HOME`, so the line on screen
/// does not spell it out and still runs as it is: `CLAUDE_CONFIG_DIR='<home>/x' claude` becomes
/// `CLAUDE_CONFIG_DIR="$HOME/x" claude`, PowerShell's `$env:CLAUDE_CONFIG_DIR='<home>\x'; claude`
/// becomes `$env:CLAUDE_CONFIG_DIR="$HOME\x"; claude` (the rest escaped for double quotes), and
/// so for every tool's variable and sign-in (`CODEX_HOME='<home>/x' codex login`). A command of
/// another shape (Antigravity's, with no folder), or a folder outside `home`, is left as it is.
pub fn from_home(command: &str, home: &str) -> String {
    let home = home.trim_end_matches(['/', '\\']);
    if home.is_empty() {
        return command.to_string();
    }
    // (before the variable, after the folder's quote, how the hub escapes a quote, how a
    // double-quoted string escapes, folder case)
    let forms: [(&str, &str, &str, char, bool); 2] = [
        ("", "' ", r"'\''", '\\', false),
        ("$env:", "'; ", "''", '`', true),
    ];
    for (pre, close, quote, esc, any_case) in forms {
        let Some((var, after)) = command.strip_prefix(pre).and_then(|c| c.split_once("='")) else {
            continue;
        };
        let named = !var.is_empty()
            && var
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        // The sign-in after the folder: a program and its words, with no quote of its own.
        let Some((inner, run)) = after
            .rsplit_once(close)
            .filter(|(_, r)| !r.is_empty() && !r.contains('\''))
        else {
            continue;
        };
        if !named {
            continue;
        }
        let dir = inner.replace(quote, "'");
        let head = dir.get(..home.len());
        let same = head.is_some_and(|h| {
            if any_case {
                h.eq_ignore_ascii_case(home)
            } else {
                h == home
            }
        });
        let rest = &dir[if same { home.len() } else { 0 }..];
        if !same || !(rest.is_empty() || rest.starts_with(['/', '\\'])) {
            return command.to_string();
        }
        let special: &[char] = if esc == '`' {
            &['`', '"', '$']
        } else {
            &['\\', '"', '$', '`']
        };
        let rest: String = rest
            .chars()
            .flat_map(|c| {
                let e = special.contains(&c).then_some(esc);
                e.into_iter().chain(std::iter::once(c))
            })
            .collect();
        return format!("{pre}{var}=\"$HOME{rest}\"{}{run}", &close[1..]);
    }
    command.to_string()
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

/// The most chats in panes the page takes: `ui.maxPanes`' highest value (plan/18: 1–64). The
/// limit itself is the window's, which holds the panes to it.
pub const MAX_PANES: usize = 64;

/// Chats in panes: their keys in the panes' order, the one at work (the window's), and how
/// they are laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panes {
    pub chats: Vec<String>,
    pub focused: String,
    pub layout: Layout,
}

/// How the chats in panes are laid out (design/'s "Düzen şablonu"; ⌥⌘1/2/3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Layout {
    /// "Izgara": each in a cell of its own, under its head.
    #[default]
    Grid,
    /// "Yığın": the one at work large; the others as strips beside it ("Öteki ajanlar").
    Stack,
    /// "Odak": the one at work alone.
    Focus,
}

impl Layout {
    /// Its name in `areaData.panes` and the page's `paneLayout {mode}`.
    pub fn name(self) -> &'static str {
        match self {
            Layout::Grid => "grid",
            Layout::Stack => "stack",
            Layout::Focus => "focus",
        }
    }

    pub fn of(name: &str) -> Option<Layout> {
        [Layout::Grid, Layout::Stack, Layout::Focus]
            .into_iter()
            .find(|l| l.name() == name)
    }
}

/// What a pane's head asks of the window, for its chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneOp {
    /// "Bölmeyi kapat" (two: "Yan sohbeti kapat"): its pane goes; the others have the room.
    Close,
    /// "Odakta aç": this chat alone (the window's "Odak").
    Expand,
    /// Its pane takes the keyboard: it is the one at work (a stack's strip clicked).
    Focus,
}

/// What the user typed that may hold a key (a server's settings): kept whole for the hub, never
/// shown in a debug print.
#[derive(Clone, PartialEq, Eq)]
pub struct Typed(pub Value);

impl std::fmt::Debug for Typed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Typed(…)")
    }
}

/// What the page asks that Ü0 carries out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Show this chat (a row clicked; the pano's "go to chat").
    Show(String),
    /// Answer a chat's permission question with one of its options (Bekleyenler's
    /// `pendingDecide {chat, item, option}`; the hub's `permission.answer`).
    Decide {
        chat: String,
        item: String,
        option: String,
    },
    /// Answer the question a work item's agent asked (Bekleyenler's `pendingAnswer {project,
    /// item, text}`; the hub's `item.answer`): the text trimmed, as v2's page sends it.
    Answer {
        project: String,
        item: String,
        text: String,
    },
    /// The review, with this chat picked in its queue (`route: "review", chat?`).
    ReviewPick(Option<String>),
    /// The review's notes on a chat's lines, sent to its agent as one message (`reviewSend`).
    ReviewSend { chat: String, text: String },
    /// The review's "Kabul et" (`accept`) or "Yeniden aç" with the notes (`text`) for the work
    /// item a chat's agent works on (`reviewDecide {chat, decision: accept | reopen, text}`).
    ReviewDecide {
        chat: String,
        accept: bool,
        text: String,
    },
    /// Open the new agent dialog.
    NewAgent,
    /// Start an agent.
    Start(Start),
    /// Start an agent on the model or reasoning level picked in the dialog's model menu, or in
    /// the work mode picked there (v2's `newStart {model, level, mode}`; `agent.start {model,
    /// effort, mode}`, the mode as [`start_mode`] names it), or in a new git worktree ("Çalışma
    /// yeri: Yeni worktree", v2's non-empty `branch`; `agent.start {worktree: true}`: the hub
    /// makes it and names its branch).
    StartWith {
        start: Start,
        model: Option<String>,
        level: Option<String>,
        mode: Option<String>,
        worktree: bool,
    },
    /// Sign this account in (the dialog's "Giriş yap" for a signed-out account): the dialog
    /// is told how ([`sign_in_text`]).
    SignIn(String),
    /// A shell in this container, as this user when given (`dockerShell {container, user}`):
    /// the window opens the drawer on the hub's terminal for it (`docker.shell`, which checks the
    /// names). Only the shell page asks it: a chat's page has no way here.
    DockerShell {
        container: String,
        user: Option<String>,
    },
    /// Read what this computer lacks again (the dialog's "Yeniden denetle", while
    /// [`Shell::setup_step`] says a step): the accounts are read again.
    SetupCheck,
    /// Pick a folder for the new agent (the dialog's "Klasör seç…", ⌘O): the window's picker.
    Folder,
    /// The new agent dialog's "+ Dosya ya da görsel ekle" (v2's `newAttach`): the window's file
    /// picker.
    Files,
    /// The new agent dialog closed (v2's `newClosed`: started, given up, or left for the
    /// accounts panel).
    DialogClosed,
    /// Close this chat (v2's row menu or X); `stop`: the owner agreed to stop its work.
    Close { chat: String, stop: bool },
    /// Delete this chat (the hub's `chat.forget`): a key or a nickname (the host's row menu
    /// sends `{name}`).
    Forget(String),
    /// Give this chat (a key or a nickname) another nickname.
    Rename { chat: String, nickname: String },
    /// Go on with this chat's interrupted turn (a row's "Devam et", v2's `act: "continue"`).
    Continue(String),
    /// Stop the turn this chat is running (the chat head's "Durdur", `act: "stop"`).
    Stop(String),
    /// Set or clear a mark (`starred` or `important`) on this chat.
    Flag { chat: String, flag: Flag, on: bool },
    /// Turn this chat's team off (the chat header's "Ekip açık" menu, `assets/shell/team.js`:
    /// `teamOff {chat}`; `chat.team {on: false}`).
    TeamOff(String),
    /// The head's MCP panel (98k3ly, `assets/shell/mcp.js`): a server given to this chat or
    /// taken from it (`mcpSet {chat, key, on}`): `chat.mcpSet`.
    McpSet { chat: String, key: String, on: bool },
    /// The panel's "Araçları yenile" (`mcpRefresh {chat}`): `chat.mcpRefresh`, the agent
    /// connects its servers again.
    McpRefresh(String),
    /// The owner layer's answer to a card (98k3ly, `assets/shell/owner.js`: `ownerAnswer
    /// {card, allow}`): `owner.answer`.
    OwnerAnswer { card: String, allow: bool },
    /// Stop this chat's team: it and every chat its agents started, down the chain (the same
    /// menu's "Ekibi durdur", `teamStop {chat}`; `team.stop`).
    TeamStop(String),
    /// Change the view (v2's `route`).
    Route(Route),
    /// Pick a closed chat in the history.
    HistoryPick(String),
    /// The accounts view's "Hesap ekle" with this name (`accountAdd {label}`, trimmed, not
    /// empty): `accounts.add`.
    AccountAdd(String),
    /// The accounts view's "Kaldır" on this account, once the user said yes there
    /// (`accountRemove {id}`): `accounts.remove`.
    AccountRemove(String),
    /// Show this project (its id) in the projects view.
    ProjectPick(String),
    /// The notice of a project an agent made: "Aç" (`madeOpen {project}`), the projects view
    /// on it.
    MadeOpen(String),
    /// That notice closed (`madeClose {project}`).
    MadeClose(String),
    /// Its "Sil", once the user said yes (`madeDelete {project}`): the hub's `project.delete`.
    MadeDelete(String),
    /// The detail's v2 "Planı kabul et" (`planAccept {item}`: the hub's `plan.accept`, every
    /// draft under the item to do) or "Taslakları sil", once asked (`planDiscard {item}`:
    /// `plan.discard`, each draft under it with what is under it).
    Plan { item: String, accept: bool },
    /// The bar's "Proje değişikliklerini işle" (`projectCommit`): the hub's `project.commit` of
    /// the project shown, only its own files (v2's "Commit Project Changes").
    ProjectCommit,
    /// The bar's "Projeyi kaldır", once the user said yes (`projectRemove {project, files}`):
    /// off the list only, the hub's `project.forget`; with "Dosyaları da sil" ticked (`files`
    /// exactly true), its items and their records deleted too, `project.delete`. The code in
    /// its folder is never touched (v2's `removeProject`).
    ProjectRemove { project: String, files: bool },
    /// The new project's "Klasör seç…" (`projectFolder`): the window's folder picker, its
    /// answer the new project's folder ([`Projects::folder`]), not a new agent's.
    ProjectFolder,
    /// The new project's "Oluştur" (`projectCreate {folder, title, goal, baseBranch,
    /// personal}`, v2's questions): the hub's `project.create`. The folder and the title
    /// trimmed, not empty; the goal and the branch cut where the hub cuts them, the branch
    /// none when empty (the hub's `main` then).
    ProjectCreate {
        folder: String,
        title: String,
        goal: String,
        base_branch: Option<String>,
        personal: bool,
    },
    /// The settings' "Ajanlar arası erişim": whom agents may reach (`reachSet {reach}`: ask,
    /// linked or all).
    ReachSet(String),
    /// The settings' "Kaldır" on a pair allowed for good (`reachUnlink {chats: [a, b]}`).
    ReachUnlink(String, String),
    /// The settings' "Ajanlar ajan başlatabilsin" (`reachMayStart {on}`): `reach.set {mayStart}`.
    ReachMayStart(bool),
    /// The settings' "Ajanlar proje açabilsin" (`reachMayCreate {on}`): `reach.set
    /// {mayCreateProjects}`; off until the user turns it on here.
    ReachMayCreate(bool),
    /// The settings' "Biten maddenin sohbeti kapansın" (`closeFinishedSet {on}`): `limits.set
    /// {key: "projects.closeFinishedChats", choice: "on" | "off"}`; on until turned off (v2).
    CloseFinished(bool),
    /// Görünüm's "Yazı boyutu" (`fontSizeSet {px}`, 12 to 18): `limits.set {key: "ui.fontSize",
    /// value}`.
    FontSize(i64),
    /// The settings' "Hesap başına varsayılan model": the model an account's new chats start on
    /// (`accountModel {id, model}`; `""`: the tool's own), its card's `defaultModel`.
    AccountModel(String, String),
    /// "MCP istemcileri"'s "İstemci bağla" (`clientAdd {name, grants}`): `mcpClients.add`; the
    /// name trimmed, not empty, 60 characters at most (the hub keeps no more); the grants v2's
    /// alone, each true or false.
    ClientAdd(String, Value),
    /// A client's grants changed (`clientGrants {client, grants}`): `mcpClients.update`.
    ClientGrants(String, Value),
    /// A client's "Kaldır", confirmed (`clientRemove {client}`): `mcpClients.remove`.
    ClientRemove(String),
    /// The just connected client's "Tamam" (`clientShown`): its token is not shown again.
    ClientShown,
    /// "MCP sunucuları" (98k3ly): a server turned on or off, its accounts picked, or back to its
    /// source's (`serversSet {key, enabled | accounts | sourceAccounts}`): `mcpServers.set`
    /// with these args.
    ServersSet(Value),
    /// "Sunucu ekle"'s "Kaydet" (`serversAdd {server}`): `mcpServers.add` with it, as the hub
    /// takes it. It carries the values typed, so it is never shown in a debug print.
    ServersAdd(Typed),
    /// A server's "Kaldır", confirmed on its card (`serversRemove {key}`): `mcpServers.remove`.
    ServersRemove(String),
    /// A server's "Klasörde göster" (`serversShow {key}`): its file, selected in the computer's
    /// file manager ([`crate::pane::App::ShowInFolder`]); its content is never shown.
    ServersShow(String),
    /// The projects view's detail: the item's status to `to` (`itemStatus {item, to, comment,
    /// rev}`): "İncelemeye gönder" (toReview), "Kabul et" (accepted), "Yeniden aç" (reopened,
    /// with what must change), "Bırak" (dropped), "Geri al" (todo). `rev`: the revision the
    /// page showed; another one is refused by the hub.
    ItemStatus {
        item: String,
        to: String,
        comment: String,
        rev: Option<u64>,
    },
    /// The projects view's detail: "Ajan başlat" (`itemStart {item, account?, rev}`): the hub's
    /// `item.start` makes the item's worktree and branch, starts its agent there and marks it
    /// running. `account`: the one picked, none for the one the item used last. `rev`: the
    /// revision the page showed; another one is refused by the hub.
    ItemStart {
        item: String,
        account: Option<String>,
        rev: Option<u64>,
    },
    /// The projects view's detail: v2's "Bir ajanla planla" (the goal's) or "Parçala" (another
    /// item's), `planStart {item, account}`, and its "Bir ajana incelet" (an item done or to
    /// review), `reviewStart {item, account, mayAccept}`: the hub's `plan.start` or
    /// `review.start` starts the item's planner or reviewer with `account` (v2's "Hangi hesap
    /// planlasın?", "Hangi hesap incelesin?"); `may_accept`: the reviewer may accept or reopen
    /// (v2's "Evet: kabul edebilir ya da geri gönderebilir"), else its verdict is advice. A
    /// reviewer's `account` empty: the item's own `reviewAccount` (the hub's, v3's).
    HelperStart {
        item: String,
        review: bool,
        account: String,
        may_accept: bool,
    },
    /// The projects view's drafts under an item: its versions read (`planVersions {item}`,
    /// the hub's `plan.versions`), once; then kept after each of its planner's turns.
    PlanVersions { item: String },
    /// v2's "Geri al" (`planUndo {item}`): the drafts under the item go back to the version
    /// before (`plan.discard`, `items.create` of that version, then `plan.dropVersion` when the
    /// drafts were the last one kept). An item that is no draft under a draft is not deleted:
    /// `plan.discard` moves it up (v3's, not v2's).
    PlanUndo { item: String },
    /// The projects view's detail: an item's title, description, acceptance criteria, flags or
    /// what it waits for written (`itemEdit {item, fields, rev}`): the hub's `item.edit` with
    /// those fields. `fields` holds only what the page may change, as the hub keeps it: a title
    /// (not empty, at most [`ITEM_TITLE_MAX`] characters), a description (at most
    /// [`ITEM_TEXT_MAX`]), the criteria (`{text, done}`, the empty ones left out, at most
    /// [`ITEM_CRITERIA_MAX`] of at most [`ITEM_CRITERION_MAX`] characters), the flags (words
    /// with a letter or a digit, at most [`ITEM_FLAGS_MAX`]; the hub writes them its way) and
    /// `blockedBy` (the ids of the items it waits for, each once). `rev`: the revision the page
    /// showed; another one is refused by the hub.
    ItemEdit {
        item: String,
        fields: Map<String, Value>,
        rev: Option<u64>,
    },
    /// The projects view's detail: the item's agent settings written ("Ajan ayarları",
    /// `itemSet {item, fields, rev}`): the hub's `item.set` with those fields, each of
    /// [`ITEM_SETTINGS`] given as text (trimmed, at most [`ITEM_SETTING_MAX`] characters; an
    /// empty one takes it out: the agent starts on the default). `rev`: the revision the page
    /// showed; another one is refused by the hub.
    ItemSet {
        item: String,
        fields: Map<String, Value>,
        rev: Option<u64>,
    },
    /// The projects view's detail: "Sürdür" or "Sohbete git" (`itemContinue {item}`): the hub's
    /// `item.continue` gives the chat that worked on the item last, opened again when closed, or
    /// a new one taking its session up; that chat is shown.
    ItemContinue { item: String },
    /// The projects view's "Yeni madde" or the detail's "Alt iş ekle" (`itemAdd {parent,
    /// title}`): the hub's `items.create` of one item with that title (trimmed, not empty, at
    /// most [`ITEM_TITLE_MAX`] characters) under `parent`, after its last child.
    ItemAdd { parent: String, title: String },
    /// The detail's "Sil", once asked (`itemDelete {item, withChildren}`): the hub's
    /// `item.delete`, the items under it too when `with_children` (the hub refuses an item with
    /// items under it without).
    ItemDelete { item: String, with_children: bool },
    /// The detail's "Şunun altına taşı…" (v2's) and its "Yukarı" / "Aşağı" (`itemMove {item,
    /// parent?, before?, after?}`): the hub's `item.move`, under `parent` (its own when not
    /// given), before or after a sibling there (the end when neither is given).
    ItemMove {
        item: String,
        parent: Option<String>,
        before: Option<String>,
        after: Option<String>,
    },
    /// A pane's head: its "Bölmeyi kapat", "Odakta aç" or a click that takes the keyboard
    /// (`paneClose`, `paneExpand` or `paneFocus {chat}`).
    Pane { op: PaneOp, chat: String },
    /// The layout bar's "Izgara", "Yığın" or "Odak" (`paneLayout {mode}`).
    PaneLayout(Layout),
    /// The layout bar's "Böl" (`paneSplit`): what ⌘\\ does.
    PaneSplit,
    /// v2's command bar (`commandBar`, from the page's own ⌘K and ⌘⇧P/F1 and the top bar's
    /// button): the key table's `palette.open`, with `prefix` ">" for its commands
    /// (`mode: "commands"`), as ⌘⇧P gives it there.
    Palette(Option<String>),
    /// The history's period.
    HistoryDays(u32),
    /// What the history's search box holds now (trimmed; empty when it was cleared): the hub
    /// looks in the closed chats' names and messages (`chats.search`).
    HistorySearch(String),
    /// Open a closed chat again and show it ("Kaldığı yerden devam et"), or show an open one.
    Resume(String),
    /// Hand this chat to another account: the chat's "Devret", "Başka hesapla" on a row stopped
    /// by its limit (`act: "handover"`), the history's "Başka hesapla devam et"
    /// (`resumeOther`). The page's account menu opens (`assets/shell/handover.js`); nothing is
    /// handed over until the user picks one there.
    Handover(String),
    /// The account picked in that menu and how (`handoverTo {chat, account, way}`, the app's
    /// own message): `way` "summary" (the old chat's agent writes a handover note) or
    /// "transcript" (the hub's default, the conversation as it is); none for another word.
    HandoverTo {
        chat: String,
        account: String,
        way: Option<String>,
    },
    /// A file row of the right panel's "Değişiklikler" clicked (v2's `openFile {chat, path}`;
    /// no editor in the app): the chat shows the card of its last change.
    OpenFile { chat: String, path: String },
    /// A subagent's row of the right panel's "Alt ajanlar" clicked (`openSub {chat, item}`): the
    /// chat shows its box.
    OpenSub { chat: String, item: String },
    /// The new agent dialog's "Şuradan devam" menu: this account's earlier chats in this folder
    /// (v2's `newEarlier`; `cwd` empty for the dialog's default folder).
    Earlier { account: String, cwd: String },
    /// The new agent dialog started with an earlier chat picked there (`newStart {resume}`):
    /// that chat opens again instead of a new one, and the task goes to it as a message.
    ResumeWith {
        chat: String,
        prompt: Option<String>,
    },
    /// Anything else: nothing to do yet.
    Nothing,
}

/// The images of the new agent dialog's first message: v2's `newStart {files}`, each an image's
/// token (the page's `attach.begin`; the pane gave v2 the image as a file, `newFiles`).
pub fn dialog_images(m: &Value) -> Vec<String> {
    let a = &m["msg"];
    if m["type"] != "areaMsg" || m["area"] != AREA || a["op"] != "newStart" {
        return Vec::new();
    }
    a["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

/// The new agent dialog's "Ekip" was on when it started (v2's `newStart {team: true}`; off by
/// default): its agent talks with the team's agents unasked, as on the same work.
pub fn dialog_team(m: &Value) -> bool {
    m["type"] == "areaMsg"
        && m["area"] == AREA
        && m["msg"]["op"] == "newStart"
        && m["msg"]["team"] == true
}

/// The MCP clients' grants (v2's) the settings show, in v2's order.
pub const CLIENT_GRANTS: [&str; 8] = [
    "read",
    "message",
    "autoChats",
    "start",
    "permissions",
    "jobs",
    "jobsAdmin",
    // Not v2's (98k3ly): changing the MCP servers, each change an owner card.
    "mcpServers",
];

/// The grants a page sent: an object of v2's alone, each true or false; anything else, none.
/// `serversSet`'s args for `mcpServers.set`: the server's key and one change, on or off
/// (`enabled`, with `onlyChats` when the page says whether it goes only to the chats it is given
/// to: "Tüm sohbetler" or "Yalnız izin verdiklerim"), the accounts picked (`accounts`, ids) or
/// back to its source's (`sourceAccounts: true`).
fn servers_set(a: &Value) -> Option<Value> {
    let key = a["key"].as_str().map(str::trim).filter(|k| !k.is_empty())?;
    if let Some(on) = a["enabled"].as_bool() {
        let mut v = json!({ "key": key, "enabled": on });
        if let Some(only) = a["onlyChats"].as_bool() {
            v["onlyChats"] = json!(only);
        }
        return Some(v);
    }
    if a["sourceAccounts"] == json!(true) {
        return Some(json!({ "key": key, "sourceAccounts": true }));
    }
    let ids = a["accounts"].as_array()?;
    let ids: Option<Vec<&str>> = ids.iter().map(Value::as_str).collect();
    Some(json!({ "key": key, "accounts": ids? }))
}

/// A server to add (`serversAdd`'s `server`) as `mcpServers.add` takes it: a name, and a
/// command's settings (`command`, `args`, `env`) or an address's (`url`, `headers`), a folder or
/// none; each `{name, value}` pair with a name. The hub checks the rest (v2's rules).
fn server_added(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let text = |k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
    };
    let name = text("name");
    if name.is_empty() || name.chars().count() > 200 {
        return None;
    }
    let kind = match text("type") {
        "" | "stdio" => "stdio",
        k @ ("http" | "sse") => k,
        _ => return None,
    };
    let pairs = |k: &str| -> Option<Vec<Value>> {
        let list = match o.get(k) {
            None | Some(Value::Null) => return Some(Vec::new()),
            Some(Value::Array(l)) => l,
            Some(_) => return None,
        };
        let mut out = Vec::new();
        for p in list {
            let n = p["name"].as_str()?.trim();
            let val = p["value"].as_str()?;
            if !n.is_empty() {
                out.push(json!({ "name": n, "value": val }));
            }
        }
        Some(out)
    };
    let mut server = json!({ "name": name, "type": kind });
    if kind == "stdio" {
        let args: Option<Vec<&str>> = match o.get("args") {
            None | Some(Value::Null) => Some(Vec::new()),
            Some(Value::Array(l)) => l.iter().map(Value::as_str).collect(),
            Some(_) => None,
        };
        server["command"] = json!(text("command"));
        server["args"] = json!(args?);
        server["env"] = json!(pairs("env")?);
    } else {
        server["url"] = json!(text("url"));
        server["headers"] = json!(pairs("headers")?);
    }
    let scope = text("scope");
    if !scope.is_empty() {
        server["scope"] = json!(scope);
    }
    Some(server)
}

fn grants_of(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let fine = o
        .iter()
        .all(|(k, v)| CLIENT_GRANTS.contains(&k.as_str()) && v.is_boolean());
    fine.then(|| v.clone())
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
                Some("newSignIn") => text(&a["account"]).map_or(Ask::Nothing, Ask::SignIn),
                Some("dockerShell") => {
                    text(&a["container"]).map_or(Ask::Nothing, |container| Ask::DockerShell {
                        container,
                        user: text(&a["user"]),
                    })
                }
                Some("newSetupCheck") => Ask::SetupCheck,
                Some("newFolder") => Ask::Folder,
                Some("newAttach") => Ask::Files,
                Some("newClosed") => Ask::DialogClosed,
                Some("close") => text(&a["chat"]).map_or(Ask::Nothing, |chat| Ask::Close {
                    chat,
                    stop: a["stop"] == true,
                }),
                Some("forget") => text(&a["chat"])
                    .or_else(|| text(&a["name"]))
                    .map_or(Ask::Nothing, Ask::Forget),
                Some("rename") => match (
                    text(&a["chat"]).or_else(|| text(&a["name"])),
                    text(&a["nickname"]),
                ) {
                    (Some(chat), Some(nickname)) => Ask::Rename { chat, nickname },
                    _ => Ask::Nothing,
                },
                Some("act") if a["act"] == "continue" => {
                    text(&a["chat"]).map_or(Ask::Nothing, Ask::Continue)
                }
                Some("act") if a["act"] == "stop" => {
                    text(&a["chat"]).map_or(Ask::Nothing, Ask::Stop)
                }
                Some("act") if a["act"] == "handover" => {
                    text(&a["chat"]).map_or(Ask::Nothing, Ask::Handover)
                }
                Some("teamOff") => text(&a["chat"]).map_or(Ask::Nothing, Ask::TeamOff),
                Some("teamStop") => text(&a["chat"]).map_or(Ask::Nothing, Ask::TeamStop),
                Some("mcpSet") => match (text(&a["chat"]), text(&a["key"]), a["on"].as_bool()) {
                    (Some(chat), Some(key), Some(on)) => Ask::McpSet { chat, key, on },
                    _ => Ask::Nothing,
                },
                Some("mcpRefresh") => text(&a["chat"]).map_or(Ask::Nothing, Ask::McpRefresh),
                Some("ownerAnswer") => match (text(&a["card"]), a["allow"].as_bool()) {
                    (Some(card), Some(allow)) => Ask::OwnerAnswer { card, allow },
                    _ => Ask::Nothing,
                },
                Some("flag") => {
                    let flag = match a["flag"].as_str() {
                        Some("starred") => Some(Flag::Starred),
                        Some("important") => Some(Flag::Important),
                        _ => None,
                    };
                    match (text(&a["chat"]), flag, a["on"].as_bool()) {
                        (Some(chat), Some(flag), Some(on)) => Ask::Flag { chat, flag, on },
                        _ => Ask::Nothing,
                    }
                }
                Some("route") => match a["route"].as_str() {
                    Some("chat") => Ask::Route(Route::Chat),
                    Some("history") => Ask::Route(Route::History),
                    Some("projects") => Ask::Route(Route::Projects),
                    Some("accounts") => Ask::Route(Route::Accounts),
                    Some("settings") => Ask::Route(Route::Settings),
                    Some("review") => Ask::ReviewPick(text(&a["chat"])),
                    Some("pending") => Ask::Route(Route::Pending),
                    _ => Ask::Nothing,
                },
                // An answer given in Bekleyenler: the option's id, as `permission.answer` takes it.
                Some("pendingDecide") => {
                    match (text(&a["chat"]), text(&a["item"]), text(&a["option"])) {
                        (Some(chat), Some(item), Some(option)) => {
                            Ask::Decide { chat, item, option }
                        }
                        _ => Ask::Nothing,
                    }
                }
                // An item's question answered in Bekleyenler, as v2's page sends it (`answer`):
                // trimmed; none when empty or longer than [`ITEM_ANSWER_MAX`] as it is sent (the
                // white space around it not counted, as the page counts it).
                Some("pendingAnswer") => {
                    match (
                        text(&a["project"]),
                        text(&a["item"]),
                        a["text"].as_str().map(str::trim),
                    ) {
                        (Some(project), Some(item), Some(t))
                            if !t.is_empty() && t.encode_utf16().count() <= ITEM_ANSWER_MAX =>
                        {
                            Ask::Answer {
                                project,
                                item,
                                text: t.to_string(),
                            }
                        }
                        _ => Ask::Nothing,
                    }
                }
                Some("reviewSend") => match (text(&a["chat"]), a["text"].as_str()) {
                    (Some(chat), Some(t)) if !t.trim().is_empty() => Ask::ReviewSend {
                        chat,
                        text: t.chars().take(REVIEW_NOTE_MAX).collect(),
                    },
                    _ => Ask::Nothing,
                },
                // A reopening says what must change: none without a note.
                Some("reviewDecide") => {
                    let t = a["text"].as_str().unwrap_or("").trim();
                    match (text(&a["chat"]), a["decision"].as_str()) {
                        (Some(chat), Some("accept")) => Ask::ReviewDecide {
                            chat,
                            accept: true,
                            text: String::new(),
                        },
                        (Some(chat), Some("reopen")) if !t.is_empty() => Ask::ReviewDecide {
                            chat,
                            accept: false,
                            text: t.chars().take(REVIEW_REOPEN_MAX).collect(),
                        },
                        _ => Ask::Nothing,
                    }
                }
                Some("accountAdd") => a["label"]
                    .as_str()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map_or(Ask::Nothing, |l| {
                        Ask::AccountAdd(l.chars().take(80).collect())
                    }),
                Some("accountRemove") => text(&a["id"]).map_or(Ask::Nothing, Ask::AccountRemove),
                Some("projectPick") => text(&a["project"]).map_or(Ask::Nothing, Ask::ProjectPick),
                Some("madeOpen") => text(&a["project"]).map_or(Ask::Nothing, Ask::MadeOpen),
                Some("madeClose") => text(&a["project"]).map_or(Ask::Nothing, Ask::MadeClose),
                Some("madeDelete") => text(&a["project"]).map_or(Ask::Nothing, Ask::MadeDelete),
                Some("projectFolder") => Ask::ProjectFolder,
                Some("projectCommit") => Ask::ProjectCommit,
                Some("projectRemove") => {
                    text(&a["project"]).map_or(Ask::Nothing, |project| Ask::ProjectRemove {
                        project,
                        files: a["files"] == true,
                    })
                }
                Some(op @ ("planAccept" | "planDiscard")) => match text(&a["item"]) {
                    Some(item) => Ask::Plan {
                        item,
                        accept: op == "planAccept",
                    },
                    None => Ask::Nothing,
                },
                Some("projectCreate") => match (text(&a["folder"]), text(&a["title"])) {
                    (Some(folder), Some(title)) => Ask::ProjectCreate {
                        folder,
                        title: title
                            .chars()
                            .take(PROJECT_TITLE_MAX)
                            .collect::<String>()
                            .trim_end()
                            .to_string(),
                        goal: a["goal"]
                            .as_str()
                            .unwrap_or_default()
                            .trim()
                            .chars()
                            .take(ITEM_TEXT_MAX)
                            .collect(),
                        base_branch: text(&a["baseBranch"])
                            .map(|b| b.chars().take(PROJECT_BRANCH_MAX).collect()),
                        personal: a["personal"] == true,
                    },
                    _ => Ask::Nothing,
                },
                Some("reachSet") => match a["reach"].as_str() {
                    Some(r @ ("ask" | "linked" | "all")) => Ask::ReachSet(r.to_string()),
                    _ => Ask::Nothing,
                },
                Some("reachUnlink") => match a["chats"].as_array().map(Vec::as_slice) {
                    Some([x, y]) => match (text(x), text(y)) {
                        (Some(x), Some(y)) if x != y => Ask::ReachUnlink(x, y),
                        _ => Ask::Nothing,
                    },
                    _ => Ask::Nothing,
                },
                Some("reachMayStart") => match a["on"].as_bool() {
                    Some(on) => Ask::ReachMayStart(on),
                    None => Ask::Nothing,
                },
                Some("reachMayCreate") => match a["on"].as_bool() {
                    Some(on) => Ask::ReachMayCreate(on),
                    None => Ask::Nothing,
                },
                Some("closeFinishedSet") => match a["on"].as_bool() {
                    Some(on) => Ask::CloseFinished(on),
                    None => Ask::Nothing,
                },
                Some("fontSizeSet") => match a["px"].as_i64() {
                    Some(px) if (FONT_SIZE_MIN..=FONT_SIZE_MAX).contains(&px) => Ask::FontSize(px),
                    _ => Ask::Nothing,
                },
                Some("accountModel") => match (text(&a["id"]), a["model"].as_str()) {
                    (Some(id), Some(m)) if m.chars().count() <= 100 => {
                        Ask::AccountModel(id, m.trim().to_string())
                    }
                    _ => Ask::Nothing,
                },
                Some("clientAdd") => match (text(&a["name"]), grants_of(&a["grants"])) {
                    (Some(name), Some(g)) if name.chars().count() <= 60 => Ask::ClientAdd(name, g),
                    _ => Ask::Nothing,
                },
                Some("clientGrants") => match (text(&a["client"]), grants_of(&a["grants"])) {
                    (Some(id), Some(g)) => Ask::ClientGrants(id, g),
                    _ => Ask::Nothing,
                },
                Some("clientRemove") => match text(&a["client"]) {
                    Some(id) => Ask::ClientRemove(id),
                    None => Ask::Nothing,
                },
                Some("clientShown") => Ask::ClientShown,
                Some("serversSet") => servers_set(a).map_or(Ask::Nothing, Ask::ServersSet),
                Some("serversAdd") => {
                    server_added(&a["server"]).map_or(Ask::Nothing, |v| Ask::ServersAdd(Typed(v)))
                }
                Some("serversRemove") => text(&a["key"]).map_or(Ask::Nothing, Ask::ServersRemove),
                Some("serversShow") => text(&a["key"]).map_or(Ask::Nothing, Ask::ServersShow),
                Some("itemStatus") => {
                    let to = a["to"].as_str().filter(|t| {
                        ["toReview", "accepted", "reopened", "dropped", "todo"].contains(t)
                    });
                    let comment: String = a["comment"]
                        .as_str()
                        .map(str::trim)
                        .unwrap_or_default()
                        .chars()
                        .take(4000)
                        .collect();
                    match (text(&a["item"]), to) {
                        // Reopening says what must change.
                        (Some(_), Some("reopened")) if comment.is_empty() => Ask::Nothing,
                        (Some(item), Some(to)) => Ask::ItemStatus {
                            item,
                            to: to.to_string(),
                            comment,
                            rev: a["rev"].as_u64(),
                        },
                        _ => Ask::Nothing,
                    }
                }
                Some("itemStart") => match text(&a["item"]) {
                    Some(item) => Ask::ItemStart {
                        item,
                        account: text(&a["account"]),
                        rev: a["rev"].as_u64(),
                    },
                    None => Ask::Nothing,
                },
                Some("planVersions") => match text(&a["item"]) {
                    Some(item) => Ask::PlanVersions { item },
                    None => Ask::Nothing,
                },
                Some("planUndo") => match text(&a["item"]) {
                    Some(item) => Ask::PlanUndo { item },
                    None => Ask::Nothing,
                },
                Some(op @ ("planStart" | "reviewStart")) => {
                    let review = op == "reviewStart";
                    // A reviewer with none: the item's own reviewAccount.
                    let account = text(&a["account"]).or_else(|| review.then(String::new));
                    match (text(&a["item"]), account) {
                        (Some(item), Some(account)) => Ask::HelperStart {
                            item,
                            review,
                            account,
                            may_accept: review && a["mayAccept"] == true,
                        },
                        _ => Ask::Nothing,
                    }
                }
                Some("itemEdit") => match (text(&a["item"]), item_fields(&a["fields"])) {
                    (Some(item), Some(fields)) => Ask::ItemEdit {
                        item,
                        fields,
                        rev: a["rev"].as_u64(),
                    },
                    _ => Ask::Nothing,
                },
                Some("itemSet") => match (text(&a["item"]), item_settings(&a["fields"])) {
                    (Some(item), Some(fields)) => Ask::ItemSet {
                        item,
                        fields,
                        rev: a["rev"].as_u64(),
                    },
                    _ => Ask::Nothing,
                },
                Some("itemContinue") => match text(&a["item"]) {
                    Some(item) => Ask::ItemContinue { item },
                    None => Ask::Nothing,
                },
                Some("itemAdd") => match (text(&a["parent"]), text(&a["title"])) {
                    (Some(parent), Some(title)) => Ask::ItemAdd {
                        parent,
                        title: title
                            .chars()
                            .take(ITEM_TITLE_MAX)
                            .collect::<String>()
                            .trim_end()
                            .to_string(),
                    },
                    _ => Ask::Nothing,
                },
                Some("itemMove") => match text(&a["item"]) {
                    Some(item) => Ask::ItemMove {
                        item,
                        parent: text(&a["parent"]),
                        before: text(&a["before"]),
                        after: text(&a["after"]).filter(|_| text(&a["before"]).is_none()),
                    },
                    None => Ask::Nothing,
                },
                Some("itemDelete") => match text(&a["item"]) {
                    Some(item) => Ask::ItemDelete {
                        item,
                        with_children: a["withChildren"] == true,
                    },
                    None => Ask::Nothing,
                },
                Some(op @ ("paneClose" | "paneExpand" | "paneFocus")) => match text(&a["chat"]) {
                    Some(chat) => Ask::Pane {
                        op: match op {
                            "paneClose" => PaneOp::Close,
                            "paneExpand" => PaneOp::Expand,
                            _ => PaneOp::Focus,
                        },
                        chat,
                    },
                    None => Ask::Nothing,
                },
                Some("paneLayout") => a["mode"]
                    .as_str()
                    .and_then(Layout::of)
                    .map_or(Ask::Nothing, Ask::PaneLayout),
                Some("paneSplit") => Ask::PaneSplit,
                Some("historyPick") => text(&a["id"]).map_or(Ask::Nothing, Ask::HistoryPick),
                Some("historyDays") => match a["days"].as_u64() {
                    Some(d @ (1 | 7 | 30)) => Ask::HistoryDays(d as u32),
                    _ => Ask::Nothing,
                },
                Some("historySearch") => Ask::HistorySearch(
                    a["text"]
                        .as_str()
                        .map(str::trim)
                        .unwrap_or("")
                        .chars()
                        .take(200)
                        .collect(),
                ),
                Some("resume") => text(&a["id"]).map_or(Ask::Nothing, Ask::Resume),
                Some("resumeOther") => text(&a["id"]).map_or(Ask::Nothing, Ask::Handover),
                Some("openFile") => match (text(&a["chat"]), text(&a["path"])) {
                    (Some(chat), Some(path)) => Ask::OpenFile { chat, path },
                    _ => Ask::Nothing,
                },
                Some("openSub") => match (text(&a["chat"]), text(&a["item"])) {
                    (Some(chat), Some(item)) => Ask::OpenSub { chat, item },
                    _ => Ask::Nothing,
                },
                Some("handoverTo") => match (text(&a["chat"]), text(&a["account"])) {
                    (Some(chat), Some(account)) => Ask::HandoverTo {
                        chat,
                        account,
                        way: text(&a["way"]).filter(|w| w == "summary" || w == "transcript"),
                    },
                    _ => Ask::Nothing,
                },
                Some("newEarlier") => match text(&a["account"]) {
                    Some(account) => Ask::Earlier {
                        account,
                        cwd: text(&a["cwd"]).unwrap_or_default(),
                    },
                    None => Ask::Nothing,
                },
                Some("newStart") if text(&a["resume"]).is_some() => Ask::ResumeWith {
                    chat: text(&a["resume"]).unwrap_or_default(),
                    prompt: text(&a["task"]),
                },
                Some("newStart") => match text(&a["account"]) {
                    Some(account) => {
                        let start = Start {
                            account,
                            folder: text(&a["cwd"]),
                            prompt: text(&a["task"]),
                            nickname: text(&a["nickname"]),
                        };
                        let mode = a["mode"].as_str().and_then(start_mode).map(str::to_string);
                        // "Yeni worktree" (or "Otomatik" on a folder with open chats): `worktree`; v2 named a branch.
                        let worktree = a["worktree"] == true || text(&a["branch"]).is_some();
                        match (text(&a["model"]), text(&a["level"]), mode, worktree) {
                            (None, None, None, false) => Ask::Start(start),
                            (model, level, mode, worktree) => Ask::StartWith {
                                start,
                                model,
                                level,
                                mode,
                                worktree,
                            },
                        }
                    }
                    None => Ask::Nothing,
                },
                _ => Ask::Nothing,
            }
        }
        Some("commandBar") => Ask::Palette((m["mode"] == "commands").then(|| ">".to_string())),
        _ => Ask::Nothing,
    }
}

/// The agent's mode for the work mode picked in the new agent dialog (v2's `mode`: "Her şeyi
/// sor", "Düzenlemeleri onayla", "Önce plan", "Otomatik"), as Claude Code names its modes; the
/// hub sets it before the first message. "Her şeyi sor" is the default, so none. "Otomatik"
/// asks for the mode that acts without asking: the hub never starts in it and says so in the
/// chat (notice `setting_auto_mode`); an agent with no such mode says that it has none
/// (`setting_not_offered`).
pub fn start_mode(v2: &str) -> Option<&'static str> {
    match v2 {
        "edits" => Some("acceptEdits"),
        "plan" => Some("plan"),
        "auto" => Some("bypassPermissions"),
        _ => None,
    }
}

/// The longest "Şuradan devam" menu.
pub const EARLIER_MAX: usize = 20;

/// The new agent dialog's "Şuradan devam" menu (`areaMsg {op: "newEarlier", account, cwd,
/// list}`): the closed chats (`chats.history`, newest first) of `account` in `folder`, as
/// `{id, title, at}`.
pub fn earlier(history: &[Value], account: &str, cwd: &str, folder: &str) -> Value {
    let list: Vec<Value> = history
        .iter()
        .filter(|c| c["account"] == account && c["folder"] == folder)
        .take(EARLIER_MAX)
        .map(|c| {
            let row = history_row(c);
            json!({ "id": row["id"], "title": row["title"], "at": row["at"] })
        })
        .collect();
    area_msg(json!({ "op": "newEarlier", "account": account, "cwd": cwd, "list": list }))
}

/// Why the hub refused to start an agent, in the page's language, from the code and args it
/// gives beside its English message (`agent.start`'s error `detail {code, args}`: a folder,
/// a worktree, an account or a name that will not do). `None` for a code this pane does not know, an arg that is missing, and
/// an English page: the hub's message is the English line.
pub fn refusal(detail: &Value) -> Option<String> {
    refusal_in(language(), detail)
}

/// [`refusal`] in `lang`.
pub fn refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    let args = &detail["args"];
    let folder = || args["folder"].as_str();
    // The system's own words stay; "permission denied" is the hub's, for no access.
    let why = || {
        args["error"].as_str().map(|e| match e {
            "permission denied" => "izin yok",
            e => e,
        })
    };
    let allow = "Başka bir klasör seç ya da ona erişim izni ver.";
    Some(match detail["code"].as_str()? {
        "folder_none" => "Ajanın çalışacağı klasör verilmedi. Bir klasör seç.".to_string(),
        "folder_not_full_path" => format!(
            "\"{}\" klasörü tam yol değil. Klasörü yeniden seç.",
            folder()?
        ),
        "folder_missing" => format!(
            "\"{}\" klasörü yok. Başka bir klasör seç ya da önce onu oluştur.",
            folder()?
        ),
        "folder_unreachable" => match why()? {
            "izin yok" => format!(
                "\"{}\" klasörüne ulaşılamıyor: izin yok. {allow}",
                folder()?
            ),
            e => format!("\"{}\" klasörüne ulaşılamıyor: {e}.", folder()?),
        },
        "folder_is_file" => format!(
            "\"{}\" bir dosya, klasör değil. İçinde olduğu klasörü seç.",
            folder()?
        ),
        "folder_unreadable" => format!("\"{}\" klasörü okunamıyor: {}. {allow}", folder()?, why()?),
        // "Yeni worktree" (the dialog's "Çalışma yeri"): the folder is in no repository, or git
        // could not make one (its own words stay).
        // "Hesap ekle" (`accounts.add`).
        "account_exists" => "Bu adla bir hesap zaten var. Başka bir ad seç.".to_string(),
        "accounts_file_unreadable" => format!(
            "Hesap listesi okunamıyor ({}); hiçbir şey değişmedi. Dosyayı düzelt ya da \
             yedeğinden geri al.",
            args["file"].as_str()?
        ),
        // "Kaldır" (`accounts.remove`): chats of the account are not closed.
        "account_busy" => match args["chats"].as_u64()? {
            1 => "Bu hesabın kapanmamış bir sohbeti var. Önce onu kapat, sonra kaldır.".to_string(),
            n => format!("Bu hesabın kapanmamış {n} sohbeti var. Önce onları kapat, sonra kaldır."),
        },
        "worktree_no_repo" => format!(
            "\"{}\" bir git deposunda değil; ondan worktree açılamaz. \"Ana klasör\"ü seç ya \
             da bir depodaki klasörü seç.",
            folder()?
        ),
        "worktree_failed" => format!(
            "\"{}\" için yeni worktree açılamadı: {}",
            folder()?,
            args["error"].as_str()?
        ),
        // The account and the name.
        "account_missing" => "Hangi hesapla çalışacağı verilmedi. Bir hesap seç.".to_string(),
        "account_invalid" => format!(
            "\"{}\" bir hesap adı olamaz: yalnız harf, rakam, nokta, alt çizgi ve tire.",
            args["account"].as_str()?
        ),
        "account_folder_failed" => format!(
            "\"{}\" hesabının klasörü açılamadı: {}.",
            args["account"].as_str()?,
            why()?
        ),
        "nickname_too_long" => format!(
            "Ad çok uzun: en çok {} karakter olabilir.",
            args["max"].as_u64()?
        ),
        "nickname_taken" => format!(
            "\"{}\" başka bir sohbetin adı. Başka bir ad seç.",
            args["nickname"].as_str()?
        ),
        // `agent.start` (and so an item's "Ajan başlat"), the account with as many agents at
        // work as `accounts.parallelPerAccount` allows (srgfc4's #875; their words).
        "account_parallel_full" => format!(
            "\"{}\" hesabında sınırı kadar ajan çalışıyor ({}). Biri bitince başlat ya da \
             başka bir hesap seç.",
            args["account"].as_str()?,
            args["most"].as_u64()?
        ),
        // A project's item the hub has not (dvvkc0's code: an item, a parent or one beside it
        // named by an id or a title): gone since the page read the project.
        "item_unknown" => format!(
            "\"{}\" diye bir madde bu projede yok; bu arada silinmiş olabilir.",
            args["ref"]
                .as_str()
                .map(str::trim)
                .filter(|r| !r.is_empty())?
        ),
        // The settings' reach file (`reach.set`, `reach.unlink`): Uşak 93's words.
        "reach_file_unreadable" => format!(
            "Erişim ayarı dosyası okunamıyor ({}); üstüne yazılmadı. Dosyayı düzelt ya da sil.",
            why()?
        ),
        // One period, though the system's words may end with their own.
        "reach_save_failed" => format!(
            "Ayar kaydedilemedi: {}.",
            why()?.trim_end().trim_end_matches('.')
        ),
        // `chat.handover` with a summary, while the chat's turn runs.
        "handover_busy" => "Sohbet iş başında: turu bitince özetle devret, ya da şimdi dökümüyle \
                            devret."
            .to_string(),
        // A message's attachments: the chat pane's lines (a chat's page will say them too).
        _ => return fa_chat_pane::notice::refused_in(lang, detail),
    })
}

/// Why `item.start` ("Ajan başlat") was refused, in the user's language: the account's
/// sign-in or what this computer lacks, as the item's detail says it (not the chat's notice,
/// whose message waits); the item's worktree git could not make (`text`: git's words). `None`
/// for the rest ([`refusal`] then, else the hub's words).
pub fn item_start_refusal(detail: &Value, text: &str) -> Option<String> {
    item_start_refusal_in(language(), detail, text)
}

/// [`item_start_refusal`] in `lang`.
pub fn item_start_refusal_in(lang: Lang, detail: &Value, text: &str) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    let args = &detail["args"];
    let s = |k: &str| args[k].as_str().map(str::trim).filter(|v| !v.is_empty());
    Some(match detail["code"].as_str()? {
        "sign_in_needed" => format!(
            "\"{}\" hesabı Claude Code'a giriş yapmamış. Hesaplar'da \"Giriş yap\"a bas; giriş \
             bitince ajanı yeniden başlat.",
            s("account")?
        ),
        "setup_needed" => {
            let what = match s("what")? {
                "claude" => "Claude Code (`claude` komutu)",
                "node" => "Node.js (`node`)",
                "adapter" => "Claude Code'un ACP bağdaştırıcısı",
                _ => return None,
            };
            match (s("command"), s("url")) {
                (Some(c), _) => format!(
                    "{what} bu bilgisayarda kurulu değil. Bir terminalde şunu çalıştır, sonra \
                     ajanı yeniden başlat: {c}"
                ),
                (None, Some(u)) => format!(
                    "{what} bu bilgisayarda kurulu değil. {u} sayfasındaki gibi kur, sonra ajanı \
                     yeniden başlat."
                ),
                (None, None) => format!("{what} bu bilgisayarda kurulu değil."),
            }
        }
        // v2's refusals, with v3's codes: the page offers no start for these, so the item
        // changed since it was read (it is read again).
        "item_draft" => {
            "Bu madde taslak; taslak bir madde başlatılamaz. Önce planı kabul et.".to_string()
        }
        "item_closed" => match s("status") {
            Some("accepted") => "Bu madde kabul edilmiş; kapanmış bir maddenin ajanı \
                                 başlatılamaz. Yeniden açarsan başlatabilirsin."
                .to_string(),
            Some("dropped") => {
                "Bu madde bırakılmış; bırakılan bir maddenin ajanı başlatılamaz.".to_string()
            }
            _ => "Bu madde kapanmış; ajanı başlatılamaz.".to_string(),
        },
        "item_blocked" => {
            let ids: Vec<&str> = args["blockers"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            if ids.is_empty() {
                "Bu madde henüz bitmemiş maddeleri bekliyor; onlar bitince ajanı başlatabilirsin."
                    .to_string()
            } else {
                format!(
                    "Bu madde henüz bitmemiş maddeleri bekliyor: {}. Onlar bitince ajanı \
                     başlatabilirsin.",
                    ids.join(", ")
                )
            }
        }
        // The item's own settings (its front matter's tool, model, effort, mode, account): each
        // one not right, what it may be.
        "item_run_invalid" => {
            let said: Vec<String> = run_errors_in(lang, args)?
                .into_iter()
                .map(|(_, words)| words)
                .collect();
            format!(
                "Maddenin kendi ayarları uygun değil, ajan başlatılmadı: {}. Maddenin dosyasında \
                 düzelt ya da sil.",
                said.join("; ")
            )
        }
        "item_worktree_failed" => {
            let t = text.trim();
            if t.is_empty() {
                "Maddenin worktree'si ve dalı açılamadı; hiçbir şey değişmedi.".to_string()
            } else {
                format!("Maddenin worktree'si ve dalı açılamadı; hiçbir şey değişmedi. Git: {t}")
            }
        }
        _ => return None,
    })
}

/// Each of an item's agent settings `item_run_invalid` names (its `args`' `errors`), in the
/// page's words: the field, and what is wrong with it and what it may be. In English, the
/// hub's own words for each. `None` when it names none.
fn run_errors_in(lang: Lang, args: &Value) -> Option<Vec<(String, String)>> {
    let said: Vec<(String, String)> = args["errors"]
        .as_array()?
        .iter()
        .map(|e| {
            let field = e["field"].as_str().unwrap_or("").to_string();
            if lang == Lang::En {
                let words = e["message"].as_str().unwrap_or("").trim().to_string();
                return (field, words);
            }
            let words = {
                let value = e["value"].as_str().unwrap_or("").trim();
                let allowed: Vec<&str> = e["allowed"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let name = match e["field"].as_str().unwrap_or("") {
                    "tool" => "araç",
                    "effort" => "efor",
                    "mode" => "mod",
                    "account" => "hesap",
                    "reviewModel" => "inceleme modeli",
                    "reviewAccount" => "inceleme hesabı",
                    _ => "model",
                };
                match (e["field"].as_str(), value) {
                    (_, "") => format!("{name} yazı olmalı"),
                    (Some("tool"), v) => format!(
                        "araç \"{v}\": maddenin ajanı şimdilik yalnız Claude Code ile çalışır"
                    ),
                    (Some("account" | "reviewAccount"), v) if allowed.is_empty() => {
                        format!("{name} \"{v}\" kullanılamaz")
                    }
                    (Some("account" | "reviewAccount"), v) => format!(
                        "{name} \"{v}\" kullanılamaz; olabilecekler: {}",
                        allowed.join(", ")
                    ),
                    (Some("model" | "reviewModel"), v) => format!(
                        "{name} \"{v}\" bu araçta yok; olabilecekler: {}, ya da tam bir model \
                         adı (claude-opus-5-5 gibi)",
                        allowed.join(", ")
                    ),
                    (_, v) => format!(
                        "{name} \"{v}\" bu araçta yok; olabilecekler: {}",
                        allowed.join(", ")
                    ),
                }
            };
            (field, words)
        })
        .collect();
    (!said.is_empty()).then_some(said)
}

/// Why `items.create` or `item.delete` was refused, in the user's language: no title, no
/// parent, the project's goal, items under it. `None` for the rest ([`refusal`] then, else the
/// hub's words).
pub fn item_add_refusal(detail: &Value) -> Option<String> {
    item_add_refusal_in(language(), detail)
}

/// [`item_add_refusal`] in `lang`.
pub fn item_add_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(match detail["code"].as_str()? {
        "item_title_needed" => "Bir başlık gerekli.".to_string(),
        "item_no_parent" => "Altına eklenecek madde bulunamadı.".to_string(),
        "item_goal_kept" => "Projenin hedefi silinemez.".to_string(),
        "item_has_children" => match detail["args"]["count"].as_u64() {
            Some(n) => format!("Altında {n} madde var; onlarla birlikte silinmeli."),
            None => "Altında maddeler var; onlarla birlikte silinmeli.".to_string(),
        },
        _ => return None,
    })
}

/// Why `item.move` was refused, in the user's language: the project's goal, under itself, a
/// neighbour that is not under the new parent. `None` for the rest ([`refusal`] then, else the
/// hub's words).
pub fn item_move_refusal(detail: &Value) -> Option<String> {
    item_move_refusal_in(language(), detail)
}

/// [`item_move_refusal`] in `lang`.
pub fn item_move_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(
        match detail["code"].as_str()? {
            "item_goal_kept" => "Projenin hedefi taşınamaz.",
            "item_under_itself" => {
                "Bir iş kendi altına ya da altındakilerden birinin altına \
                                    taşınamaz."
            }
            "item_not_sibling" => match detail["args"]["side"].as_str() {
                Some("before") => "Önüne konacağı iş, taşındığı yerde değil.",
                Some("after") => "Ardına konacağı iş, taşındığı yerde değil.",
                _ => return None,
            },
            _ => return None,
        }
        .to_string(),
    )
}

/// The most characters of an item's title, as the hub keeps it.
pub const ITEM_TITLE_MAX: usize = 200;
/// The most characters of an item's description, as the hub keeps it.
pub const ITEM_TEXT_MAX: usize = 50_000;
/// The most acceptance criteria of an item, as the hub keeps them.
pub const ITEM_CRITERIA_MAX: usize = 50;
/// The most characters of one acceptance criterion, as the hub keeps it.
pub const ITEM_CRITERION_MAX: usize = 1000;
/// The most flags of an item, as the hub keeps them.
pub const ITEM_FLAGS_MAX: usize = 20;
/// An item's agent settings the page writes (`item.set`'s): what its agent and its reviewer
/// start with.
pub const ITEM_SETTINGS: [&str; 7] = [
    "tool",
    "model",
    "effort",
    "mode",
    "account",
    "reviewModel",
    "reviewAccount",
];
/// The most characters of one of an item's agent settings, as the hub takes it.
pub const ITEM_SETTING_MAX: usize = 200;
/// The most characters of a project's title, as the hub keeps it.
pub const PROJECT_TITLE_MAX: usize = 200;
/// The most characters of the branch a project's items start from, as the hub keeps it.
pub const PROJECT_BRANCH_MAX: usize = 200;

/// The most notices of projects agents made kept at once ([`Shell::made`]): the newest.
pub const MADE_MAX: usize = 5;

/// A project an agent made (`projects.created {project, title, folder, personal, by: {chat,
/// nickname}}`) as the notice says it: `{project, title, folder, by}`, `by` the agent's
/// nickname (else its chat's key), the title the project's id when it has none, each cut where
/// a line can hold it. None without the project's id or its folder.
pub fn made_by_agent(ev: &Value) -> Option<Value> {
    let cut = |v: &Value, n: usize| -> Option<String> {
        let t = v.as_str()?.trim();
        (!t.is_empty()).then(|| t.chars().take(n).collect())
    };
    let project = cut(&ev["project"], 100)?;
    let folder = cut(&ev["folder"], 1000)?;
    let title = cut(&ev["title"], PROJECT_TITLE_MAX).unwrap_or_else(|| project.clone());
    let by = cut(&ev["by"]["nickname"], 100)
        .or_else(|| cut(&ev["by"]["chat"], 100))
        .unwrap_or_default();
    Some(json!({ "project": project, "title": title, "folder": folder, "by": by }))
}

/// Why `project.delete` was refused, in the user's language: the app's only, no such project,
/// its files not where Faustian keeps a project's. `None` for the rest ([`refusal`] then, else
/// the hub's words, v2's English ones).
pub fn project_delete_refusal(detail: &Value) -> Option<String> {
    project_delete_refusal_in(language(), detail)
}

/// [`project_delete_refusal`] in `lang`.
pub fn project_delete_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(
        match detail["code"].as_str()? {
            "project_delete_ui_only" => "İzin yok: projeleri yalnız kullanıcı siler.",
            "project_missing" => "Bu proje artık yok.",
            "project_delete_outside" => {
                "Projenin dosyaları Faustian'ın bir projeyi tuttuğu yerde değil; hiçbir şey \
                 silinmedi."
            }
            _ => return None,
        }
        .to_string(),
    )
}

/// Why `project.forget` was refused, in the user's language: the app's only, no such project.
/// `None` for the rest ([`refusal`] then, else the hub's words).
pub fn project_forget_refusal(detail: &Value) -> Option<String> {
    project_forget_refusal_in(language(), detail)
}

/// [`project_forget_refusal`] in `lang`.
pub fn project_forget_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(
        match detail["code"].as_str()? {
            "project_forget_ui_only" => "İzin yok: projeleri listeden yalnız kullanıcı kaldırır.",
            "project_missing" => "Bu proje artık yok.",
            _ => return None,
        }
        .to_string(),
    )
}

/// What "Projeyi kaldır" came to, in v2's words: project `title` off the list, its files where
/// they were (`files` false), or its item files deleted too, the code in its folder kept.
pub fn project_removed(title: &str, files: bool) -> String {
    project_removed_in(language(), title, files)
}

/// [`project_removed`] in `lang`.
pub fn project_removed_in(lang: Lang, title: &str, files: bool) -> String {
    let title: String = title.chars().take(80).collect();
    match (files, lang) {
        (true, Lang::Tr) => {
            format!("{title} kaldırıldı ve iş dosyaları silindi. Klasördeki kod yerinde.")
        }
        (false, Lang::Tr) => format!(
            "{title} listeden kaldırıldı. Dosyaları yerinde; aynı klasörde yeni proje açarsan \
             geri gelir."
        ),
        (true, Lang::En) => {
            format!(
                "{title} was removed and its item files deleted. The code in the folder is kept."
            )
        }
        (false, Lang::En) => format!(
            "{title} was taken off the list. Its files are kept; a new project in the same \
             folder brings it back."
        ),
    }
}

/// Why `project.create` was refused, in the user's language: no such folder, no title, a
/// project there already (v2's English words, which the hub gives; their codes when it gives
/// them); and an agent's refusals by their codes (agents may not make projects; a folder outside
/// its own, the home folder, Faustian's data), which the user's own "Yeni proje" never gets but
/// an agent's project is told in. `None` for the rest ([`refusal`] then, else the hub's words).
pub fn project_create_refusal(detail: &Value, text: &str) -> Option<String> {
    project_create_refusal_in(language(), detail, text)
}

/// [`project_create_refusal`] in `lang`.
pub fn project_create_refusal_in(lang: Lang, detail: &Value, text: &str) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    let by_code = match detail["code"].as_str() {
        Some("project_folder_missing") => Some("folder"),
        Some("project_title_needed") => Some("title"),
        Some("project_exists") => Some("exists"),
        Some("project_create_ui_only") => Some("ui"),
        Some("project_create_off") => Some("off"),
        Some("project_create_outside") => Some("outside"),
        Some("project_create_home") => Some("home"),
        Some("project_create_data") => Some("data"),
        _ => None,
    };
    let by_text = match text.trim() {
        "the folder does not exist" => Some("folder"),
        "a project needs a title" => Some("title"),
        "this folder already has a project" => Some("exists"),
        _ => None,
    };
    Some(
        match by_code.or(by_text)? {
            "folder" => "Bu klasör yok. Başka bir klasör seç.",
            "title" => "Bir başlık gerekli.",
            "exists" => "Bu klasörde zaten bir proje var. Listeden seç ya da başka bir klasör seç.",
            "off" => "Ajanların proje açması kapalı; Ayarlar'dan açılabilir.",
            "outside" => {
                "Bu klasör ajanın klasörünün dışında. Ajan yalnız kendi klasöründe, onun içindeki bir klasörde ya da ulaşabildiği bir sohbetin klasöründe proje açabilir."
            }
            "home" => "Ev klasörünün kendisi proje yapılamaz.",
            "data" => "Bu klasör Faustian'ın kendi verisi; proje yapılamaz.",
            _ => "Proje yalnız Faustian uygulamasından açılabilir.",
        }
        .to_string(),
    )
}

/// What `project.commit` answered, in v2's words: "İşlendi: <the message's first line>", or
/// "İşlenecek proje değişikliği yok." when nothing changed.
pub fn project_committed(answer: &Value) -> String {
    project_committed_in(language(), answer)
}

/// [`project_committed`] in `lang`.
pub fn project_committed_in(lang: Lang, answer: &Value) -> String {
    let head = answer["message"]
        .as_str()
        .and_then(|m| m.lines().next())
        .unwrap_or("");
    match (answer["committed"] == true, lang) {
        (true, Lang::Tr) => format!("İşlendi: {head}"),
        (true, Lang::En) => format!("Committed: {head}"),
        (false, Lang::Tr) => "İşlenecek proje değişikliği yok.".to_string(),
        (false, Lang::En) => "There are no project changes to commit.".to_string(),
    }
}

/// Why `project.commit` did not commit, in the user's language, by its code: none for one the
/// pane has no words for (the hub's are said then). A hook's or git's own last line (`said`)
/// is said after the pane's words.
pub fn project_commit_refusal(detail: &Value) -> Option<String> {
    project_commit_refusal_in(language(), detail)
}

/// [`project_commit_refusal`] in `lang`.
pub fn project_commit_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    let words = match detail["code"].as_str()? {
        "project_commit_identity" => {
            "Git kimin işlediğini bilmiyor: adını ve e-postanı ayarla (git config user.name ve user.email), sonra yeniden dene. Hiçbir şey işlenmedi."
        }
        "project_commit_refused" => {
            "Git proje dosyalarını işlemedi: deponun bir kancası (hook) ya da git kendisi durdurdu. Hiçbir şey işlenmedi."
        }
        "project_commit_no_repo" => {
            "Bu projenin klasörü bir git deposunda değil; işlenecek bir şey yok."
        }
        "project_commit_personal" => {
            "Kişisel proje deponun dışında tutulur; işlenecek bir şey yok."
        }
        "project_commit_ui_only" | "project_commit_user_only" => {
            "Proje değişikliklerini yalnız kullanıcı, Faustian uygulamasından işler."
        }
        // Not the window that started the hub (plan/19 §3).
        "proven_window_only" => {
            "Bunu yalnız hub'ı başlatan Faustian penceresi yapabilir. Faustian penceresinden \
             onaylayın."
        }
        _ => return None,
    };
    let said = detail["args"]["said"].as_str().map(str::trim).unwrap_or("");
    Some(if said.is_empty() {
        words.to_string()
    } else {
        format!("{words} Git: {said}")
    })
}

/// The fields of an item the page writes (`itemEdit`'s `fields`), as `item.edit` takes them:
/// the title trimmed (none when empty: the hub refuses it), the description as written, the
/// criteria trimmed with the empty ones left out; each cut where the hub cuts it. The flags: the
/// words the hub makes a flag of (one with a letter or a digit), as many as it keeps; the ids it
/// waits for, trimmed, each once. `None` when it holds none of them.
fn item_fields(f: &Value) -> Option<Map<String, Value>> {
    let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    let mut out = Map::new();
    if let Some(t) = f["title"].as_str() {
        let t = cut(t.trim(), ITEM_TITLE_MAX);
        if t.is_empty() {
            return None;
        }
        out.insert("title".into(), json!(t));
    }
    if let Some(d) = f["description"].as_str() {
        out.insert("description".into(), json!(cut(d, ITEM_TEXT_MAX)));
    }
    if let Some(list) = f["criteria"].as_array() {
        let c: Vec<Value> = list
            .iter()
            .filter_map(|c| {
                let t = cut(c["text"].as_str()?.trim(), ITEM_CRITERION_MAX);
                (!t.is_empty()).then(|| json!({"text": t, "done": c["done"] == true}))
            })
            .take(ITEM_CRITERIA_MAX)
            .collect();
        out.insert("criteria".into(), json!(c));
    }
    if let Some(list) = f["flags"].as_array() {
        let flags: Vec<Value> = list
            .iter()
            .filter_map(|w| {
                let w = w.as_str()?.trim();
                w.chars().any(char::is_alphanumeric).then(|| json!(w))
            })
            .take(ITEM_FLAGS_MAX)
            .collect();
        out.insert("flags".into(), json!(flags));
    }
    if let Some(list) = f["blockedBy"].as_array() {
        let mut ids: Vec<Value> = Vec::new();
        for id in list.iter().filter_map(|i| i.as_str()).map(str::trim) {
            if !id.is_empty() && !ids.iter().any(|x| x == id) {
                ids.push(json!(id));
            }
        }
        out.insert("blockedBy".into(), json!(ids));
    }
    (!out.is_empty()).then_some(out)
}

/// The settings of an item the page writes (`itemSet`'s `fields`), as `item.set` takes them:
/// each of [`ITEM_SETTINGS`] given as text, trimmed and cut where the hub cuts it; an empty one
/// takes it out. `None` when it holds none of them.
fn item_settings(f: &Value) -> Option<Map<String, Value>> {
    let mut out = Map::new();
    for k in ITEM_SETTINGS {
        if let Some(v) = f[k].as_str() {
            let v: String = v.trim().chars().take(ITEM_SETTING_MAX).collect();
            out.insert(k.into(), json!(v));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Why `item.set` was refused, in the user's language: the settings not right, each with what
/// it may be (as "Ajan başlat" says them), or nothing to set. `None` for the rest ([`refusal`]
/// then, else the hub's words).
pub fn item_set_refusal(detail: &Value) -> Option<String> {
    item_set_refusal_in(language(), detail)
}

/// [`item_set_refusal`] in `lang`.
pub fn item_set_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(match detail["code"].as_str()? {
        "item_run_invalid" => {
            let said: Vec<String> = run_errors_in(lang, &detail["args"])?
                .into_iter()
                .map(|(_, words)| words)
                .collect();
            format!("Ayarlar kaydedilmedi: {}.", said.join("; "))
        }
        "item_set_nothing" => "Değişen bir ayar yok.".to_string(),
        _ => return None,
    })
}

/// Why the hub refused a change in "MCP sunucuları" (`mcpServers.set`, `.add`, `.remove`), in
/// the user's language, from its code. `None` for a code this pane does not know and an English
/// page: the hub's message is the English line.
pub fn servers_refusal(detail: &Value) -> Option<String> {
    servers_refusal_in(language(), detail)
}

/// [`servers_refusal`] in `lang`.
pub fn servers_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(
        match detail["code"].as_str()? {
            "mcp_unknown_key" => "Bu sunucu artık listede yok.",
            "mcp_nothing_set" => "Değişen bir şey yok.",
            "mcp_bad_name" => "Sunucunun adında yalnız harf, rakam, _, . ve - olabilir.",
            "mcp_no_command" => "Sunucuyu başlatan komutu yaz.",
            "mcp_bad_url" => "http:// ya da https:// ile başlayan bir adres yaz.",
            "mcp_bad_scope" => "Projenin klasörü tam yol olmalı.",
            "mcp_not_own" => {
                "Burada yalnız Faustian'da eklenen sunucu kaldırılır; bunu kapat ya da kendi dosyasından çıkar."
            }
            "mcp_file_unreadable" => "MCP ayarlarının dosyası okunamadı; üzerine yazılmadı.",
            "mcp_file_unwritable" => "MCP ayarları kaydedilemedi.",
            _ => return None,
        }
        .to_string(),
    )
}

/// Why the hub refused a chat's MCP choice (`chat.mcpSet`), in the user's language, from its
/// code: its agent cannot take up its session again (`mcp_no_reload`), or the server is gone.
/// `None` for another code ([`refusal`] then) and an English page.
pub fn chat_mcp_refusal(detail: &Value) -> Option<String> {
    chat_mcp_refusal_in(language(), detail)
}

/// [`chat_mcp_refusal`] in `lang`.
pub fn chat_mcp_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(
        match detail["code"].as_str()? {
            "mcp_no_reload" => {
                "Bu sohbette değiştirilemez: ajan oturumunu yeniden açamıyor; sunucular \
                 değişirse konuşma kaybolur. Yeni bir sohbet Ayarlar'daki gibi alır."
            }
            "mcp_unknown_key" => "Bu sunucu artık listede yok.",
            _ => return None,
        }
        .to_string(),
    )
}

/// Why the hub did not take an answer on an owner card (98k3ly, `owner.answer`), in the user's
/// language, as the card says it. `None` for another refusal.
pub fn owner_refusal(detail: &Value) -> Option<String> {
    owner_refusal_in(language(), detail)
}

/// [`owner_refusal`] in `lang`.
pub fn owner_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    let (tr, en) = match detail["code"].as_str()? {
        "owner_card_not_armed" => (
            "Kart daha yeni açıldı; bir an sonra yeniden onayla.",
            "The card has only just opened; approve again in a moment.",
        ),
        "owner_card_gone" => ("Bu kart artık açık değil.", "This card is no longer open."),
        "proven_window_only" => (
            "Kartı yalnız hub'ı başlatan pencere cevaplar.",
            "Only the window that started the hub answers the card.",
        ),
        _ => return None,
    };
    Some(if lang == Lang::En { en } else { tr }.to_string())
}

/// Each setting `item.set` refused (`item_run_invalid`), by field, in the user's language: the
/// page says it next to the field. `None` for another refusal.
pub fn item_set_fields_refused(detail: &Value) -> Option<Value> {
    item_set_fields_refused_in(language(), detail)
}

/// [`item_set_fields_refused`] in `lang`.
pub fn item_set_fields_refused_in(lang: Lang, detail: &Value) -> Option<Value> {
    if detail["code"] != "item_run_invalid" {
        return None;
    }
    let mut out = Map::new();
    for (field, words) in run_errors_in(lang, &detail["args"])? {
        match out.get_mut(&field) {
            Some(Value::String(w)) => *w = format!("{w}; {words}"),
            _ => {
                out.insert(field, json!(words));
            }
        }
    }
    Some(Value::Object(out))
}

/// Why `item.edit` was refused, in the user's language: no title, or the item would wait for
/// itself or for an item that waits for it. `None` for the rest ([`refusal`] then, else the
/// hub's words).
pub fn item_edit_refusal(detail: &Value) -> Option<String> {
    item_edit_refusal_in(language(), detail)
}

/// [`item_edit_refusal`] in `lang`.
pub fn item_edit_refusal_in(lang: Lang, detail: &Value) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(
        match detail["code"].as_str()? {
            "item_title_needed" => "Bir başlık gerekli.",
            "item_waits_for_itself" => "Bir iş kendini bekleyemez.",
            "item_dependency_cycle" => {
                "Bu bekleyişler bir döngü oluşturur: işlerden biri \
                                        kendini beklemiş olur."
            }
            _ => return None,
        }
        .to_string(),
    )
}

/// What a reopened item's answer says of its comment when it reached no agent (`item.reopen`,
/// `item.setStatus` to reopened: the hub sends it to the item's last worker chat, #853): no chat
/// worked on the item (`sent: null`), or it could not be sent there (`notSent {message,
/// detail}`, its words as `item.continue`'s). `None` when it went (`sent {chat, resumed}`), or
/// the answer says nothing of it (another status).
pub fn reopen_unsent(answer: &Value) -> Option<String> {
    let o = answer.as_object()?;
    if !o.get("sent").is_some_and(Value::is_null) {
        return None;
    }
    match o.get("notSent").filter(|n| !n.is_null()) {
        Some(n) => {
            let (detail, text) = (&n["detail"], n["message"].as_str().unwrap_or_default());
            let why = item_continue_refusal(detail, text)
                .or_else(|| refusal(detail))
                .unwrap_or_else(|| text.to_string());
            Some(format!(
                "{} {why}",
                say(
                    "Madde yeniden açıldı ama yorum ajanına gidemedi:",
                    "The item was reopened, but the comment did not reach its agent:"
                )
            ))
        }
        None => Some(
            say(
                "Madde yeniden açıldı; üzerinde çalışmış bir sohbet olmadığı için yorum hiçbir \
                 ajana gitmedi.",
                "The item was reopened; no chat worked on it, so the comment reached no agent.",
            )
            .to_string(),
        ),
    }
}

/// Why `item.continue` ("Sürdür") was refused, in the user's language: no chat worked on the
/// item yet, its chat is gone with no session to take up, no account is known to take it up
/// with; the account's sign-in or what this computer lacks as for a start. `None` for the
/// rest ([`refusal`] then, else the hub's words).
pub fn item_continue_refusal(detail: &Value, text: &str) -> Option<String> {
    item_continue_refusal_in(language(), detail, text)
}

/// [`item_continue_refusal`] in `lang`.
pub fn item_continue_refusal_in(lang: Lang, detail: &Value, text: &str) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    Some(match detail["code"].as_str()? {
        "item_no_chat" => {
            "Bu maddede henüz hiçbir ajan çalışmadı; sürdürülecek sohbet yok. Ajanı başlat."
                .to_string()
        }
        "item_chat_gone" => "Maddenin sohbeti silinmiş ve sürdürülecek oturumu yok. Ajanı \
                             yeniden başlat."
            .to_string(),
        "account_missing" => "Maddenin hangi hesapla çalıştığı bilinmiyor; sohbeti sürdürülemez. \
                              Ajanı yeniden başlat."
            .to_string(),
        "sign_in_needed" | "setup_needed" => return item_start_refusal_in(lang, detail, text),
        _ => return None,
    })
}

/// The new agent dialog's answer: started, or why not (`areaMsg {op: "newDone"}`).
pub fn new_done(error: Option<&str>) -> Value {
    match error {
        None => area_msg(json!({"op": "newDone", "ok": true})),
        Some(e) => area_msg(json!({"op": "newDone", "ok": false, "error": e})),
    }
}

/// Lines `new_text` adds and `old_text` loses: what differs once the lines both start and end
/// with are set aside (an edit's diff is the part of the file it changed).
pub fn diff_lines(old_text: &str, new_text: &str) -> (u64, u64) {
    let old: Vec<&str> = old_text.lines().collect();
    let new: Vec<&str> = new_text.lines().collect();
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(new[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (
        (new.len() - head - tail) as u64,
        (old.len() - head - tail) as u64,
    )
}

/// What a chat's edits changed, file by file (v2's `detail.changes`, the right panel's
/// "Değişiklikler"): `{path, dir, name, add, del, item}` from the tool items' diffs, the file
/// changed last first; `dir` is the folder within the chat's (with its "/", empty at its top;
/// a Windows path's too) or the whole one outside it; `item` the id of the item that changed it last (the app's own
/// field: a click on the row shows that card in the chat). `cwds` are the chat's folder as
/// said, then as its agent may say it (its real path: macOS's `/tmp` is `/private/tmp`); the
/// first one a path is in is its top.
pub fn changes(items: &[Value], cwds: &[&str]) -> Vec<Value> {
    // path -> (added, removed, the n of its last change, that item's id)
    let mut files: Vec<(String, u64, u64, u64, Value)> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let at = item["n"].as_u64().unwrap_or(i as u64);
        for d in item["diffs"].as_array().into_iter().flatten() {
            let Some(path) = d["path"].as_str().filter(|p| !p.is_empty()) else {
                continue;
            };
            let (add, del) = diff_lines(
                d["oldText"].as_str().unwrap_or(""),
                d["newText"].as_str().unwrap_or(""),
            );
            match files.iter_mut().find(|f| f.0 == path) {
                Some(f) => {
                    f.1 += add;
                    f.2 += del;
                    if at >= f.3 {
                        f.3 = at;
                        f.4 = item["id"].clone();
                    }
                }
                None => files.push((path.to_string(), add, del, at, item["id"].clone())),
            }
        }
    }
    files.sort_by_key(|f| std::cmp::Reverse(f.3));
    files
        .into_iter()
        .map(|(path, add, del, _, item)| {
            // Windows' paths too: `\` or `/` between the names, `\\?\` before the drive (a
            // canonical path). The part inside the folder is said with `/`, as git says it.
            let plain = |p: &str| p.strip_prefix(r"\\?\").unwrap_or(p).replace('\\', "/");
            let said = plain(&path);
            let inside = cwds.iter().find_map(|cwd| {
                let top = plain(cwd);
                let top = top.trim_end_matches('/');
                said.strip_prefix(top)
                    .filter(|r| !top.is_empty() && r.starts_with('/'))
                    .map(|r| r[1..].to_string())
            });
            let shown = inside.as_deref().unwrap_or(&path);
            let (dir, name) = match shown.rfind(['/', '\\']) {
                Some(i) => (&shown[..=i], &shown[i + 1..]),
                None => ("", shown),
            };
            json!({ "path": path, "dir": dir, "name": name, "add": add, "del": del, "item": item })
        })
        .collect()
}

/// The item as the hub has it now (a CONFLICT's `detail.current`, as `item.get` gives it) put in
/// a project's snapshot over the one read: the fields the snapshot's item has (its status, its
/// revision…), not `item.get`'s own (its dependencies, children, log…). Whether it was there.
pub fn item_now(snapshot: &mut Value, current: &Value) -> bool {
    let (Some(id), Some(now)) = (current["id"].as_str(), current.as_object()) else {
        return false;
    };
    let items = snapshot["items"].as_array_mut().into_iter().flatten();
    let Some(item) = items
        .filter(|i| i["error"].is_null())
        .find(|i| i["id"] == id)
        .and_then(Value::as_object_mut)
    else {
        return false;
    };
    for (k, v) in now {
        if let Some(had) = item.get_mut(k) {
            *had = v.clone();
        }
    }
    true
}

/// The most files the review shows of one chat (the rest: "ve N dosya daha"), the most edits of
/// one file, and the most lines one edit is drawn with (a longer one: "Kodda aç").
pub const REVIEW_FILES_MAX: usize = 40;
pub const REVIEW_EDITS_MAX: usize = 12;
pub const REVIEW_LINES_MAX: usize = 400;
/// The longest review note sent to an agent, in characters.
pub const REVIEW_NOTE_MAX: usize = 20_000;
/// The longest note a work item is reopened with (the hub's `item.reopen` keeps 8000).
pub const REVIEW_REOPEN_MAX: usize = 8_000;

/// What a chat's agent changed, as v2's review draws it (`areaData.review`'s own fields):
/// `files` ([`changes`]' rows, the file changed last first, each with its `edits`: `{item,
/// index, lines: [{m, n, t}], long, more}`), `more` (files past [`REVIEW_FILES_MAX`]), `add` and
/// `del` (lines, all files), `count` (files) and `tests` (`{cmd, status}`, the test commands its
/// agent ran, [`test_command`], in order).
pub fn review_of(items: &[Value], cwds: &[&str]) -> Value {
    let rows = changes(items, cwds);
    let (add, del) = rows.iter().fold((0, 0), |(a, d), f| {
        (
            a + f["add"].as_u64().unwrap_or(0),
            d + f["del"].as_u64().unwrap_or(0),
        )
    });
    let files: Vec<Value> = rows
        .iter()
        .take(REVIEW_FILES_MAX)
        .map(|f| {
            let path = f["path"].as_str().unwrap_or("");
            let mut edits: Vec<Value> = Vec::new();
            for (i, item) in items.iter().enumerate() {
                let id = item["id"].as_str().map_or_else(|| json!(i), |s| json!(s));
                for (k, d) in item["diffs"].as_array().into_iter().flatten().enumerate() {
                    if d["path"] != path {
                        continue;
                    }
                    let start = item["locations"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|l| l["path"] == path)
                        .and_then(|l| l["line"].as_u64());
                    let mut e = edit_lines(
                        d["oldText"].as_str().unwrap_or(""),
                        d["newText"].as_str().unwrap_or(""),
                        start,
                    );
                    e["item"] = id.clone();
                    e["index"] = json!(k);
                    edits.push(e);
                }
            }
            let over = edits.len() > REVIEW_EDITS_MAX;
            edits.truncate(REVIEW_EDITS_MAX);
            if over && let Some(last) = edits.last_mut() {
                last["more"] = json!(true);
            }
            let mut f = f.clone();
            f["edits"] = Value::Array(edits);
            f
        })
        .collect();
    let tests: Vec<Value> = items
        .iter()
        .filter(|i| i["toolKind"] == "execute")
        .filter_map(|i| {
            let cmd = [
                &i["input"]["command"],
                &i["rawInput"]["command"],
                &i["title"],
            ]
            .into_iter()
            .filter_map(Value::as_str)
            .map(|c| c.trim().trim_matches('`').trim())
            .find(|c| !c.is_empty())?;
            test_command(cmd).then(|| {
                let first: String = cmd.lines().next().unwrap_or("").chars().take(200).collect();
                json!({ "cmd": first, "status": i["status"].as_str().unwrap_or("pending") })
            })
        })
        .collect();
    json!({
        "files": files,
        "more": rows.len().saturating_sub(REVIEW_FILES_MAX),
        "add": add,
        "del": del,
        "count": rows.len(),
        "tests": tests,
    })
}

/// One edit's lines as v2's review draws them: `{m, n, t}`, `m` "-" (gone), "+" (new) or ""
/// (kept), `n` its line number in the file (from `start`, the line the agent said the edit is
/// at; a new file's from 1; none when not known) and `t` its text; `long` with no lines when
/// the edit is longer than [`REVIEW_LINES_MAX`] lines, `more` false.
pub fn edit_lines(old_text: &str, new_text: &str, start: Option<u64>) -> Value {
    let old: Vec<&str> = old_text.lines().collect();
    let new: Vec<&str> = new_text.lines().collect();
    if old.len() + new.len() > REVIEW_LINES_MAX {
        return json!({ "lines": [], "long": true, "more": false });
    }
    // The longest common subsequence, from the end: kept[i][j] for old[i..] and new[j..].
    let mut kept = vec![vec![0u16; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            kept[i][j] = if old[i] == new[j] {
                kept[i + 1][j + 1] + 1
            } else {
                kept[i + 1][j].max(kept[i][j + 1])
            };
        }
    }
    let first = start.or(old.is_empty().then_some(1));
    let at = |k: usize| first.map_or(Value::Null, |f| json!(f + k as u64));
    let (mut i, mut j) = (0, 0);
    let mut lines = Vec::new();
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            lines.push(json!({ "m": "", "n": at(j), "t": new[j] }));
            i += 1;
            j += 1;
        } else if i < old.len() && (j == new.len() || kept[i + 1][j] >= kept[i][j + 1]) {
            lines.push(json!({ "m": "-", "n": at(i), "t": old[i] }));
            i += 1;
        } else {
            lines.push(json!({ "m": "+", "n": at(j), "t": new[j] }));
            j += 1;
        }
    }
    json!({ "lines": lines, "long": false, "more": false })
}

/// Whether a command an agent ran is a test run (the review's "Testler"): one of its words is
/// `test` (`cargo test`, `npm test`, `go test`), `--test` (`node --test`), a `test:` script
/// (`npm run test:unit`) or a test runner's own name.
pub fn test_command(cmd: &str) -> bool {
    const RUNNERS: [&str; 9] = [
        "pytest", "jest", "vitest", "mocha", "rspec", "phpunit", "ctest", "nextest", "tox",
    ];
    cmd.split(|c: char| c.is_whitespace() || ";&|()".contains(c))
        .map(|w| w.rsplit('/').next().unwrap_or(w))
        .any(|w| w == "test" || w == "--test" || w.starts_with("test:") || RUNNERS.contains(&w))
}

/// A chat's subagents as v2's right panel lists them ("Alt ajanlar"): `{title, type, steps,
/// state, id}` from its subagent items, the newest first; `type` is its agent's ("Explore") when
/// the title is another, as the chat's box tags it; `state` is the hub's (running, completed,
/// failed), `steps` its tool calls and `id` its item's (a click on the row shows its box in the
/// chat).
pub fn subagents(items: &[Value]) -> Vec<Value> {
    let mut subs: Vec<&Value> = items.iter().filter(|i| i["kind"] == "subagent").collect();
    subs.sort_by_key(|i| std::cmp::Reverse(i["n"].as_u64().unwrap_or(0)));
    subs.into_iter()
        .map(|i| {
            let title = [&i["title"], &i["agentType"]]
                .into_iter()
                .filter_map(Value::as_str)
                .find(|t| !t.trim().is_empty())
                .unwrap_or("");
            let steps = i["toolsTotal"]
                .as_u64()
                .unwrap_or_else(|| i["tools"].as_array().map_or(0, |t| t.len() as u64));
            let kind = i["agentType"]
                .as_str()
                .map(str::trim)
                .filter(|k| !k.is_empty() && *k != title);
            json!({
                "title": title,
                "type": kind,
                "steps": steps,
                "state": i["state"].as_str().unwrap_or(""),
                "id": i["id"].clone(),
            })
        })
        .collect()
}

/// The shown chat's right panel as v2 reads it (`areaData.detail`): its changed files and its
/// subagents; the previews and terminal are not filled.
pub fn detail(chat: &str, changes: Vec<Value>, subagents: Vec<Value>) -> Value {
    json!({
        "id": chat,
        "files": [],
        "changes": changes,
        "subagents": subagents,
        "terminal": [],
        "select": null,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_to_install_reaches_the_page_as_the_hub_says_it() {
        let answer = json!({"accounts": [], "setup": [
            {"what": "node", "command": "brew install node", "url": "https://nodejs.org"},
            {"what": "python", "command": "x"},
            {"what": "adapter", "command": "npm install x", "url": 3, "more": true},
            {"command": "no what"},
            {"what": "claude", "command": "  "}
        ]});
        let setup = setup_of(&answer);
        assert_eq!(
            setup,
            [
                json!({"what": "node", "command": "brew install node", "url": "https://nodejs.org"}),
                json!({"what": "adapter", "command": "npm install x"}),
                json!({"what": "claude"}),
            ]
        );
        assert!(
            setup_of(&json!({"accounts": []})).is_empty(),
            "a hub before it"
        );
        let shell = Shell {
            setup,
            ..Shell::default()
        };
        assert_eq!(shell.state()["setup"][1]["what"], "adapter");
        assert_eq!(Shell::default().state()["setup"], json!([]));
    }

    #[test]
    fn a_refused_folder_is_said_in_turkish_by_its_code() {
        use serde_json::json;
        let say = |code: &str, args: Value| {
            super::refusal_in(super::Lang::Tr, &json!({"code": code, "args": args}))
        };
        assert_eq!(
            say("folder_missing", json!({"folder": "/w/gone"})).as_deref(),
            Some("\"/w/gone\" klasörü yok. Başka bir klasör seç ya da önce onu oluştur.")
        );
        assert_eq!(
            say(
                "folder_unreachable",
                json!({"folder": "/w/x", "error": "permission denied"})
            )
            .as_deref(),
            Some(
                "\"/w/x\" klasörüne ulaşılamıyor: izin yok. Başka bir klasör seç ya da ona \
                 erişim izni ver."
            )
        );
        assert_eq!(
            say(
                "folder_unreadable",
                json!({"folder": "/w/x", "error": "Input/output error"})
            )
            .as_deref(),
            Some(
                "\"/w/x\" klasörü okunamıyor: Input/output error. Başka bir klasör seç ya da \
                 ona erişim izni ver."
            )
        );
        for code in ["folder_none", "folder_not_full_path", "folder_is_file"] {
            assert!(say(code, json!({"folder": "/w/x"})).is_some(), "{code}");
        }
        assert_eq!(
            say("nickname_taken", json!({"nickname": "Ada"})).as_deref(),
            Some("\"Ada\" başka bir sohbetin adı. Başka bir ad seç.")
        );
        assert_eq!(
            say(
                "account_parallel_full",
                json!({"account": "claude", "most": 2})
            )
            .as_deref(),
            Some(
                "\"claude\" hesabında sınırı kadar ajan çalışıyor (2). Biri bitince başlat ya \
                 da başka bir hesap seç."
            )
        );
        assert_eq!(
            say("account_parallel_full", json!({"account": "claude"})),
            None
        );
        assert_eq!(
            say("item_unknown", json!({"ref": "k9x8y7"})).as_deref(),
            Some("\"k9x8y7\" diye bir madde bu projede yok; bu arada silinmiş olabilir.")
        );
        assert_eq!(say("item_unknown", json!({"ref": " "})), None);
        assert_eq!(
            say("nickname_too_long", json!({"max": 200})).as_deref(),
            Some("Ad çok uzun: en çok 200 karakter olabilir.")
        );
        assert_eq!(
            say("worktree_no_repo", json!({"folder": "/w/x"})).as_deref(),
            Some(
                "\"/w/x\" bir git deposunda değil; ondan worktree açılamaz. \"Ana klasör\"ü \
                 seç ya da bir depodaki klasörü seç."
            )
        );
        assert_eq!(
            say(
                "worktree_failed",
                json!({"folder": "/w/x", "error": "fatal: a branch named 'f/1' already exists"})
            )
            .as_deref(),
            Some(
                "\"/w/x\" için yeni worktree açılamadı: fatal: a branch named 'f/1' already exists"
            )
        );
        // An attachment the hub refuses: the chat pane's line.
        assert_eq!(
            say("attachment_too_many", json!({"max": 10})).as_deref(),
            Some("Bir mesajda en çok 10 dosya olabilir.")
        );
        assert_eq!(
            say("handover_busy", json!({})).as_deref(),
            Some("Sohbet iş başında: turu bitince özetle devret, ya da şimdi dökümüyle devret.")
        );
        let account = json!({"account": "a b", "error": "permission denied"});
        for code in [
            "account_missing",
            "account_invalid",
            "account_folder_failed",
        ] {
            assert!(say(code, account.clone()).is_some(), "{code}");
        }
        // "Hesap ekle".
        assert_eq!(
            say("account_exists", json!({"id": "claude-is"})).as_deref(),
            Some("Bu adla bir hesap zaten var. Başka bir ad seç.")
        );
        assert_eq!(
            say(
                "accounts_file_unreadable",
                json!({"file": "/d/accounts.json"})
            )
            .as_deref(),
            Some(
                "Hesap listesi okunamıyor (/d/accounts.json); hiçbir şey değişmedi. Dosyayı \
                 düzelt ya da yedeğinden geri al."
            )
        );
        // "Kaldır".
        assert_eq!(
            say("account_busy", json!({"id": "claude", "chats": 2})).as_deref(),
            Some("Bu hesabın kapanmamış 2 sohbeti var. Önce onları kapat, sonra kaldır.")
        );
        assert_eq!(
            say("account_busy", json!({"id": "claude", "chats": 1})).as_deref(),
            Some("Bu hesabın kapanmamış bir sohbeti var. Önce onu kapat, sonra kaldır.")
        );
        assert_eq!(say("account_busy", json!({"id": "claude"})), None);
        // An arg that is missing, a code that is not known, an English page: the hub's words.
        assert_eq!(say("folder_missing", json!({})), None);
        assert_eq!(say("a_new_code", json!({"folder": "/w/x"})), None);
        let known = json!({"code": "folder_none", "args": {}});
        assert_eq!(super::refusal_in(super::Lang::En, &known), None);
    }

    /// A chat's changed files on Windows: a path inside its folder (said with `\`, or `/`, or
    /// from its canonical `\\?\` path) is shown from that folder on with `/`, as on the other
    /// systems; one outside it is shown as it was said.
    #[test]
    fn a_windows_paths_file_is_shown_from_the_chats_folder() {
        let edit = |path: &str| json!({"n": 1, "id": "e", "diffs": [{"path": path, "oldText": "", "newText": "x"}]});
        let shown = |path: &str| {
            let rows = super::changes(&[edit(path)], &[r"C:\w\app", r"\\?\C:\w\app"]);
            (
                rows[0]["dir"].as_str().unwrap().to_string(),
                rows[0]["name"].as_str().unwrap().to_string(),
            )
        };
        let src = ("src/".to_string(), "topla.py".to_string());
        assert_eq!(shown(r"C:\w\app\src\topla.py"), src);
        assert_eq!(shown("C:/w/app/src/topla.py"), src);
        assert_eq!(shown(r"\\?\C:\w\app\src\topla.py"), src);
        assert_eq!(
            shown(r"C:\w\app\topla.py"),
            (String::new(), "topla.py".to_string())
        );
        // Not in it: as said; a folder named as it begins is not it.
        assert_eq!(
            shown(r"C:\w\apps\topla.py"),
            (r"C:\w\apps\".to_string(), "topla.py".to_string())
        );
        // As before on the other systems.
        let rows = super::changes(&[edit("/w/app/src/topla.py")], &["/w/app/", ""]);
        assert_eq!(
            (&rows[0]["dir"], &rows[0]["name"]),
            (&json!("src/"), &json!("topla.py"))
        );
    }

    /// "Ajan başlat"'s refusals (`item.start`, dvvkc0): the hub's code and args in the page's
    /// words; a code it does not know, a missing arg, or an English page: the hub's own text.
    #[test]
    fn an_item_starts_refusals_are_said_in_the_pages_words() {
        let say = |code: &str, args: Value, text: &str| {
            super::item_start_refusal_in(
                super::Lang::Tr,
                &json!({"code": code, "args": args}),
                text,
            )
        };
        assert_eq!(
            say("sign_in_needed", json!({"account": "iş"}), "").as_deref(),
            Some(
                "\"iş\" hesabı Claude Code'a giriş yapmamış. Hesaplar'da \"Giriş yap\"a bas; \
                 giriş bitince ajanı yeniden başlat."
            )
        );
        assert_eq!(say("sign_in_needed", json!({}), ""), None);
        assert_eq!(
            say(
                "setup_needed",
                json!({"what": "node", "command": "brew install node"}),
                ""
            )
            .as_deref(),
            Some(
                "Node.js (`node`) bu bilgisayarda kurulu değil. Bir terminalde şunu çalıştır, \
                 sonra ajanı yeniden başlat: brew install node"
            )
        );
        assert_eq!(say("setup_needed", json!({"what": "python"}), ""), None);
        assert_eq!(
            say("item_worktree_failed", json!({}), " fatal: x ").as_deref(),
            Some("Maddenin worktree'si ve dalı açılamadı; hiçbir şey değişmedi. Git: fatal: x")
        );
        assert_eq!(
            say("item_draft", json!({}), "a draft cannot be started").as_deref(),
            Some("Bu madde taslak; taslak bir madde başlatılamaz. Önce planı kabul et.")
        );
        assert_eq!(
            say("item_closed", json!({"status": "accepted"}), "").as_deref(),
            Some(
                "Bu madde kabul edilmiş; kapanmış bir maddenin ajanı başlatılamaz. Yeniden \
                 açarsan başlatabilirsin."
            )
        );
        assert_eq!(
            say("item_closed", json!({"status": "dropped"}), "").as_deref(),
            Some("Bu madde bırakılmış; bırakılan bir maddenin ajanı başlatılamaz.")
        );
        assert_eq!(
            say(
                "item_blocked",
                json!({"blockers": ["a1b2c3", "m0n1p2"]}),
                ""
            )
            .as_deref(),
            Some(
                "Bu madde henüz bitmemiş maddeleri bekliyor: a1b2c3, m0n1p2. Onlar bitince \
                 ajanı başlatabilirsin."
            )
        );
        assert_eq!(
            say(
                "item_run_invalid",
                json!({"errors": [
                    {"field": "tool", "value": "codex", "allowed": ["claude"]},
                    {"field": "model", "value": "gpt-9", "allowed": ["opus", "haiku"]},
                    {"field": "effort", "value": "turbo", "allowed": ["low", "high"]},
                    {"field": "mode", "value": "", "allowed": []},
                    {"field": "account", "value": "nobody", "allowed": ["claude"]},
                    {"field": "account", "value": "x", "allowed": []}]}),
                "model \"gpt-9\" does not fit"
            )
            .as_deref(),
            Some(
                "Maddenin kendi ayarları uygun değil, ajan başlatılmadı: araç \"codex\": \
                 maddenin ajanı şimdilik yalnız Claude Code ile çalışır; model \"gpt-9\" bu \
                 araçta yok; olabilecekler: opus, haiku, ya da tam bir model adı \
                 (claude-opus-5-5 gibi); efor \"turbo\" bu araçta yok; olabilecekler: low, high; \
                 mod yazı olmalı; hesap \"nobody\" kullanılamaz; olabilecekler: claude; hesap \
                 \"x\" kullanılamaz. Maddenin dosyasında düzelt ya da sil."
            )
        );
        // A reviewer's own (`review.start`): its model and account by their own names.
        assert_eq!(
            say(
                "item_run_invalid",
                json!({"errors": [
                    {"field": "reviewModel", "value": "gpt-9", "allowed": ["opus"]},
                    {"field": "reviewAccount", "value": "nobody", "allowed": ["claude"]}]}),
                "x"
            )
            .as_deref(),
            Some(
                "Maddenin kendi ayarları uygun değil, ajan başlatılmadı: inceleme modeli \
                 \"gpt-9\" bu araçta yok; olabilecekler: opus, ya da tam bir model adı \
                 (claude-opus-5-5 gibi); inceleme hesabı \"nobody\" kullanılamaz; \
                 olabilecekler: claude. Maddenin dosyasında düzelt ya da sil."
            )
        );
        assert_eq!(say("item_run_invalid", json!({"errors": []}), "x"), None);
        assert_eq!(say("a_new_code", json!({}), "x"), None);
        let known = json!({"code": "item_draft", "args": {}});
        assert_eq!(
            super::item_start_refusal_in(super::Lang::En, &known, ""),
            None
        );
    }

    use super::*;

    /// The pane's own words in both languages. (This binary's only test: the language is one
    /// for the process.)
    #[test]
    fn the_panes_words_are_in_both_languages() {
        let sign_in = json!({"command": "claude", "then": "/login"});
        assert_eq!(language(), Lang::Tr);
        assert_eq!(say("Henüz mesaj yok", "No message yet"), "Henüz mesaj yok");
        assert!(sign_in_text(Some(&sign_in)).starts_with("Bu hesabın oturumu kapalı. "));
        set_language(Lang::En);
        assert_eq!(say("Henüz mesaj yok", "No message yet"), "No message yet");
        let how = sign_in_text(Some(&sign_in));
        assert!(
            how.starts_with("This account is signed out. ") && how.ends_with("\nclaude"),
            "{how}"
        );
        assert_eq!(
            sign_in_text(None),
            "This account is signed out; how to sign in could not be read."
        );
        let tz = TimeZone::UTC;
        let now: Timestamp = "2027-01-01T12:00:00Z".parse().unwrap();
        assert_eq!(outcome_text("interrupted", None, now, &tz), "Interrupted");
        assert_eq!(
            not_started_text("sign_in_needed"),
            "Not started · sign-in needed"
        );
        assert_eq!(
            not_started_text("setup_needed"),
            "Not started · setup needed"
        );
        assert_eq!(not_started_text(""), "Not started");
        set_language(Lang::Tr);
        assert_eq!(outcome_text("interrupted", None, now, &tz), "Yarım kaldı");
    }
}
