//! Work items an agent makes and changes (`create_items`, `update_items`: `items.create` and
//! `items.update` from a chat's agent; dvvkc0), as v2's projects service lets it (`run` with an
//! agent caller, `createItems`, `updateItems`):
//!
//! - who calls is the chat whose row an item's runtime has (v2's `resolveCaller`, by the row's
//!   `chat`, v3's key, where v2 went by its session id): its project, its item, its role
//!   (`worker` when none is said), whether a reviewer may accept, and its name in the logs
//!   (`agent <nickname>`). A chat no item's runtime names is an agent with no item, which may
//!   change no item ([`model::may`]);
//! - what it may do is [`model::may`]'s, against that item and role; refused in v2's words
//!   (`not allowed: ...`, `items_not_allowed {action, item}`);
//! - more than [`MAX_PER_CALL`] items in one call, or more than [`MAX_PER_CHAT`] made in one chat,
//!   is refused in v2's words (`items_call_limit {count, most}`, `items_chat_limit {count,
//!   most}`) unless the user allowed this call past it ([`Allowed`]: the hub asks the user on a
//!   card, `more_items`, as v2 asked; past the chat's, its count starts again, as v2's did);
//! - a refusal writes nothing: a list of changes is checked whole before any is written, and v2's
//!   `refused` log line is not written either.

use super::write;
use super::{Projects, Seqs, create, edit, model};
use faustian_hub_wire::HubError;
use faustian_proto::ErrorCode;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

/// The ops an agent calls here.
pub const OPS: [&str; 2] = ["items.create", "items.update"];

/// v2's `MAX_PER_CALL`: the items one call may make or change.
pub const MAX_PER_CALL: usize = 50;

/// v2's `MAX_PER_CHAT`: the items one chat's agent may make.
pub const MAX_PER_CHAT: usize = 200;

/// How many items each chat's agent has made (v2's `createdBy`, by chat key): kept while the
/// hub runs, as v2 kept it while its window did.
#[derive(Default)]
pub struct Counts(Mutex<HashMap<String, usize>>);

impl Counts {
    fn of(&self, chat: &str) -> usize {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.get(chat).copied().unwrap_or(0)
    }

    fn reset(&self, chat: &str) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.remove(chat);
    }

    fn add(&self, chat: &str, n: usize) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *m.entry(chat.to_string()).or_insert(0) += n;
    }
}

/// An agent that calls (v2's resolved caller): the project and item its chat works on (none
/// when no item's runtime names its chat), its role and its name in the logs.
#[derive(Debug, Clone)]
pub struct Who {
    pub project: String,
    pub item: String,
    pub role: String,
    pub may_accept: bool,
    pub by: String,
}

impl Who {
    /// The caller [`model::may`] judges.
    pub fn caller(&self) -> model::Caller<'_> {
        model::Caller::Agent {
            item: Some(self.item.as_str()).filter(|i| !i.is_empty()),
            role: Some(self.role.as_str()),
            may_accept: self.may_accept,
        }
    }

    /// Whether it is a planner (v2: `caller.role === 'planner'`).
    pub fn planner(&self) -> bool {
        self.role == "planner"
    }

    /// Its own item in project `p`, when it works on one there.
    pub fn own_in(&self, p: &super::Project) -> Option<&str> {
        (!self.item.is_empty() && self.project == p.id && p.items.contains_key(&self.item))
            .then_some(self.item.as_str())
    }

    /// Why it may not do `action` to `target`, as [`model::may`] says it; `None` when it may.
    pub fn refusal(
        &self,
        p: &super::Project,
        items: &model::Items,
        action: &str,
        target: Option<&model::Item>,
    ) -> Option<HubError> {
        let why = model::may(
            &self.caller(),
            action,
            target,
            items,
            &p.root_id(),
            model::Settings::default(),
        );
        (!why.is_empty()).then(|| {
            let mut e = HubError::new(ErrorCode::Refused, format!("not allowed: {why}"));
            e.detail = json!({"code": "items_not_allowed",
                "args": {"action": action, "item": target.map(|t| t.id.as_str())}})
            .as_object()
            .cloned();
            e
        })
    }
}

