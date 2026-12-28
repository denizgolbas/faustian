//! A planner's and a reviewer's chat on an item, as v2's `plan.start` and `review.start` start
//! them and its window binds them (`item.bind`): the hub starts the chat itself, as it starts an
//! item's worker ([`super::start`]).
//!
//! First [`check`]: the item, the account, and what the agent is told ([`super::prompt`]'s
//! planner's or reviewer's first message), with nothing written. A reviewer starts on the
//! item's own `reviewModel` and `reviewAccount` ([`super::start::review`], v3's), each refused,
//! naming it, when it is not right; on the worker's model and account it is warned of in the
//! item's log. Then the chat is started, then
//! [`write`]: a reviewer's done item goes to toReview (v2's `setStatus`), the item's log says it
//! (`plan` or `review started`), and the chat is kept in the item's runtime entry with its role
//! (and whether a reviewer's verdict is applied), its log saying so (`chat`).

use super::model::{self, Entry, Item};
use super::start::{self, Bound};
use super::write::{self, append_log};
use super::{Project, Projects, git, prompt};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::PathBuf;

/// The ops this module answers, the hub's: each starts a chat.
pub const OPS: [&str; 2] = ["plan.start", "review.start"];

/// A planner's or a reviewer's chat that may start: what was read, and what it is told.
pub struct Asked<'a> {
    all: &'a Projects,
    p: &'a Project,
    it: Item,
    /// `planner` or `reviewer`.
    pub role: &'static str,
    pub account: String,
    /// What the chat starts with as the item writes it: a reviewer's `reviewModel`
    /// ([`start::review`]); none for a planner.
    pub start_with: Vec<(&'static str, String)>,
    /// What 7yk7kf's contract warns of for a reviewer (on the worker's model and account), said
    /// in the item's log; it starts all the same.
    warnings: Vec<String>,
    pub may_accept: bool,
    pub cwd: PathBuf,
    pub prompt: String,
    pub label: String,
    runtime_file: PathBuf,
}

impl Asked<'_> {
    /// Where the chat is kept: the item's runtime entry.
    pub fn bound(&self) -> Bound {
        Bound::new(self.p, self.runtime_file.clone(), &self.it.id)
    }

    /// v2's answer (`cwd`, `prompt`, `label`, `project`, `item`, `account`, `role`, and a
    /// reviewer's `mayAccept`), with v3's `chat` and its `nickname`.
    pub fn answer(&self, chat: &str, nickname: &str) -> Value {
        let mut m = Map::new();
        m.insert("cwd".into(), json!(self.cwd.to_string_lossy()));
        m.insert("prompt".into(), json!(self.prompt));
        m.insert("label".into(), json!(self.label));
        m.insert("project".into(), json!(self.p.id));
        m.insert("item".into(), json!(self.it.id));
        m.insert("account".into(), json!(self.account));
        m.insert("role".into(), json!(self.role));
        if self.role == "reviewer" {
            m.insert("mayAccept".into(), json!(self.may_accept));
        }
        m.insert("chat".into(), json!(chat));
        m.insert("nickname".into(), json!(nickname));
        Value::Object(m)
    }
}

/// v2's `str(v, 200)` of an argument.
fn text(args: &Map<String, Value>, key: &str) -> String {
    super::edit::text(args.get(key), 200)
}

/// JavaScript's `String(v)` of a value it counts as true; nothing otherwise.
fn js_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v if super::truthy(v) => v.to_string(),
        _ => String::new(),
    }
}

fn as_named<'a>(number: &'a str, i: &'a Item) -> prompt::Named<'a> {
    prompt::Named {
        number,
        title: &i.title,
        status: &i.status,
        description: &i.body.description,
        result: &i.body.result,
    }
}

