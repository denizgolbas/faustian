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
//! - `team.stopTurn {chat}` (`stop`) → `{chat, state}`: stops the turn another chat is
//!   running, as the user's stop does (its open permission questions are cancelled, its chain
//!   of team messages is cut; the messages waiting in it stay), and a running turn's chat
//!   says who stopped it (a `stopped_by {name, chat}` notice). Refused: the reach refusals and
//!   `team_unknown_chat {chat}` ([`super::target`], as every op naming a chat), `team_own_chat
//!   {}`, `team_closed {chat}`.
//! - `team.flag {chat, flag, on}` (`set_chat_flag`) → `{chat, flag, on}`: marks a chat
//!   (the caller's own among them) for the user, as the user's `chat.flag` does: `starred`
//!   (followed) or `important`. Refused: `team_unknown_chat {chat}`, `team_closed {chat}`,
//!   `team_bad_args {arg}` (a flag that is neither, an `on` that is no boolean).
//! - `team.option {chat, model?, effort?, mode?}` (`set_chat_option`) → `{chat, options}`: sets a
//!   chat's (the caller's own among them) model, effort or mode for its next turns, each a
//!   choice its agent offers (`list_chats` gives a chat's `options`). Refused before anything
//!   is set: `team_bad_args {arg}` (none given), `team_unknown_chat {chat}`, `team_closed
//!   {chat}`, `team_not_running {chat}` (its agent is not running: no settings to set),
//!   `setting_missing {kind}`, `setting_not_offered {kind, value, choices}`, `team_auto_mode
//!   {value}` (a mode that lets the agent act without asking: the user's choice only, with no
//!   way for an agent to confirm it); `team_option_failed {kind, value, error}` when the agent
//!   does not take one.
//! - `team.accounts {}` (`list_accounts`) → `{accounts: [...]}`: the user's accounts as the
//!   hub's `accounts.list` gives them, with only the fields of [`ACCOUNT_FIELDS`] (v2's: no
//!   folder, email, token or sign-in command); one not signed in says so in words
//!   (`signInNote`).
//! - `team.projects {}` (`list_projects`) → `{projects: [{name, path, display, open?}]}`, as v2's
//!   `projects.list`: the known projects (the folders the hub's chats work in, open or closed),
//!   the open chats' first (`open: true`), each one a folder the caller's agent may start
//!   agents in now (`start_agent` checks it as [`super::inside`] does: Faustian's own data, a
//!   folder no longer there, the root and the home unless it works there, are left out);
//!   `display` says the home as `~`.

use super::{Answer, Hub, closed, limits, target, team_off};
use crate::chats::Notice;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::time::Duration;

/// The codes an agent's `create_items` or `update_items` is refused with as they are
/// ([`Hub::team_items`]); any other refusal is `items_refused`, in its own words.
const ITEM_CODES: [&str; 9] = [
    "items_not_allowed",
    "items_call_limit",
    "items_chat_limit",
    "items_not_a_list",
    "items_too_deep",
    "item_not_an_object",
    "item_title_needed",
    "item_no_parent",
    "folders_ui_only",
];