/// The agent of chat `me` among `all`'s projects (v2's `resolveCaller`): the first item whose
/// runtime has a row for its chat.
pub fn who(all: &Projects, me: &str) -> Who {
    for p in &all.list {
        let Some(Value::Object(items)) = p.runtime.get("items") else {
            continue;
        };
        for (id, r) in items {
            let row = r
                .get("chats")
                .and_then(Value::as_array)
                .and_then(|l| l.iter().find(|c| c["chat"] == me));
            if let Some(c) = row {
                let s = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("");
                let name = if s("nickname").is_empty() {
                    s("account")
                } else {
                    s("nickname")
                };
                let role = if s("role").is_empty() {
                    "worker"
                } else {
                    s("role")
                };
                return Who {
                    project: p.id.clone(),
                    item: id.clone(),
                    role: role.to_string(),
                    may_accept: c.get("mayAccept").is_some_and(super::truthy),
                    by: format!("agent {name}").trim().to_string(),
                };
            }
        }
    }
    Who {
        project: String::new(),
        item: String::new(),
        role: "worker".into(),
        may_accept: false,
        by: "agent".into(),
    }
}

/// The limits the user let this call past (v2's `askMore` answered Allow).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    /// More than [`MAX_PER_CALL`] in this call.
    pub call: bool,
    /// More than [`MAX_PER_CHAT`] in this chat: its count starts again with this call.
    pub chat: bool,
}

/// v2's `askedMore`: too many items in this call, or made in this chat, unless `allowed`; the
/// most as the registry has them now (`most`).
fn limits(
    op: &str,
    args: &Map<String, Value>,
    me: &str,
    counts: &Counts,
    allowed: Allowed,
    most: super::Limits,
) -> Result<usize, HubError> {
    let (per_call, per_chat) = (most.per_call, most.per_chat);
    let count = if op == "items.create" {
        create::count_batch(args.get("items"))?
    } else {
        args.get("items")
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    };
    let refused = |code: &str, n: usize, most: usize, why: String| {
        let mut e = HubError::new(ErrorCode::Refused, why);
        e.detail = json!({"code": code, "args": {"count": n, "most": most}})
            .as_object()
            .cloned();
        e
    };
    if count > per_call && !allowed.call {
        return Err(refused(
            "items_call_limit",
            count,
            per_call,
            format!("more than {per_call} items in one call, and the user did not allow it"),
        ));
    }
    if op == "items.create" && counts.of(me) + count > per_chat {
        if allowed.chat {
            counts.reset(me);
            return Ok(count);
        }
        return Err(refused(
            "items_chat_limit",
            counts.of(me) + count,
            per_chat,
            format!("more than {per_chat} items in this chat, and the user did not allow more"),
        ));
    }
    Ok(count)
}

/// `items.create` or `items.update` from the agent of chat `me` (its chat's key), on the
/// projects of the home and `folders` (the hub's, never the agent's), within `most` (the
/// registry's limits now) or past the ones `allowed`.
#[allow(clippy::too_many_arguments)]
pub fn call(
    home: Option<&Path>,
    folders: &[String],
    me: &str,
    op: &str,
    args: &Map<String, Value>,
    counts: &Counts,
    seqs: &Seqs,
    allowed: Allowed,
    most: super::Limits,
) -> Result<Value, HubError> {
    if !OPS.contains(&op) {
        return Err(HubError::new(
            ErrorCode::UnknownOp,
            format!("unknown operation: {op}"),
        ));
    }
    super::only_the_app_gives_folders(op, args, false)?;
    let _one = write::WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let all = Projects::discover(home, folders);
    seqs.seen(&all);
    let who = who(&all, me);
    // v2's `projectOf`: the project named, else the agent's own, else the only one.
    let named = args
        .get("project")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let p = match all.list.iter().find(|p| p.id == who.project) {
        Some(own) if named.is_none() => own,
        _ => all.project_of(named)?,
    };
    let count = limits(op, args, me, counts, allowed, most)?;
    let r = if op == "items.create" {
        let r = create::create(p, args, Some(&who))?;
        counts.add(me, count);
        r
    } else {
        edit::update(p, args, Some(&who))?
    };
    seqs.seen(&Projects::discover(home, folders));
    Ok(r)
}