/// The planner's first message, as v2's `plan.start` asks for it.
fn planner_prompt(p: &Project, it: &Item, context: usize) -> (String, String) {
    let root = p.root_id();
    let idx = model::index(&p.items, &root);
    let number = |id: &str| idx.numbers.get(id).cloned().unwrap_or_default();
    let ancestors: Vec<&Item> = model::ancestors(&p.items, &it.id, &root)
        .iter()
        .rev()
        .filter_map(|id| p.items.get(id).and_then(Entry::item))
        .collect();
    let children: Vec<(String, &Item)> = idx
        .children_of(&it.id)
        .iter()
        .filter_map(|id| p.items.get(id).and_then(Entry::item))
        .map(|c| (number(&c.id), c))
        .collect();
    let item_number = number(&it.id);
    let title = p.config.get("title").and_then(Value::as_str).unwrap_or("");
    let text = prompt::planner(&prompt::Planner {
        project_title: title,
        item: as_named(&item_number, it),
        criteria: it.body.criteria.iter().map(|(t, _)| t.as_str()).collect(),
        is_root: it.id == root,
        ancestors: ancestors.iter().map(|a| as_named("", a)).collect(),
        children: children.iter().map(|(n, c)| as_named(n, c)).collect(),
        limit: context,
    });
    let label = if item_number.is_empty() {
        format!("▣ {}", it.title)
    } else {
        format!("▣ {item_number} {}", it.title)
    };
    (text, label)
}

/// What the agent that did the work said of each criterion last: its last `claims` line among
/// the log's last 200 (v2's `lastClaims`).
fn last_claims(p: &Project, id: &str) -> Vec<Value> {
    p.read_log_last(id, 200)
        .into_iter()
        .rev()
        .find(|e| e["kind"] == "claims")
        .and_then(|e| e["criteria"].as_array().cloned())
        .unwrap_or_default()
}

/// The reviewer's first message, and where it works: the item's worktree when it is there.
fn reviewer_prompt(
    p: &Project,
    it: &Item,
    may_accept: bool,
    context: usize,
) -> (String, String, PathBuf) {
    let root = p.root_id();
    let idx = model::index(&p.items, &root);
    let number = idx.numbers.get(&it.id).cloned().unwrap_or_default();
    let r = p
        .runtime
        .get("items")
        .and_then(|i| i.get(&it.id))
        .cloned()
        .unwrap_or(Value::Null);
    let truthy_text = |v: &Value| js_text(v);
    let base = [
        truthy_text(&r["base"]),
        p.config
            .get("baseBranch")
            .map(truthy_text)
            .unwrap_or_default(),
    ]
    .into_iter()
    .find(|b| !b.is_empty())
    .unwrap_or_else(|| "main".into());
    let files = if it.branch.is_empty() {
        Vec::new()
    } else {
        git::changed_files(&p.folder, &base, &it.branch).unwrap_or_default()
    };
    let claims = last_claims(p, &it.id);
    let evidence: Vec<String> = claims.iter().map(|c| js_text(&c["evidence"])).collect();
    let title = p.config.get("title").and_then(Value::as_str).unwrap_or("");
    let text = prompt::reviewer(&prompt::Reviewer {
        project_title: title,
        item: as_named(&number, it),
        criteria: it.body.criteria.iter().map(|(t, _)| t.as_str()).collect(),
        claims: claims
            .iter()
            .zip(&evidence)
            .map(|(c, e)| {
                super::truthy(c).then(|| prompt::Claim {
                    met: super::truthy(&c["met"]),
                    evidence: e,
                })
            })
            .collect(),
        branch: &it.branch,
        base: &base,
        files: files
            .iter()
            .map(|f| prompt::Changed {
                status: &f.status,
                path: &f.path,
            })
            .collect(),
        may_accept,
        limit: context,
    });
    let label = format!("▣ Review {number} {}", it.title)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let worktree = js_text(&r["worktree"]);
    let cwd = if !worktree.is_empty() && std::path::Path::new(&worktree).exists() {
        PathBuf::from(worktree)
    } else {
        p.folder.clone()
    };
    (text, label, cwd)
}

