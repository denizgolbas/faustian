//! Starting an item (`item.start`, dvvkc0): v2's `start` and its window's `item.bind` in one
//! call, so the page needs one button. In three steps, so that one that fails leaves nothing
//! half done:
//!
//! 1. [`check`] writes and makes nothing. It refuses as v2 does: a draft ("accept the plan
//!    first"; v3's code `item_draft`), an item accepted or dropped (`item_closed {status}`),
//!    one blocked by items not done yet (`item_blocked {blockers}`, their ids), no account
//!    (the one given, else the one it last used; `account_missing`). v3 adds `expectRev`, the
//!    revision the caller read, and the hub's own account checks (`account_invalid`,
//!    `sign_in_needed`, `setup_needed`). v3 adds, too, the item's own `tool`, `model`, `effort`,
//!    `mode` and `account` in its front matter ([`run`], 7yk7kf's contract): each used only as
//!    it is right, else refused saying which and why (`item_run_invalid {errors}`).
//! 2. [`worktree`]: in a git repository (unless `folder: "main"`), the item's own worktree and
//!    branch ([`super::git`]), where and as v2 names them: its branch if it has one, else
//!    `faustian/<title>-<id>` from the nearest ancestor's branch (the project's
//!    `branching: nested`, the default) or the base branch. A branch that is there is not
//!    made again (`again: true`). Then the hub starts the agent there with v2's worker prompt
//!    ([`started`], [`super::prompt`]).
//! 3. [`write`], last: the runtime file says the account, the worktree, its base and the chat
//!    (v2's `item.bind`, with v3's `chat` key); the item's file gets `status: running`, its
//!    branch and `owner: agent <tool>` (in place, as [`super::write`] writes: every other byte
//!    stays); its log the start and the chat, in one write.
//!
//! A step that fails takes back what came before it: the hub forgets the chat and
//! [`git::undo`] takes the worktree and the branch away; a file written is put back as it was.
//!
//! Once the chat's agent opened its session, [`session_known`] writes its id in the chat's
//! runtime row (v2 takes a chat up by it). Continuing an item (`item.continue`): its last
//! worker chat ([`last_worker`], v2's `lastChat`), to open; one the hub no longer has is taken
//! up by a new chat with its session id, and [`rebind`] has the row name the new chat.

use super::frontmatter::{self, Scalar};
use super::write::{self, bad, failed};
use super::{Project, Projects, git, model, plain, prompt};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// An item that may start (step 1): what was read, and where it will work.
pub struct Plan<'a> {
    p: &'a Project,
    now: Box<model::Item>,
    /// The item's file as it was read; it is written only if it is still so.
    old: Vec<u8>,
    file: PathBuf,
    runtime_file: PathBuf,
    pub account: String,
    /// The settings the item's agent starts with, as the item writes them ([`run`]).
    pub start_with: Vec<(&'static str, String)>,
    /// What the item asked for and was not taken, said in its log's start.
    warnings: Vec<String>,
    /// The branch and what it is made from, in a git repository (not `folder: "main"`).
    git: Option<(String, String)>,
    base: String,
}

impl Plan<'_> {
    /// The folder the item's project is in (its repository).
    pub fn home(&self) -> &Path {
        &self.p.folder
    }

    /// Where the item's chats are kept.
    pub fn bound(&self) -> Bound {
        Bound {
            runtime_file: self.runtime_file.clone(),
            folder: self.p.folder.clone(),
            project: self.p.id.clone(),
            item: self.now.id.clone(),
        }
    }
}

/// An item's runtime entry, where its chats are kept (v2's `item.bind`).
#[derive(Clone, Debug)]
pub struct Bound {
    runtime_file: PathBuf,
    folder: PathBuf,
    project: String,
    item: String,
}

impl Bound {
    /// Item `item`'s entry in project `p`'s runtime file (`runtime_file`).
    pub(super) fn new(p: &Project, runtime_file: PathBuf, item: &str) -> Self {
        Bound {
            runtime_file,
            folder: p.folder.clone(),
            project: p.id.clone(),
            item: item.to_string(),
        }
    }

    /// The project's folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The project's id.
    pub fn project(&self) -> &str {
        &self.project
    }

    /// The item's id.
    pub fn item(&self) -> &str {
        &self.item
    }

    pub(super) fn runtime_file(&self) -> &Path {
        &self.runtime_file
    }
}

/// The session id of chat `chat` is known (its agent opened or took up a session): its row in
/// the item's runtime says it, as v2's window writes it, so v2 can take the chat up too.
/// Nothing is written when the row says it already, or is gone.
pub fn session_known(b: &Bound, chat: &str, session_id: &str) -> Result<(), HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let (old, mut runtime) = read_runtime(&b.runtime_file, &b.folder);
    if old.is_none() {
        return Ok(());
    }
    let r = item_entry(&mut runtime, &b.item);
    let Some(row) = r
        .get_mut("chats")
        .and_then(Value::as_array_mut)
        .and_then(|l| l.iter_mut().find(|c| c["chat"] == chat))
        .and_then(Value::as_object_mut)
    else {
        return Ok(());
    };
    if row.get("sessionId").and_then(Value::as_str) == Some(session_id) {
        return Ok(());
    }
    row.insert("sessionId".into(), json!(session_id));
    save_runtime(&b.runtime_file, old.as_deref(), &runtime).map(|_| ())
}

/// An item's last worker chat (`item.continue`): v2's `lastChat`, with v3's `chat`.
#[derive(Debug)]
pub struct Last {
    pub project: String,
    pub item: String,
    /// The item's title (v2's label of the answer it is sent: `▣ <title>`).
    pub title: String,
    pub account: String,
    pub session_id: String,
    pub nickname: String,
    pub cwd: PathBuf,
    /// The hub's chat that worked on it, when the row names one.
    pub chat: Option<String>,
    pub bound: Bound,
}

