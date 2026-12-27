//! Starting an item (`item.start`, dvvkc0): v2's `start` and its window's `item.bind` in one
//! call, so the page needs one button. As v2 does:
//!
//! - refused: a draft ("accept the plan first"), an item accepted or dropped, one blocked by
//!   items not done yet, and no account (the one given, else the one it last used); v3 adds
//!   `expectRev`, the revision the caller read;
//! - in a git repository (unless `folder: "main"`), the item's own worktree and branch
//!   ([`super::git`]): its branch if it has one, else `faustian/<title>-<id>` from the nearest
//!   ancestor's branch (the project's `branching: nested`, the default) or the base branch;
//! - the runtime file says the account, the worktree and its base; the item's file gets
//!   `status: running`, its branch and `owner: agent <tool>` (in place, as [`super::write`]
//!   writes: every other byte stays), and its log the start;
//! - the agent starts there with v2's worker prompt ([`super::prompt`]); the hub starts it
//!   ([`crate::hub`]), then [`bind`] puts the chat on the item (runtime `chats`, with v3's `chat`
//!   key) and its log says so.
//!
//! Nothing is written before every check passed.

use super::write::{self, bad, failed};
use super::{Projects, git, model, plain, prompt};
use faustian_hub_wire::HubError;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// An item made ready to start: where its agent works and what it is told.
#[derive(Debug)]
pub struct Prepared {
    pub project: String,
    pub item: String,
    pub cwd: PathBuf,
    pub branch: String,
    pub base: String,
    pub account: String,
    pub prompt: String,
    pub label: String,
    dir: PathBuf,
    runtime_file: PathBuf,
}

impl Prepared {
    /// v2's answer (`role: worker`), with v3's `chat` and its `nickname`.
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
        })
    }
}

/// v2's `str(v, max)`: a string, at most `max` characters, or empty.
fn text(args: &Map<String, Value>, key: &str, max: usize) -> String {
    match args.get(key) {
        Some(Value::String(s)) => s.chars().take(max).collect(),
        _ => String::new(),
    }
}

/// A runtime file as it is (`None`: not there), and as JSON (v2's `{folder, items}` when not).
fn read_runtime(file: &Path, folder: &Path) -> (Option<Vec<u8>>, Map<String, Value>) {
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
fn item_entry<'a>(r: &'a mut Map<String, Value>, id: &str) -> &'a mut Map<String, Value> {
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
/// it is still as it was read.
fn save_runtime(file: &Path, old: Option<&[u8]>, r: &Map<String, Value>) -> Result<(), HubError> {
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
    Ok(())
}

/// Makes the item ready and writes its start (see the module), or says why not. `tool_of`: the
/// tool of an account (its `owner` line says it); `account_ok`: why an account cannot start an
/// agent, when it cannot (asked before anything is written).
pub fn prepare(
    all: &Projects,
    args: &Map<String, Value>,
    tool_of: impl Fn(&str) -> String,
    account_ok: impl Fn(&str) -> Result<(), String>,
) -> Result<Prepared, HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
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
        return Err(bad("a draft cannot be started; accept the plan first"));
    }
    if ["accepted", "dropped"].contains(&now.status.as_str()) {
        return Err(bad(format!("the item is {}", now.status)));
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
        return Err(bad(format!("the item is blocked by {}", names.join(", "))));
    }
    let runtime_file = all.base.join(&p.id).join("runtime.json");
    let (runtime_old, mut runtime) = read_runtime(&runtime_file, &p.folder);
    let r = item_entry(&mut runtime, &it.id);
    let said = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut account = text(args, "account", 200);
    if account.is_empty() {
        account = said("account");
    }
    if account.is_empty() {
        return Err(bad("which account? give account"));
    }
    account_ok(&account).map_err(bad)?;
    let config_str = |k: &str| p.config.get(k).and_then(Value::as_str).unwrap_or("");
    let mut cwd = p.folder.clone();
    let mut branch = now.branch.clone();
    let mut base = said("base");
    if args.get("folder").and_then(Value::as_str) != Some("main") && git::is_repo(&p.folder) {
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
        let w = git::ensure_worktree(&p.folder, &it.id, &branch, &from).map_err(failed)?;
        cwd = w.worktree;
        branch = w.branch;
        r.insert("worktree".into(), json!(cwd.to_string_lossy()));
        if !base.is_empty() {
            r.insert("base".into(), json!(base));
        }
    }
    r.insert("account".into(), json!(account));
    save_runtime(&runtime_file, runtime_old.as_deref(), &runtime)?;
    // The item's file: running, its branch, and the agent that works on it.
    let mut fields = vec![("status", json!("running"))];
    if !branch.is_empty() && branch != now.branch {
        fields.push(("branch", json!(branch)));
    }
    let owner = format!("agent {}", tool_of(&account));
    if now.owner != owner {
        fields.push(("owner", json!(owner)));
    }
    fields.push(("updated", json!(write::now_iso())));
    fields.push(("rev", json!(now.rev + 1)));
    let new = write::set_fields(text_now, &fields)?;
    write::replace(&file, Some(&old), &new)?;
    let mut entry = Map::new();
    entry.insert("by".into(), json!("user"));
    entry.insert("kind".into(), json!("status"));
    entry.insert("from".into(), json!(now.status));
    entry.insert("to".into(), json!("running"));
    entry.insert("start".into(), json!(true));
    entry.insert("account".into(), json!(account));
    if !branch.is_empty() {
        entry.insert("branch".into(), json!(branch));
    }
    write::append_log(&p.dir, &it.id, entry)?;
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
    let started = &now;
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
        limit: prompt::LIMIT,
    });
    let label = if item_number.is_empty() {
        format!("▣ {}", now.title)
    } else {
        format!("▣ {item_number} {}", now.title)
    };
    Ok(Prepared {
        project: p.id.clone(),
        item: it.id.clone(),
        cwd,
        branch,
        base,
        account,
        prompt: text_prompt,
        label,
        dir: p.dir.clone(),
        runtime_file,
    })
}

/// The item's agent started as chat `chat` (`nickname`): the runtime's `chats` say so (v2's
/// `item.bind`, with v3's `chat`; its session id is not known yet), and so does its log.
pub fn bind(started: &Prepared, chat: &str, nickname: &str) -> Result<(), HubError> {
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let folder = started.cwd.clone();
    let (old, mut runtime) = read_runtime(&started.runtime_file, &folder);
    let r = item_entry(&mut runtime, &started.item);
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let entry = json!({"machine": "local", "account": started.account, "sessionId": "",
        "nickname": nickname, "role": "worker", "started": now_ms, "ended": null, "chat": chat});
    match r.get_mut("chats") {
        Some(Value::Array(list)) => list.push(entry),
        _ => {
            r.insert("chats".into(), json!([entry]));
        }
    }
    r.insert("account".into(), json!(started.account));
    save_runtime(&started.runtime_file, old.as_deref(), &runtime)?;
    let mut log = Map::new();
    log.insert("by".into(), json!("user"));
    log.insert("kind".into(), json!("chat"));
    log.insert("role".into(), json!("worker"));
    log.insert("nickname".into(), json!(nickname));
    log.insert("account".into(), json!(started.account));
    write::append_log(&started.dir, &started.item, log)
}