/// What an agent sees of an account (`list_accounts`), as v2 gave it: its name and card, its
/// plan and models, and its usage limits (percent used, when they reset). Never its folder
/// (the sign-in command names it), the words its sign-in says (an email, say) or what this
/// computer lacks (`setup`, commands with paths). `quotaWarn` too: the usage window past a share
/// of its limit, from what its agents said of their use.
const ACCOUNT_FIELDS: [&str; 22] = [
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
    "usage",
    "quotaWarn",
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
        if !super::is_client(me) {
            chats.get(me).ok_or_else(team_off)?;
        }
        let mut st = self.team.lock().unwrap();
        // An outside client's answer that came while no call waited (kept for it).
        if super::is_client(me)
            && let Some((answer, _)) = st.kept.remove(&id)
        {
            return Ok(Answer::Now(answer));
        }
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
        let seen = self.seen();
        let (key, running, by) = {
            let chats = self.chats.lock().unwrap();
            let by = self.caller_name(&chats, me).ok_or_else(team_off)?;
            let target = target(&chats, me, &seen, name)?;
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
            let notice = if super::is_client(me) {
                Notice::new(
                    "stopped_by_client",
                    json!({"name": by}),
                    format!("{by} stopped this turn: an MCP client outside Faustian."),
                )
            } else {
                Notice::new(
                    "stopped_by",
                    json!({"name": by, "chat": me}),
                    format!("{by} stopped this turn: an agent of the team."),
                )
            };
            self.with_chat(&key, |e| e.chat.notice(&notice));
        }
        Ok(Answer::Now(answer))
    }

    /// `team.flag`: whoever calls it, the mark is the user's (their chat list shows it).
    pub(in crate::hub) fn team_flag(
        &self,
        me: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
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
        let seen = self.seen();
        let key = {
            let chats = self.chats.lock().unwrap();
            let target = target(&chats, me, &seen, name)?;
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

    /// `team.projects` for `me`: the known projects its agent may start agents in.
    pub(in crate::hub) fn team_projects(&self, me: &str) -> Answer {
        let (base, open, all) = {
            let chats = self.chats.lock().unwrap();
            let base = chats
                .get(me)
                .map(|e| e.chat.folder.clone())
                .unwrap_or_default();
            let mut open = std::collections::BTreeSet::new();
            let mut all = std::collections::BTreeSet::new();
            for e in chats.values() {
                if !e.chat.closed {
                    open.insert(e.chat.folder.clone());
                }
                all.insert(e.chat.folder.clone());
            }
            (base, open, all)
        };
        // Checked off the lock: each is read on the disk.
        let home = crate::places::home();
        let never = super::Never::new(home.as_deref(), &self.root);
        let known: Vec<String> = all.iter().cloned().collect();
        let rows: Vec<Value> = open
            .iter()
            .chain(all.iter().filter(|f| !open.contains(*f)))
            .filter(|f| !f.is_empty() && super::inside(&base, f, &known, &never).is_ok())
            .map(|f| project_row(f, open.contains(f), home.as_deref()))
            .collect();
        Answer::Now(json!({"projects": rows}))
    }

    /// `team.createProject {folder, title, goal?, baseBranch?, personal?}` (`create_project`): a
    /// work-item project made by the calling chat's agent, as v2's `createForAgent` makes it
    /// ([`crate::projects::make::for_agent`]): only while the user lets agents make projects
    /// (`mayCreateProjects`), in the caller's folder, one inside it, or the folder of an open chat
    /// it may reach ([`crate::reach`]). The answer is the project's snapshot; a refusal keeps its code
    /// (`project_create_off`, `project_create_outside {folder, cwd}`, `project_create_home`,
    /// `project_create_data {folder}`, `project_create_removed`, and the app's own
    /// `project_folder_missing {folder}`, `project_title_needed`, `project_exists {folder, id}`),
    /// any other v2's words (`project_create_refused`).
    pub(in crate::hub) fn team_create_project(
        &self,
        me: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        use crate::projects::make;
        let seen = self.seen();
        let (key, nickname, cwd, known) = {
            let chats = self.chats.lock().unwrap();
            let (nickname, cwd) = chats
                .get(me)
                .map(|e| (e.chat.nickname.clone(), e.chat.folder.clone()))
                .unwrap_or_default();
            // The folders of the open chats the caller may reach (crate::reach, or a pair the
            // user let through), not every chat's: a chat it cannot reach is not its work, and a
            // closed one's folder is not open in Faustian (v2's words).
            let views: Vec<crate::reach::Chat> = chats.values().map(super::view).collect();
            let known: Vec<String> = match chats.get(me).map(super::view) {
                None => Vec::new(),
                Some(mine) => chats
                    .values()
                    .filter(|e| e.chat.key != me && !e.chat.closed)
                    .filter(|e| {
                        let to = super::view(e);
                        crate::reach::can_message(seen.setting, &views, &mine, &to) == json!(true)
                            || seen.open.contains(&crate::reach_file::pair(me, to.key))
                    })
                    .map(|e| e.chat.folder.clone())
                    .filter(|f| !f.is_empty())
                    .collect(),
            };
            (me.to_string(), nickname, cwd, known)
        };
        let may = self.reach.lock().unwrap().saved.may_create_projects;
        let home = crate::places::home();
        let caller = make::Caller {
            key: &key,
            nickname: &nickname,
            cwd: &cwd,
        };
        let made = tokio::task::block_in_place(|| {
            make::for_agent(home.as_deref(), args, &caller, &known, &self.root, may)
        });
        if let Ok(snap) = &made {
            // The user hears of it (v2's projectByAgent): the app only, never an agent.
            let mut data = Map::new();
            for k in ["title", "folder", "personal"] {
                data.insert(k.into(), snap.get(k).cloned().unwrap_or(Value::Null));
            }
            data.insert(
                "project".into(),
                snap.get("id").cloned().unwrap_or(Value::Null),
            );
            data.insert("by".into(), json!({"chat": key, "nickname": nickname}));
            self.events.lock().unwrap().created(data);
        }
        made.map(Answer::Now).map_err(|e| {
            let detail = e.detail.unwrap_or_default();
            let code = match detail.get("code").and_then(Value::as_str) {
                Some("project_create_off") => "project_create_off",
                Some("project_create_outside") => "project_create_outside",
                Some("project_create_home") => "project_create_home",
                Some("project_create_data") => "project_create_data",
                Some("project_create_removed") => "project_create_removed",
                Some("project_folder_missing") => "project_folder_missing",
                Some("project_title_needed") => "project_title_needed",
                Some("project_exists") => "project_exists",
                _ => "project_create_refused",
            };
            let args = detail.get("args").cloned().unwrap_or_else(|| json!({}));
            Notice::new(code, args, e.message)
        })
    }

    /// `team.createItems {project?, parent?, items, draft?}` (`create_items`) and
    /// `team.updateItems {project?, items}` (`update_items`): v2's `items.create` and
    /// `items.update` from the calling chat's agent ([`crate::projects::agent`]), as the item its
    /// chat works on and its role let it: a chat no item's runtime names changes none. The
    /// projects looked in are the app's and the chat's item's. A refusal keeps its code (v2's
    /// words: `items_not_allowed {action, item}`, `items_call_limit {count, most}`,
    /// `items_chat_limit {count, most}`, and the app's own, `item_title_needed` say), and
    /// `items_refused` for one with none; nothing is written on a refusal.
    pub(in crate::hub) fn team_items(
        &self,
        me: &str,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let mut folders = self.projects_watch.lock().unwrap().folders.clone();
        let bound = self.item_chats.lock().unwrap().get(me).cloned();
        if let Some(b) = bound {
            folders.push(b.folder().to_string_lossy().into_owned());
        }
        let home = crate::places::home();
        let r = tokio::task::block_in_place(|| {
            crate::projects::agent::call(
                home.as_deref(),
                &folders,
                me,
                op,
                args,
                &self.item_counts,
                &self.projects_seq,
            )
        });
        r.map(Answer::Now).map_err(|e| {
            let detail = e.detail.unwrap_or_default();
            let said = detail.get("code").and_then(Value::as_str);
            let code = ITEM_CODES
                .into_iter()
                .find(|c| Some(*c) == said)
                .unwrap_or("items_refused");
            let args = detail.get("args").cloned().unwrap_or_else(|| json!({}));
            Notice::new(code, args, e.message)
        })
    }

    /// `team.option`: checked here, set by the agent later (an ACP request).
    pub(in crate::hub) fn team_option(
        self: &Arc<Self>,
        me: &str,
        args: &Map<String, Value>,
    ) -> Result<Answer, Notice> {
        let given = option_asks(args)?;
        let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
        let seen = self.seen();
        let (key, agent, sid, rows) = {
            let chats = self.chats.lock().unwrap();
            let target = target(&chats, me, &seen, name)?;
            running(target)?
        };
        self.set_options(key, agent, sid, rows, given)
            .map(Answer::Later)
    }

    /// Sets the asked settings on a chat's agent (`team.option`, and the hub's own
    /// `chat.setOption`): every one checked before any is set; answered `{chat, options}` once
    /// the agent has them.
    pub(in crate::hub) fn set_options(
        self: &Arc<Self>,
        key: String,
        agent: Arc<faustian_agent::Agent>,
        sid: faustian_agent::SessionId,
        rows: Vec<Value>,
        given: Vec<(&'static str, String)>,
    ) -> Result<Later, Notice> {
        let mut picks = Vec::new();
        for (kind, value) in &given {
            if let Some(id) = setting(&rows, kind, value)? {
                picks.push((*kind, id, value.clone()));
            }
        }
        let me = self.clone();
        Ok(Box::pin(async move {
            let mut now = None;
            for (kind, id, value) in picks {
                let failed = |error: String| {
                    Notice::new(
                        "team_option_failed",
                        json!({"kind": kind, "value": value, "error": error}),
                        format!("The {kind} could not be set to {value:?}: {error}"),
                    )
                };
                match tokio::time::timeout(limit(), agent.set_config_option(&sid, &id, &value))
                    .await
                {
                    Ok(Ok(v)) => now = Some(v),
                    Ok(Err(e)) => return Err(failed(e.to_string())),
                    Err(_) => return Err(failed("the agent did not answer in time".into())),
                }
            }
            let rows = match now {
                Some(v) => {
                    let rows = crate::options::parse(&v);
                    if me.is_current(&key, &agent) {
                        me.with_chat(&key, |e| e.chat.set_options(rows.clone()));
                    }
                    rows
                }
                None => rows,
            };
            Ok(json!({"chat": key, "options": rows}))
        }))
    }
}

/// The work `set_options` leaves for later: the agent's answers.
pub(in crate::hub) type Later =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value, Notice>> + Send>>;

/// The settings asked for (`model`, `effort`, `mode`; blank ones are not asked); refused when
/// there is none.
pub(in crate::hub) fn option_asks(
    args: &Map<String, Value>,
) -> Result<Vec<(&'static str, String)>, Notice> {
    let given: Vec<(&'static str, String)> = ["model", "effort", "mode"]
        .into_iter()
        .filter_map(|k| {
            let v = args.get(k).and_then(Value::as_str)?.trim();
            (!v.is_empty()).then(|| (k, v.to_string()))
        })
        .collect();
    if given.is_empty() {
        return Err(Notice::new(
            "team_bad_args",
            json!({"arg": "model"}),
            "Give model, effort or mode: a choice of the chat's options in list_chats.",
        ));
    }
    Ok(given)
}

/// A chat's key, agent, session and options, when it is open and its agent is running.
pub(in crate::hub) fn running(
    e: &super::Entry,
) -> Result<
    (
        String,
        Arc<faustian_agent::Agent>,
        faustian_agent::SessionId,
        Vec<Value>,
    ),
    Notice,
> {
    let key = e.chat.key.clone();
    if e.chat.closed {
        return Err(closed(&key));
    }
    let (Some(agent), Some(sid)) = (&e.session.agent, &e.session.session_id) else {
        return Err(Notice::new(
            "team_not_running",
            json!({"chat": key}),
            format!("{key}'s agent is not running, so it has no settings to set now."),
        ));
    };
    Ok((key, agent.clone(), sid.clone(), e.chat.options.clone()))
}

/// How long the agent may take to set one (as for the user's `chat.option`).
fn limit() -> Duration {
    super::super::start_limit()
}

/// The option id that sets `kind` to `value` in a chat whose options are `rows`; none when it
/// is so already. Refused when the agent has no such setting, does not offer that choice, or
/// it is a mode that acts without asking.
fn setting(rows: &[Value], kind: &str, value: &str) -> Result<Option<String>, Notice> {
    let row = rows.iter().find(|o| match kind {
        "model" => super::super::is_model_option(o),
        "effort" => !super::super::is_model_option(o) && super::super::is_level_option(o),
        _ => crate::options::is_mode(o),
    });
    let Some(row) = row else {
        return Err(Notice::new(
            "setting_missing",
            json!({"kind": kind}),
            format!("The chat's agent has no {kind} setting."),
        ));
    };
    let choices: Vec<&str> = row["choices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["value"].as_str())
        .collect();
    if !choices.contains(&value) {
        return Err(Notice::new(
            "setting_not_offered",
            json!({"kind": kind, "value": value, "choices": choices}),
            format!(
                "{value:?} is not a {kind} the chat's agent offers; its choices: {}.",
                choices.join(", ")
            ),
        ));
    }
    if kind == "mode" && crate::options::is_automatic(row, value) {
        return Err(Notice::new(
            "team_auto_mode",
            json!({"value": value}),
            format!(
                "The mode {value:?} lets the agent act without asking: only the user chooses it."
            ),
        ));
    }
    if row["current"] == value {
        return Ok(None);
    }
    Ok(Some(row["id"].as_str().unwrap_or("").to_string()))
}

/// A known project as `list_projects` gives it (v2's row): its last name, its path, the path
/// with the home said as `~`, and `open` when an open chat works there.
fn project_row(folder: &str, open: bool, home: Option<&std::path::Path>) -> Value {
    let path = std::path::Path::new(folder);
    let name = path
        .file_name()
        .map_or_else(|| folder.to_string(), |n| n.to_string_lossy().into_owned());
    let display = home.and_then(|h| path.strip_prefix(h).ok()).map_or_else(
        || folder.to_string(),
        |rest| {
            if rest.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~{}{}", std::path::MAIN_SEPARATOR, rest.to_string_lossy())
            }
        },
    );
    let mut row = json!({"name": name, "path": folder, "display": display});
    if open {
        row["open"] = json!(true);
    }
    row
}

#[cfg(test)]
mod tests {
    use super::project_row;
    use serde_json::json;
    use std::path::{MAIN_SEPARATOR as SEP, Path};

    /// v2's row: the home said as `~`, `open` only when an open chat works there.
    #[test]
    fn a_known_projects_row_says_the_home_as_a_tilde() {
        let home = Path::new(if cfg!(windows) {
            r"C:\Users\u"
        } else {
            "/home/u"
        });
        let inner = home.join("code").join("app");
        let inner = inner.to_str().unwrap();
        assert_eq!(
            project_row(inner, true, Some(home)),
            json!({"name": "app", "path": inner, "display": format!("~{SEP}code{SEP}app"),
                "open": true})
        );
        let far = if cfg!(windows) {
            r"D:\work"
        } else {
            "/srv/work"
        };
        assert_eq!(
            project_row(far, false, Some(home)),
            json!({"name": "work", "path": far, "display": far})
        );
        let h = home.to_str().unwrap();
        assert_eq!(project_row(h, false, Some(home))["display"], "~");
    }
}