impl Last {
    /// v2's answer, with v3's `chat` (the one to open) and `resumed`: `open` (it was open),
    /// `reopened` (it was closed) or `new` (a new chat took its session up).
    pub fn answer(&self, chat: &str, nickname: &str, resumed: &str) -> Value {
        json!({
            "project": self.project,
            "item": self.item,
            "account": self.account,
            "sessionId": self.session_id,
            "nickname": nickname,
            "cwd": self.cwd.to_string_lossy(),
            "chat": chat,
            "resumed": resumed,
        })
    }
}

/// JavaScript's `a >= b` for two `started` values (v2 compares them so): numbers as numbers,
/// strings as strings, a missing one as 0, anything else false.
fn js_ge(a: &Value, b: &Value) -> bool {
    let num = |v: &Value| match v {
        Value::Null => Some(0.0),
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s
            .trim()
            .parse::<f64>()
            .ok()
            .or_else(|| s.trim().is_empty().then_some(0.0)),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    };
    match (a, b) {
        (Value::String(x), Value::String(y)) => x >= y,
        _ => matches!((num(a), num(b)), (Some(x), Some(y)) if x >= y),
    }
}

/// The item's last worker chat (v2's `item.continue`), or why there is none.
pub fn last_worker(all: &Projects, args: &Map<String, Value>) -> Result<Last, HubError> {
    let p = all.project_for_item(args)?;
    let it = p.item_of(args.get("item").and_then(Value::as_str))?;
    let runtime_file = all.base.join(&p.id).join("runtime.json");
    let (_, runtime) = read_runtime(&runtime_file, &p.folder);
    let r = runtime
        .get("items")
        .and_then(|i| i.get(&it.id))
        .and_then(Value::as_object);
    let workers: Vec<&Map<String, Value>> = r
        .and_then(|r| r.get("chats"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter(|c| c.get("role").and_then(Value::as_str) == Some("worker"))
        .collect();
    let Some(first) = workers.first() else {
        return Err(coded(
            bad("this item has no chat yet; start it"),
            "item_no_chat",
            json!({}),
        ));
    };
    let null = Value::Null;
    let started = |c: &Map<String, Value>| c.get("started").unwrap_or(&null).clone();
    let c = workers.iter().skip(1).fold(*first, |a, b| {
        if js_ge(&started(b), &started(a)) {
            b
        } else {
            a
        }
    });
    let said = |m: Option<&Map<String, Value>>, k: &str| {
        m.and_then(|m| m.get(k))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let account = match said(Some(c), "account") {
        a if a.is_empty() => said(r, "account"),
        a => a,
    };
    let worktree = said(r, "worktree");
    let cwd = if !worktree.is_empty() && Path::new(&worktree).exists() {
        PathBuf::from(worktree)
    } else {
        p.folder.clone()
    };
    Ok(Last {
        project: p.id.clone(),
        item: it.id.clone(),
        title: it.title.clone(),
        account,
        session_id: said(Some(c), "sessionId"),
        nickname: said(Some(c), "nickname"),
        cwd,
        chat: c
            .get("chat")
            .and_then(Value::as_str)
            .filter(|k| !k.is_empty())
            .map(str::to_string),
        bound: Bound {
            runtime_file,
            folder: p.folder.clone(),
            project: p.id.clone(),
            item: it.id.clone(),
        },
    })
}

/// The last worker chat is taken up by the hub's chat `chat`: its row (the one with the session
/// id `last` named) says so from now on.
pub fn rebind(last: &Last, chat: &str) -> Result<(), HubError> {
    let b = &last.bound;
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let (old, mut runtime) = read_runtime(&b.runtime_file, &b.folder);
    let r = item_entry(&mut runtime, &b.item);
    let Some(row) = r
        .get_mut("chats")
        .and_then(Value::as_array_mut)
        .and_then(|l| {
            l.iter_mut().rev().find(|c| {
                c["role"] == "worker" && c["sessionId"].as_str() == Some(&last.session_id)
            })
        })
        .and_then(Value::as_object_mut)
    else {
        return Err(write::conflict("the item's chat changed meanwhile"));
    };
    row.insert("chat".into(), json!(chat));
    save_runtime(&b.runtime_file, old.as_deref(), &runtime).map(|_| ())
}

/// An item started (step 2): where its agent works and what it is told.
#[derive(Debug)]
pub struct Started {
    pub project: String,
    pub item: String,
    pub cwd: PathBuf,
    pub branch: String,
    pub base: String,
    pub account: String,
    pub prompt: String,
    pub label: String,
    /// Its branch was there already.
    pub again: bool,
}

impl Started {
    /// v2's answer (`role: worker`), with v3's `chat`, its `nickname` and `again`.
    pub fn answer(&self, chat: &str, nickname: &str) -> Value {
        json!({
            "project": self.project,
            "item": self.item,
            "cwd": self.cwd.to_string_lossy(),
            "branch": self.branch,
            "base": self.base,
            "account": self.account,
            "prompt": self.prompt,
            "label": self.label,
            "role": "worker",
            "chat": chat,
            "nickname": nickname,
            "again": self.again,
        })
    }
}

/// A refusal with its code and args for the page to say it in its words (`{code, args}`; the
/// message stays v2's English).
fn coded(mut e: HubError, code: &str, args: Value) -> HubError {
    e.detail = json!({"code": code, "args": args}).as_object().cloned();
    e
}

/// v2's `str(v, max)`: a string, at most `max` characters, or empty.
fn text(args: &Map<String, Value>, key: &str, max: usize) -> String {
    match args.get(key) {
        Some(Value::String(s)) => s.chars().take(max).collect(),
        _ => String::new(),
    }
}

/// A runtime file as it is (`None`: not there), and as JSON (v2's `{folder, items}` when not).
pub(super) fn read_runtime(file: &Path, folder: &Path) -> (Option<Vec<u8>>, Map<String, Value>) {
    let bytes = plain::read(file).ok();
    let parsed = bytes
        .as_deref()
        .and_then(|b| serde_json::from_slice::<Value>(b).ok())
        .and_then(|v| v.as_object().cloned());
    let mut r = parsed.unwrap_or_else(|| {
        let mut m = Map::new();
        m.insert("folder".into(), json!(folder.to_string_lossy()));
        m
    });
    if !matches!(r.get("items"), Some(Value::Object(_))) {
        r.insert("items".into(), json!({}));
    }
    (bytes, r)
}

/// The item's entry in a runtime, made as v2 makes it (`rt`) when it has none.
pub(super) fn item_entry<'a>(
    r: &'a mut Map<String, Value>,
    id: &str,
) -> &'a mut Map<String, Value> {
    let items = r
        .get_mut("items")
        .and_then(Value::as_object_mut)
        .expect("items is an object");
    if !matches!(items.get(id), Some(Value::Object(_))) {
        items.insert(
            id.into(),
            json!({"machine": "local", "account": "", "worktree": "", "base": "", "chats": [],
                "question": null, "queued": false, "auto": false}),
        );
    }
    items
        .get_mut(id)
        .and_then(Value::as_object_mut)
        .expect("just made")
}

/// Writes a runtime file as v2 does (JSON with two-space indents, 0600, its folder 0700), only if
/// it is still as it was read: what was written.
pub(super) fn save_runtime(
    file: &Path,
    old: Option<&[u8]>,
    r: &Map<String, Value>,
) -> Result<String, HubError> {
    if let Some(dir) = file.parent() {
        faustian_hub_life::paths::ensure_private_dir(dir)
            .map_err(|e| failed(format!("the runtime folder: {e}")))?;
    }
    let text = serde_json::to_string_pretty(r).unwrap_or_default();
    write::replace(file, old, &text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600));
    }
    Ok(text)
}