/// Step 1: whether the chat may start, and what it is told, with nothing written or made.
/// `account_ok`: the hub's word on the account (asked last). A reviewer starts on the item's own
/// `reviewModel` and `reviewAccount` ([`start::review`], the account given first), each refused,
/// naming it, when it is not right; `accounts`: the hub's `accounts.list` rows it is looked for
/// in.
pub fn check<'a>(
    all: &'a Projects,
    op: &str,
    args: &Map<String, Value>,
    accounts: &[Value],
    account_ok: impl Fn(&str) -> Result<(), HubError>,
    context: usize,
) -> Result<Asked<'a>, HubError> {
    let p = all.project_for_item(args)?;
    let it = p.item_of(args.get("item").and_then(Value::as_str))?.clone();
    let mut account = text(args, "account");
    let (mut start_with, mut warnings) = (Vec::new(), Vec::new());
    if op == "review.start" {
        let file = super::edit::read_now(p, &it.id)?;
        let worker = p
            .runtime
            .get("items")
            .and_then(|i| i.get(&it.id))
            .map(|r| js_text(&r["account"]))
            .unwrap_or_default();
        let r = start::review(file.text(), &account, &worker, accounts)?;
        (account, start_with, warnings) = (r.account, r.start_with, r.warnings);
    }
    // v2's window asks which account before it calls; the hub starts the chat, so it needs one.
    if account.is_empty() {
        let mut e = HubError::new(
            faustian_proto::ErrorCode::BadArgs,
            "which account? give account",
        );
        e.detail = json!({"code": "account_missing", "args": {}})
            .as_object()
            .cloned();
        return Err(e);
    }
    account_ok(&account)?;
    let may_accept = args.get("mayAccept").is_some_and(super::truthy);
    let runtime_file = all.base.join(&p.id).join("runtime.json");
    let (role, (prompt, label, cwd)) = if op == "plan.start" {
        let (t, l) = planner_prompt(p, &it, context);
        ("planner", (t, l, p.folder.clone()))
    } else {
        ("reviewer", reviewer_prompt(p, &it, may_accept, context))
    };
    Ok(Asked {
        all,
        p,
        it,
        role,
        account,
        start_with,
        warnings,
        may_accept: may_accept && role == "reviewer",
        cwd,
        prompt,
        label,
        runtime_file,
    })
}

fn entry(pairs: Vec<(&str, Value)>) -> Map<String, Value> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// Step 3, last: the start written, as chat `chat` (`nickname`) works on it. A reviewer's done
/// item to toReview first, then the item's log, then the chat in its runtime entry and its log.
pub fn write(a: &Asked, chat: &str, nickname: &str) -> Result<(), HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let (p, id) = (a.p, a.it.id.as_str());
    if a.role == "reviewer" && a.it.status == "done" {
        write::set_status(a.all, p, &a.it, "toReview", &Map::new(), Map::new())?;
    }
    let mut said = entry(vec![("by", json!("user"))]);
    if a.role == "planner" {
        said.insert("kind".into(), json!("plan"));
        said.insert("account".into(), json!(a.account));
    } else {
        said.insert("kind".into(), json!("review started"));
        said.insert("account".into(), json!(a.account));
        said.insert("mayAccept".into(), json!(a.may_accept));
        if !a.warnings.is_empty() {
            said.insert("warnings".into(), json!(a.warnings));
        }
    }
    append_log(&p.dir, id, said)?;
    // The chat, as v2's `item.bind` keeps it, with v3's `chat`.
    let (old, mut runtime) = start::read_runtime(&a.runtime_file, &p.folder);
    let r = start::item_entry(&mut runtime, id);
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let mut row = entry(vec![
        ("machine", json!("local")),
        ("account", json!(a.account)),
        ("sessionId", json!("")),
        ("nickname", json!(nickname)),
        ("role", json!(a.role)),
        ("started", json!(now_ms)),
        ("ended", Value::Null),
    ]);
    if a.role == "reviewer" {
        row.insert("mayAccept".into(), json!(a.may_accept));
    }
    row.insert("chat".into(), json!(chat));
    match r.get_mut("chats") {
        Some(Value::Array(list)) => list.push(Value::Object(row)),
        _ => {
            r.insert("chats".into(), json!([row]));
        }
    }
    start::save_runtime(&a.runtime_file, old.as_deref(), &runtime)?;
    let mut bound = entry(vec![
        ("by", json!("user")),
        ("kind", json!("chat")),
        ("role", json!(a.role)),
        ("nickname", json!(nickname)),
        ("account", json!(a.account)),
    ]);
    if a.role == "reviewer" {
        bound.insert("mayAccept".into(), json!(a.may_accept));
    }
    append_log(&p.dir, id, bound)
}