/// Deleted items' runtime entries go with them (v2's `removeItem`); the runtime file is written
/// only when one of them had an entry there.
pub fn forget_items(file: &Path, folder: &Path, ids: &[String]) -> Result<(), HubError> {
    let (old, mut r) = read_runtime(file, folder);
    let items = r
        .get_mut("items")
        .and_then(Value::as_object_mut)
        .expect("items is an object");
    let mut any = false;
    for id in ids {
        any |= items.shift_remove(id).is_some();
    }
    if any {
        save_runtime(file, old.as_deref(), &r)?;
    }
    Ok(())
}

/// The fields of an item's front matter its agents start with (7yk7kf's contract): its worker's
/// (`tool`, `model`, `effort`, `mode`, `account`) and its reviewer's (`reviewModel`,
/// `reviewAccount`; the tool is the same).
pub(super) const RUN_FIELDS: [&str; 7] = [
    "tool",
    "model",
    "effort",
    "mode",
    "account",
    "reviewModel",
    "reviewAccount",
];

/// The one tool an item's agent runs with, as a chat's (the hub's `claude_account`).
const RUN_TOOL: &str = "claude";

/// What stands for an account the contract is not asked about ([`run`]): no account's id (not
/// a folder name).
const STAND_IN: &str = "(given)";

/// What an item's agent starts with ([`run`]).
#[derive(Debug, PartialEq)]
pub struct Run {
    /// The account's id.
    pub account: String,
    /// `model`, `effort` and `mode` as the item writes them; one it does not write is the
    /// account's card's or the agent's own, as a chat's start has it.
    pub start_with: Vec<(&'static str, String)>,
    /// What the item asked for and was not taken (a mode never taken from an item).
    pub warnings: Vec<String>,
}

/// A front matter value as the contract reads it: text, or what is not text (refused).
pub(super) fn scalar(v: &Scalar) -> Value {
    match v {
        Scalar::Null => Value::Null,
        Scalar::Bool(b) => json!(b),
        Scalar::Int(n) => json!(n),
        Scalar::Float(f) => json!(f),
        Scalar::Str(s) => json!(s),
        Scalar::List(l) => json!(l),
    }
}

/// What the item `file` (its text) starts its agent with: its own `tool`, `model`, `effort`,
/// `mode` and `account`, checked by 7yk7kf's contract ([`faustian_item_run::resolve`]). The
/// account: `args.account`, else the item's, else `last` (the one it used last), as v2's (with
/// the item's between); none of them, v2's refusal. The item's own is looked for in `accounts`
/// (the hub's `accounts.list` rows: only looked for), by its id or its name; one given or used
/// last is the hub's to check, as before. A field the item does not write is not asked for. Each
/// one that is not right is refused, all of them in one refusal, saying which and why
/// (`item_run_invalid {errors}`); nothing is put in its place. A tool other than Claude Code's
/// is refused: only it runs chats.
pub fn run(
    file: &str,
    args: &Map<String, Value>,
    last: &str,
    accounts: &[Value],
) -> Result<Run, HubError> {
    let fields = run_fields(file);
    let written = |k: &str| written(&fields, k);
    // Its tool first: one that is not right is said before any account is asked for.
    tool_ok(&fields)?;
    let given = text(args, "account", 200);
    let item_account = fields.get("account").filter(|v| !v.is_null());
    if frontmatter::js_trim(&given).is_empty() && item_account.is_none() && last.is_empty() {
        return Err(coded(
            bad("which account? give account"),
            "account_missing",
            json!({}),
        ));
    }
    // The item's account only when it is the one taken.
    let own = frontmatter::js_trim(&given).is_empty() && item_account.is_some();
    let answer = contract(&fields, own, accounts)?;
    let options = &answer["options"];
    let start_with = ["model", "effort", "mode"]
        .into_iter()
        .filter_map(|k| {
            let v = options[k].as_str()?;
            (written(k) == v).then(|| (k, v.to_string()))
        })
        .collect();
    let warnings = answer["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w["message"].as_str().map(str::to_string))
        .collect();
    let account = if own {
        options["account"].as_str().unwrap_or_default().to_string()
    } else if !frontmatter::js_trim(&given).is_empty() {
        given
    } else {
        last.to_string()
    };
    Ok(Run {
        account,
        start_with,
        warnings,
    })
}

/// The item's own fields its agent starts with ([`RUN_FIELDS`]), as its file `file` writes
/// them: text, or what is not text (refused by [`contract`]).
pub(super) fn run_fields(file: &str) -> Map<String, Value> {
    frontmatter::parse(file)
        .map(|(fields, _)| fields)
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, _, _)| RUN_FIELDS.contains(&k.as_str()))
        .map(|(k, v, _)| (k, scalar(&v)))
        .collect()
}

/// Field `k` of `fields` as text, trimmed; empty when it is not there or not text.
fn written(fields: &Map<String, Value>, k: &str) -> String {
    match fields.get(k) {
        Some(Value::String(v)) => frontmatter::js_trim(v).to_string(),
        _ => String::new(),
    }
}

/// A refusal of an item's own settings: each one not right (`errors`), `message` saying them.
fn refused(errors: Value, message: &str) -> HubError {
    coded(bad(message), "item_run_invalid", json!({"errors": errors}))
}

/// The item's tool, when it writes one: Claude Code's only, as only it runs chats.
fn tool_ok(fields: &Map<String, Value>) -> Result<(), HubError> {
    let tool = written(fields, "tool");
    if tool.is_empty() || tool == RUN_TOOL {
        return Ok(());
    }
    let message = format!(
        "tool \"{tool}\" does not start an item's agent: only {RUN_TOOL} (Claude Code) runs \
         chats in Faustian so far"
    );
    let errors = json!([{"field": "tool", "value": tool, "allowed": [RUN_TOOL],
        "message": message}]);
    Err(refused(errors, &message))
}

/// 7yk7kf's contract on an item's own `fields` ([`faustian_item_run::resolve`]): its answer
/// (`{ok, options, warnings}`), or the refusal naming each field that is not right, all in one
/// (`item_run_invalid {errors}`). A tool other than Claude Code's is refused first: only it runs
/// chats. `own`: the item's account is looked for in `accounts` (the hub's `accounts.list` rows,
/// only looked for: its id, its name and its tool); else one the contract surely has stands for
/// the account, which is not the item's to say.
pub(super) fn contract(
    fields: &Map<String, Value>,
    own: bool,
    accounts: &[Value],
) -> Result<Value, HubError> {
    tool_ok(fields)?;
    let answer = contract_of(faustian_item_run::Kind::Start, fields, own, accounts);
    if answer["ok"] != true {
        return Err(refused_by(&answer));
    }
    Ok(answer)
}

/// The contract's answer for `kind` on an item's own `fields`, as [`contract`] asks it: for a
/// reviewer, its `reviewAccount` is the account looked for (`own`) or stood for.
fn contract_of(
    kind: faustian_item_run::Kind,
    fields: &Map<String, Value>,
    own: bool,
    accounts: &[Value],
) -> Value {
    let field = match kind {
        faustian_item_run::Kind::Start => "account",
        faustian_item_run::Kind::Review => "reviewAccount",
    };
    let mut rows = account_rows(accounts);
    let mut item = fields.clone();
    if !own {
        rows = vec![json!({"id": STAND_IN, "tool": RUN_TOOL})];
        item.insert(field.into(), json!(STAND_IN));
    }
    let input = json!({"item": item, "accounts": rows, "project": {}});
    faustian_item_run::resolve(kind, &input)
}

/// The hub's `accounts.list` rows as the contract reads them: id, name and tool.
fn account_rows(accounts: &[Value]) -> Vec<Value> {
    accounts
        .iter()
        .map(|a| json!({"id": a["id"], "label": a["label"], "tool": a["tool"]}))
        .collect()
}

/// The contract's refusal (`{ok: false, errors, message}`) as the hub's.
fn refused_by(answer: &Value) -> HubError {
    let message = answer["message"]
        .as_str()
        .unwrap_or("the item's settings are not right");
    refused(answer["errors"].clone(), message)
}

/// An item's own settings as `item.set` writes them, checked for both its agents: its worker's
/// as [`run`] takes them, its reviewer's as [`review`] takes them, each account looked for only
/// when the item writes it. Each field not right is named once, all of them in one refusal.
pub(super) fn settings_ok(fields: &Map<String, Value>, accounts: &[Value]) -> Result<(), HubError> {
    tool_ok(fields)?;
    let own = |k: &str| fields.get(k).is_some_and(|v| !v.is_null());
    let mut errors: Vec<Value> = Vec::new();
    for (kind, account) in [
        (faustian_item_run::Kind::Start, "account"),
        (faustian_item_run::Kind::Review, "reviewAccount"),
    ] {
        let answer = contract_of(kind, fields, own(account), accounts);
        for e in answer["errors"].as_array().into_iter().flatten() {
            if !errors.iter().any(|x| x["field"] == e["field"]) {
                errors.push(e.clone());
            }
        }
    }
    if errors.is_empty() {
        return Ok(());
    }
    let message = errors
        .iter()
        .filter_map(|e| e["message"].as_str())
        .collect::<Vec<_>>()
        .join(". ");
    Err(refused(Value::Array(errors), &message))
}

/// What an item's reviewer starts with ([`review`]).
#[derive(Debug, PartialEq)]
pub struct Review {
    /// The account's id.
    pub account: String,
    /// The model, as the item writes it (`reviewModel`); none written, the account's card's or
    /// the agent's own, as before.
    pub start_with: Vec<(&'static str, String)>,
    /// What the contract warns of (the reviewer on the worker's model and account), said in
    /// the item's log; the reviewer starts all the same.
    pub warnings: Vec<String>,
}

/// What the item `file` (its text) starts its reviewer with: its own `reviewModel` and
/// `reviewAccount` (and `tool`), checked by 7yk7kf's contract for a reviewer. The account:
/// `given`, else the item's `reviewAccount` (looked for in `accounts` by its id or its name);
/// neither, today's refusal (`account_missing`). Each one that is not right is refused, naming
/// it (`item_run_invalid {errors}`); nothing is put in its place. `worker`: the account the
/// item's worker used last, for when the item writes none: a reviewer on the worker's model and
/// account is warned of (plan/15 asks for another), not refused.
pub fn review(
    file: &str,
    given: &str,
    worker: &str,
    accounts: &[Value],
) -> Result<Review, HubError> {
    let fields = run_fields(file);
    tool_ok(&fields)?;
    let given = frontmatter::js_trim(given).to_string();
    let own = fields.get("reviewAccount").is_some_and(|v| !v.is_null());
    if given.is_empty() && !own {
        return Err(coded(
            bad("which account? give account"),
            "account_missing",
            json!({}),
        ));
    }
    // The accounts the contract looks in: the hub's, and one given or the worker's (the hub's
    // to check, as before) when they are not among them.
    let mut rows = account_rows(accounts);
    let mut item = fields.clone();
    let writer = match fields.get("account") {
        Some(Value::String(a)) if !frontmatter::js_trim(a).is_empty() => a.clone(),
        _ => worker.to_string(),
    };
    for id in [&given, &writer] {
        if !id.is_empty() && !rows.iter().any(|r| r["id"] == id.as_str()) {
            rows.push(json!({"id": id, "tool": RUN_TOOL}));
        }
    }
    if !writer.is_empty() {
        item.insert("account".into(), json!(writer));
    }
    let mut input = json!({"item": item, "accounts": rows, "project": {}});
    if !given.is_empty() {
        input["args"] = json!({"account": given});
    }
    let answer = faustian_item_run::resolve(faustian_item_run::Kind::Review, &input);
    if answer["ok"] != true {
        return Err(refused_by(&answer));
    }
    let options = &answer["options"];
    let account = options["account"].as_str().unwrap_or_default().to_string();
    if options["tool"] != RUN_TOOL {
        let tool = options["tool"].as_str().unwrap_or_default();
        let message = format!(
            "reviewAccount \"{account}\" is a {tool} account: only {RUN_TOOL} (Claude Code) runs \
             chats in Faustian so far"
        );
        let errors = json!([{"field": "reviewAccount", "value": account, "allowed": [],
            "message": message}]);
        return Err(refused(errors, &message));
    }
    let start_with = options["model"]
        .as_str()
        .filter(|m| written(&fields, "reviewModel") == *m)
        .map(|m| vec![("model", m.to_string())])
        .unwrap_or_default();
    let warnings = answer["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w["message"].as_str().map(str::to_string))
        .collect();
    Ok(Review {
        account: if given.is_empty() { account } else { given },
        start_with,
        warnings,
    })
}

/// Step 1: whether the item may start (see the module), with nothing written or made.
/// `accounts`: the hub's `accounts.list` rows ([`run`]); `account_ok`: the hub's word on the
/// account (asked last).
pub fn check<'a>(
    all: &'a Projects,
    args: &Map<String, Value>,
    accounts: &[Value],
    account_ok: impl Fn(&str) -> Result<(), HubError>,
) -> Result<Plan<'a>, HubError> {
    let p = all.project_for_item(args)?;
    let it = p.item_of(args.get("item").and_then(Value::as_str))?;
    let file = p.dir.join("items").join(format!("{}.md", it.id));
    let old = plain::read(&file).map_err(|e| failed(format!("the item's file: {e}")))?;
    let Ok(text_now) = std::str::from_utf8(&old) else {
        return Err(failed("the item's file is not UTF-8; it is not written"));
    };
    let now = match model::read_item(text_now, &it.id, "", "") {
        model::Entry::Item(i) => i,
        model::Entry::Error { error, .. } => {
            return Err(failed(format!(
                "the file of item {} cannot be read ({error}); fix it by hand",
                it.id
            )));
        }
    };
    if let Some(want) = args.get("expectRev").and_then(Value::as_i64)
        && want != now.rev
    {
        let mut e = write::conflict(format!(
            "changed meanwhile (revision {}, not {want})",
            now.rev
        ));
        e.detail = json!({"current": p.detail(&now)}).as_object().cloned();
        return Err(e);
    }
    let root = p.root_id();
    if now.draft {
        return Err(coded(
            bad("a draft cannot be started; accept the plan first"),
            "item_draft",
            json!({}),
        ));
    }
    if ["accepted", "dropped"].contains(&now.status.as_str()) {
        return Err(coded(
            bad(format!("the item is {}", now.status)),
            "item_closed",
            json!({"status": now.status}),
        ));
    }
    let waits = model::blockers(&p.items, &now, p.deps_need());
    if !waits.is_empty() {
        let names: Vec<String> = waits
            .iter()
            .map(|id| {
                p.items
                    .get(id)
                    .and_then(model::Entry::item)
                    .map(|i| i.title.clone())
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| id.clone())
            })
            .collect();
        return Err(coded(
            bad(format!("the item is blocked by {}", names.join(", "))),
            "item_blocked",
            json!({"blockers": waits}),
        ));
    }
    let runtime_file = all.base.join(&p.id).join("runtime.json");
    let (_, mut runtime) = read_runtime(&runtime_file, &p.folder);
    let r = item_entry(&mut runtime, &it.id);
    let said = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let Run {
        account,
        start_with,
        warnings,
    } = run(text_now, args, &said("account"), accounts)?;
    account_ok(&account)?;
    // The log can take the start, before anything is made.
    write::writable(p, &it.id)?;
    let config_str = |k: &str| p.config.get(k).and_then(Value::as_str).unwrap_or("");
    let mut base = said("base");
    let mut git_plan = None;
    if args.get("folder").and_then(Value::as_str) != Some("main") && git::is_repo(&p.folder) {
        let mut branch = now.branch.clone();
        if branch.is_empty() {
            let nested = matches!(config_str("branching"), "" | "nested");
            let from_ancestor = nested
                .then(|| {
                    model::ancestors(&p.items, &it.id, &root)
                        .iter()
                        .filter_map(|id| p.items.get(id).and_then(model::Entry::item))
                        .find(|a| !a.branch.is_empty())
                        .map(|a| a.branch.clone())
                })
                .flatten();
            base = from_ancestor.unwrap_or_else(|| match config_str("baseBranch") {
                "" => "main".into(),
                b => b.into(),
            });
            if !git::ref_exists(&p.folder, &base) {
                base = match git::current_branch(&p.folder) {
                    b if b.is_empty() => "HEAD".into(),
                    b => b,
                };
            }
            branch = git::branch_name(&now.title, &it.id);
        }
        let from = if !base.is_empty() {
            base.clone()
        } else {
            match config_str("baseBranch") {
                "" => "main".into(),
                b => b.into(),
            }
        };
        git_plan = Some((branch, from));
    }
    Ok(Plan {
        p,
        now,
        old,
        file,
        runtime_file,
        account,
        start_with,
        warnings,
        git: git_plan,
        base,
    })
}

/// Step 2: the item's worktree and branch, made or found (none outside git or with
/// `folder: "main"`). A failure makes nothing (code `item_worktree_failed`).
pub fn worktree(plan: &Plan) -> Result<Option<git::Worktree>, HubError> {
    let Some((branch, from)) = &plan.git else {
        return Ok(None);
    };
    git::ensure_worktree(&plan.p.folder, &plan.now.id, branch, from)
        .map(Some)
        .map_err(|e| {
            coded(
                failed(e.clone()),
                "item_worktree_failed",
                json!({"error": e}),
            )
        })
}

/// What the agent works in and is told: the item as it is now, where it belongs, what it
/// builds on; its first message at most `context` characters (the registry's
/// `projects.contextChars`).
pub fn started(plan: &Plan, w: Option<&git::Worktree>, context: usize) -> Started {
    let p = plan.p;
    let now = &plan.now;
    let root = p.root_id();
    let config_str = |k: &str| p.config.get(k).and_then(Value::as_str).unwrap_or("");
    let (cwd, branch) = match w {
        Some(w) => (w.worktree.clone(), w.branch.clone()),
        None => (p.folder.clone(), now.branch.clone()),
    };
    let it = now;
    // What the agent is told: the item as it is now, where it belongs, what it builds on.
    let idx = model::index(&p.items, &root);
    let number = |id: &str| idx.numbers.get(id).cloned().unwrap_or_default();
    let named = |i: &model::Item, n: String| (n, i.clone());
    let ancestors: Vec<(String, model::Item)> = model::ancestors(&p.items, &it.id, &root)
        .iter()
        .rev()
        .filter_map(|id| p.items.get(id).and_then(model::Entry::item))
        .map(|i| named(i, number(&i.id)))
        .collect();
    let deps: Vec<(String, model::Item)> = now
        .blocked_by
        .iter()
        .filter_map(|id| p.items.get(id).and_then(model::Entry::item))
        .map(|i| named(i, number(&i.id)))
        .collect();
    let parent = now.parent.clone().unwrap_or_else(|| root.clone());
    let siblings: Vec<(String, model::Item)> = idx
        .children_of(&parent)
        .iter()
        .filter(|id| **id != it.id)
        .filter_map(|id| p.items.get(id).and_then(model::Entry::item))
        .filter(|i| ["done", "toReview", "accepted"].contains(&i.status.as_str()))
        .map(|i| named(i, number(&i.id)))
        .collect();
    fn as_named((n, i): &(String, model::Item)) -> prompt::Named<'_> {
        prompt::Named {
            number: n.as_str(),
            title: i.title.as_str(),
            status: i.status.as_str(),
            description: i.body.description.as_str(),
            result: i.body.result.as_str(),
        }
    }
    let item_number = number(&it.id);
    let worktree = cwd.to_string_lossy().into_owned();
    let started = now;
    let text_prompt = prompt::worker(&prompt::Worker {
        project_title: config_str("title"),
        item: prompt::Named {
            number: &item_number,
            title: &started.title,
            status: &started.status,
            description: &started.body.description,
            result: &started.body.result,
        },
        criteria: started
            .body
            .criteria
            .iter()
            .map(|(t, _)| t.as_str())
            .collect(),
        ancestors: ancestors.iter().map(as_named).collect(),
        deps: deps.iter().map(as_named).collect(),
        siblings: siblings.iter().map(as_named).collect(),
        branch: &branch,
        worktree: &worktree,
        limit: context,
    });
    let label = if item_number.is_empty() {
        format!("▣ {}", now.title)
    } else {
        format!("▣ {item_number} {}", now.title)
    };
    Started {
        project: p.id.clone(),
        item: now.id.clone(),
        cwd,
        branch,
        base: plan.base.clone(),
        account: plan.account.clone(),
        prompt: text_prompt,
        label,
        again: w.is_some_and(|w| w.again),
    }
}

/// Puts a file back as it was before it was written (`old`: `None`, it was not there), if it
/// is still as written (`new`).
fn put_back(file: &Path, old: Option<&[u8]>, new: &str) {
    match old.map(std::str::from_utf8) {
        Some(Ok(old)) => {
            let _ = write::replace(file, Some(new.as_bytes()), old);
        }
        Some(Err(_)) => {}
        None => {
            if plain::read(file).ok().as_deref() == Some(new.as_bytes()) {
                let _ = std::fs::remove_file(file);
            }
        }
    }
}

/// Step 3, last: the start written (see the module), as chat `chat` (`nickname`) works on it
/// with `tool`. The runtime first, then the item's file only if it is still as [`check`] read
/// it, then the log; a write that fails puts back the ones before it.
pub fn write(
    plan: &Plan,
    started: &Started,
    w: Option<&git::Worktree>,
    chat: &str,
    nickname: &str,
    tool: &str,
) -> Result<(), HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let now = &plan.now;
    // The runtime: the account, the worktree and its base, the chat.
    let (runtime_old, mut runtime) = read_runtime(&plan.runtime_file, &plan.p.folder);
    let r = item_entry(&mut runtime, &now.id);
    if w.is_some() {
        r.insert("worktree".into(), json!(started.cwd.to_string_lossy()));
        if !started.base.is_empty() {
            r.insert("base".into(), json!(started.base));
        }
    }
    r.insert("account".into(), json!(started.account));
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let bound = json!({"machine": "local", "account": started.account, "sessionId": "",
        "nickname": nickname, "role": "worker", "started": now_ms, "ended": null, "chat": chat});
    match r.get_mut("chats") {
        Some(Value::Array(list)) => list.push(bound),
        _ => {
            r.insert("chats".into(), json!([bound]));
        }
    }
    let runtime_new = save_runtime(&plan.runtime_file, runtime_old.as_deref(), &runtime)?;
    let undo_runtime = || put_back(&plan.runtime_file, runtime_old.as_deref(), &runtime_new);
    // The item's file: running, its branch, and the agent that works on it.
    let mut fields = vec![("status", json!("running"))];
    if !started.branch.is_empty() && started.branch != now.branch {
        fields.push(("branch", json!(started.branch)));
    }
    let owner = format!("agent {tool}");
    if now.owner != owner {
        fields.push(("owner", json!(owner)));
    }
    fields.push(("updated", json!(write::now_iso())));
    fields.push(("rev", json!(now.rev + 1)));
    let text_old = std::str::from_utf8(&plan.old).unwrap_or_default();
    let new = write::set_fields(text_old, &fields)
        .and_then(|new| write::replace(&plan.file, Some(&plan.old), &new).map(|()| new));
    let new = match new {
        Ok(new) => new,
        Err(e) => {
            undo_runtime();
            return Err(e);
        }
    };
    // Its log: the start and the chat.
    let mut start = Map::new();
    start.insert("by".into(), json!("user"));
    start.insert("kind".into(), json!("status"));
    start.insert("from".into(), json!(now.status));
    start.insert("to".into(), json!("running"));
    start.insert("start".into(), json!(true));
    start.insert("account".into(), json!(started.account));
    if !started.branch.is_empty() {
        start.insert("branch".into(), json!(started.branch));
    }
    if !plan.warnings.is_empty() {
        start.insert("warnings".into(), json!(plan.warnings));
    }
    let mut bound = Map::new();
    bound.insert("by".into(), json!("user"));
    bound.insert("kind".into(), json!("chat"));
    bound.insert("role".into(), json!("worker"));
    bound.insert("nickname".into(), json!(nickname));
    bound.insert("account".into(), json!(started.account));
    if let Err(e) = write::append_logs(&plan.p.dir, &now.id, vec![start, bound]) {
        put_back(&plan.file, Some(&plan.old), &new);
        undo_runtime();
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(lines: &str) -> String {
        format!("---\nid: ab12cd\ntitle: T\nstatus: todo\n{lines}rev: 1\n---\nDo it.\n")
    }

    fn args(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    fn accounts() -> Vec<Value> {
        vec![
            json!({"id": "claude", "label": "claude", "tool": "claude"}),
            json!({"id": "work-1", "label": "İş hesabı", "tool": "claude", "signedIn": true}),
            json!({"id": "cx", "label": "Codex", "tool": "codex"}),
        ]
    }

    fn errors<T: std::fmt::Debug>(r: Result<T, HubError>) -> (String, Vec<(String, String)>) {
        let e = r.expect_err("refused");
        let d = e.detail.expect("a code");
        assert_eq!(d["code"], "item_run_invalid", "{}", e.message);
        let list = d["args"]["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| {
                let s = |k: &str| x[k].as_str().unwrap_or_default().to_string();
                (s("field"), s("value"))
            })
            .collect();
        (e.message, list)
    }

    /// 7yk7kf's contract on an item's own settings: each written one taken as it is right, a
    /// missing one not asked for; its account by its id or its name (folded), only when none is
    /// given, before the one it used last; what is not right refused, all of it, naming each.
    #[test]
    fn an_items_own_settings_are_taken_only_as_they_are_right() {
        let none = args(json!({}));
        // Nothing written: the account given, else the one used last; nothing asked for.
        let plain = item("");
        assert_eq!(
            run(&plain, &args(json!({"account": "any"})), "", &accounts()).unwrap(),
            Run {
                account: "any".into(),
                start_with: vec![],
                warnings: vec![]
            }
        );
        assert_eq!(run(&plain, &none, "last", &[]).unwrap().account, "last");
        let missing = run(&plain, &none, "", &accounts()).unwrap_err();
        assert_eq!(missing.message, "which account? give account");
        assert_eq!(missing.detail.unwrap()["code"], "account_missing");

        // Written and right: in the order a chat's start takes them; the account by its name.
        let own = item("model: opus\neffort: high\nmode: plan\naccount: \"  iş HESABI \"\n");
        assert_eq!(
            run(&own, &none, "last", &accounts()).unwrap(),
            Run {
                account: "work-1".into(),
                start_with: vec![
                    ("model", "opus".into()),
                    ("effort", "high".into()),
                    ("mode", "plan".into())
                ],
                warnings: vec![]
            }
        );
        let full = item("model: claude-opus-5-5\n");
        assert_eq!(
            run(&full, &none, "last", &accounts()).unwrap().start_with,
            [("model", "claude-opus-5-5".to_string())]
        );
        // One given goes first: the item's own is neither taken nor looked for.
        let gone = item("account: nobody\n");
        assert_eq!(
            run(&gone, &args(json!({"account": "picked"})), "", &accounts())
                .unwrap()
                .account,
            "picked"
        );
        // A mode never taken from an item: not asked for, and said.
        let bypass = item("mode: bypassPermissions\n");
        let r = run(&bypass, &none, "last", &accounts()).unwrap();
        assert_eq!(r.start_with, []);
        assert_eq!(
            r.warnings,
            ["mode \"bypassPermissions\" is never taken from an item; started in default mode"]
        );

        // Not right: each one said, all in one refusal; nothing in their place.
        let (message, list) = errors(run(
            &item("model: gpt-9\neffort: turbo\nmode: yolo\naccount: nobody\n"),
            &none,
            "last",
            &accounts(),
        ));
        assert_eq!(
            list,
            [
                ("model".into(), "gpt-9".into()),
                ("effort".into(), "turbo".into()),
                ("mode".into(), "yolo".into()),
                ("account".into(), "nobody".into())
            ]
        );
        assert!(
            message.starts_with(
                "model \"gpt-9\" does not fit the tool claude: use fable, opus, sonnet, haiku, \
                 or a full id such as claude-opus-5-5. effort \"turbo\""
            ),
            "{message}"
        );
        // Another tool's account, text that is not text, another tool.
        let (_, list) = errors(run(&item("account: cx\n"), &none, "", &accounts()));
        assert_eq!(list, [("account".into(), "cx".into())]);
        let (message, list) = errors(run(&item("model: [a, b]\n"), &none, "x", &accounts()));
        assert_eq!(
            (message.as_str(), list.len()),
            ("model must be text, not a list", 1)
        );
        let (message, list) = errors(run(&item("tool: codex\n"), &none, "x", &accounts()));
        assert_eq!(list, [("tool".into(), "codex".into())]);
        assert!(message.contains("only claude (Claude Code)"), "{message}");
    }

    /// 7yk7kf's contract on an item's reviewer: its `reviewModel` taken as it is right, its
    /// `reviewAccount` by its id or its name when none is given; neither given nor written,
    /// today's refusal. What is not right refused, naming each; the worker's own settings are
    /// not the reviewer's. A reviewer on the worker's model and account is warned of.
    #[test]
    fn a_reviewers_own_settings_are_taken_only_as_they_are_right() {
        let plain = item("");
        assert_eq!(
            review(&plain, "any", "", &accounts()).unwrap(),
            Review {
                account: "any".into(),
                start_with: vec![],
                warnings: vec![]
            }
        );
        let missing = review(&plain, "", "last", &accounts()).unwrap_err();
        assert_eq!(missing.detail.unwrap()["code"], "account_missing");
        // Its own, the account by its name; the worker's model and effort are not its.
        let own =
            item("model: sonnet\neffort: high\nreviewModel: opus\nreviewAccount: İŞ hesabı\n");
        assert_eq!(
            review(&own, "", "claude", &accounts()).unwrap(),
            Review {
                account: "work-1".into(),
                start_with: vec![("model", "opus".into())],
                warnings: vec![]
            }
        );
        // One given goes first.
        assert_eq!(
            review(&item("reviewAccount: work-1\n"), "picked", "", &accounts())
                .unwrap()
                .account,
            "picked"
        );
        // On the worker's model and account: warned of, started all the same.
        let same = item("model: opus\naccount: work-1\nreviewModel: opus\nreviewAccount: work-1\n");
        assert_eq!(
            review(&same, "", "", &accounts()).unwrap().warnings,
            ["the reviewer runs with the same model and account as the writer"]
        );
        // The worker's account as the item used it last, when the item writes none.
        assert_eq!(
            review(&plain, "claude", "claude", &accounts())
                .unwrap()
                .warnings,
            ["the reviewer runs with the same model and account as the writer"]
        );
        // Not right: each one said, all in one refusal.
        let (message, list) = errors(review(
            &item("reviewModel: gpt-9\nreviewAccount: nobody\n"),
            "",
            "",
            &accounts(),
        ));
        assert_eq!(
            list,
            [
                ("reviewModel".into(), "gpt-9".into()),
                ("reviewAccount".into(), "nobody".into())
            ]
        );
        assert!(
            message.starts_with("reviewModel \"gpt-9\" does not fit the tool claude"),
            "{message}"
        );
        // Another tool's account, as the worker's.
        let (_, list) = errors(review(&item("reviewAccount: cx\n"), "", "", &accounts()));
        assert_eq!(list, [("reviewAccount".into(), "cx".into())]);
        // An account of a tool the contract knows but that runs no chat here.
        let mut more = accounts();
        more.push(json!({"id": "ds", "label": "DeepSeek", "tool": "deepseek"}));
        let (message, list) = errors(review(&item("reviewAccount: ds\n"), "", "", &more));
        assert_eq!(list, [("reviewAccount".into(), "ds".into())]);
        assert!(message.contains("only claude (Claude Code)"), "{message}");
    }
}
