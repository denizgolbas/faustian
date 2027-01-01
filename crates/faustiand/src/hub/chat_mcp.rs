//! A chat's own MCP servers (98k3ly): how each stands for it (`chat.mcp`), one turned off for it
//! alone or given to it (`chat.mcpSet`, saved with the chat at once), and its agent taking up its
//! session with them ([`Hub::mcp_due`]). The agent is stopped and started again at once, and it
//! loads its session (`session/load`) as a chat that slept and woke does. This happens only while
//! the agent is at rest; a choice made during a turn or a question waits, and the last one goes.
//! An agent that cannot load its session would lose it, so its choice is refused
//! (`mcp_no_reload`). Keys and names only: never a server's command, address or value.

use super::sleeper::view;
use super::*;
use crate::mcp::servers::{self, Caps};

/// Whether a choice of the chat's waits for its agent: its session was opened with other
/// choices than the chat has now.
fn pending(e: &Entry) -> bool {
    e.session.agent.is_some()
        && e.session.session_id.is_some()
        && e.session.mcp_chosen.as_ref() != Some(&e.chat.mcp)
}

/// Why its agent cannot take its servers now: its work, a question, a message waiting
/// ([`crate::sleep::work_reason`]); none when it is at rest.
fn busy(e: &Entry) -> Option<crate::sleep::Why> {
    let scheduled: Vec<crate::sleep::Scheduled> = e.session.scheduled.values().cloned().collect();
    let now = crate::chats::now_ms() as i64;
    crate::sleep::work_reason(&view(e, &scheduled, false), now)
}

/// Whether its agent can take up its session in a new process (ACP `loadSession`); true while
/// no agent runs (whether its next one can is known when it starts).
fn reloads(e: &Entry) -> bool {
    e.session
        .agent
        .as_ref()
        .is_none_or(|a| a.can_load_session())
}

/// `mcp_no_reload`: the agent would lose its session.
fn no_reload(chat: &str) -> HubError {
    refused(
        ErrorCode::Refused,
        Notice::new(
            "mcp_no_reload",
            json!({"chat": chat}),
            "This chat's agent cannot take up its session again, so its MCP servers cannot \
             change without losing the conversation; nothing was changed. A new chat gets them \
             as the Settings say.",
        ),
    )
}

/// What the hub knows of a chat's session for `chat.mcp`, taken under the lock.
struct Seen {
    key: String,
    account: String,
    folder: String,
    chosen: servers::Chosen,
    caps: Option<Caps>,
    running: Vec<String>,
    failed: Vec<String>,
    auth: Vec<String>,
    /// Each sign-in card's server and state, in order.
    cards: Vec<(String, String)>,
    agent: bool,
    reloads: bool,
    pending: bool,
    waits: Option<String>,
}

/// What a choice waits for, as `chat.mcp`'s `waitsFor` says it: the chat's state (`running`,
/// `permission`, `starting`…), or the reason's key (`permission`, `queued`, `toolCall`…).
fn waits_for(w: crate::sleep::Why) -> String {
    match (w.key, w.arg) {
        ("state", Some(state)) => state,
        (key, _) => key.to_string(),
    }
}

impl Hub {
    /// `chat.mcp {chat}`: the MCP servers as the chat sees them ([`servers::chat_rows`]), each
    /// with whether its session runs it (`running`), whether its agent said it did not start
    /// (`failed`) and its sign-in (`signIn`: `needed`, or its card's state). Also whether an agent
    /// runs, whether it can take up its session (`reloads`; `mcp_no_reload` is the refusal), and
    /// whether a choice waits for it (`pending`, and what it waits for: `waitsFor`). The files are
    /// read off the hub's threads.
    pub(super) fn chat_mcp(&self, conn: &Conn, id: u64, args: &Map<String, Value>) {
        match self.chat_mcp_view(args) {
            Err(err) => conn.reply(id, Err(err)),
            Ok(view) => {
                let conn = conn.clone();
                tokio::spawn(async move {
                    let answer = view
                        .await
                        .map_err(|e| HubError::new(ErrorCode::Internal, e.to_string()));
                    conn.reply(id, answer);
                });
            }
        }
    }

    /// [`Hub::chat_mcp`]'s answer, read off the hub's threads (an outside MCP client's
    /// `list_chat_mcp_servers` too).
    pub(super) fn chat_mcp_view(
        &self,
        args: &Map<String, Value>,
    ) -> Result<tokio::task::JoinHandle<Value>, HubError> {
        let seen = (|| {
            let name = args
                .get("chat")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("chat.mcp needs chat"))?;
            let mut chats = self.chats.lock().unwrap();
            let e = Self::chat_of(&mut chats, name)?;
            let running = e
                .session
                .mcp_given
                .iter()
                .filter_map(|s| s["name"].as_str().map(str::to_string))
                .collect();
            let cards = e
                .chat
                .items
                .iter()
                .filter(|i| i["kind"] == "signin")
                .filter_map(|i| Some((i["server"].as_str()?.into(), i["state"].as_str()?.into())))
                .collect();
            let pending = pending(e);
            Ok::<_, HubError>(Seen {
                key: e.chat.key.clone(),
                account: e.chat.account.clone(),
                folder: e.chat.folder.clone(),
                chosen: e.chat.mcp.clone(),
                caps: e.session.mcp_caps,
                running: if e.session.session_id.is_some() {
                    running
                } else {
                    Vec::new()
                },
                failed: e.session.mcp_failed.clone(),
                auth: e.session.mcp_auth.clone(),
                cards,
                agent: e.session.agent.is_some(),
                reloads: reloads(e),
                pending,
                waits: if pending {
                    busy(e).map(waits_for)
                } else {
                    None
                },
            })
        })();
        let seen = seen?;
        let root = self.root.clone();
        Ok(tokio::task::spawn_blocking(move || {
            let f = chat_found(&root, &seen.account, &seen.folder);
            // With no session yet, as an agent that connects to every kind would be given them.
            let caps = seen.caps.unwrap_or(Caps {
                http: true,
                sse: true,
            });
            let mut rows = servers::chat_rows(
                &f.list,
                &f.account,
                Path::new(&seen.folder),
                caps,
                &f.native,
                &f.dirs,
                &seen.chosen,
                f.home.as_deref(),
            );
            for r in &mut rows {
                let name = r["name"].as_str().unwrap_or("").to_string();
                let running = seen.running.contains(&name);
                let card = seen
                    .cards
                    .iter()
                    .rev()
                    .find(|(s, _)| *s == name)
                    .map(|(_, st)| st.clone());
                let sign_in = match card {
                    Some(st) => Some(st),
                    None if seen.auth.contains(&name) => Some("needed".to_string()),
                    None => None,
                };
                r["running"] = json!(running);
                r["failed"] = json!(running && seen.failed.contains(&name));
                if let Some(st) = sign_in.filter(|_| running) {
                    r["signIn"] = json!(st);
                }
            }
            let mut answer = json!({
                "chat": seen.key,
                "servers": rows,
                "agent": seen.agent,
                "reloads": seen.reloads,
                "pending": seen.pending,
            });
            if let Some(w) = seen.waits {
                answer["waitsFor"] = json!(w);
            }
            answer
        }))
    }

    /// `chat.mcpSet {chat, key, on}`, as the proven window asks or the owner allowed on an owner
    /// card ([`super::owner`]); the gate is the caller's. Gives the server to the chat
    /// (`on`; one that goes only to the chats it is given to as well) or turns it off for it
    /// alone. The choice is saved with the chat at once, then `chat.mcpChanged {chat}`. It goes
    /// to the agent now (`applies: now`) when the agent is at rest, else once it is (`waits`); with
    /// no agent, at its next start (`next`); `same` when its session has it so already. An agent
    /// that cannot take up its session is refused `mcp_no_reload`, and nothing is kept.
    pub(super) fn chat_mcp_set(
        self: &Arc<Self>,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.mcpSet needs chat"))?;
        let key = args
            .get("key")
            .and_then(Value::as_str)
            .filter(|k| servers::is_key(k))
            .ok_or_else(|| {
                refused(
                    ErrorCode::BadArgs,
                    Notice::new(
                        "mcp_unknown_key",
                        json!({}),
                        "Not an MCP server's key (chat.mcp's key).",
                    ),
                )
            })?
            .to_string();
        let on = args
            .get("on")
            .and_then(Value::as_bool)
            .ok_or_else(|| bad("chat.mcpSet needs on (true or false)"))?;
        let home = servers_home(places::home().as_deref(), &self.root);
        let only = servers::only_chats(
            &servers::Places {
                home: home.as_deref(),
                root: &self.root,
            },
            &servers::read_file,
            &key,
        );
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        if !reloads(e) {
            return Err(no_reload(&e.chat.key));
        }
        let changed = e.chat.mcp.set(&key, on, only);
        if changed {
            e.chat.keep();
        }
        let chat = e.chat.key.clone();
        let applies = if e.session.agent.is_none() {
            if e.chat.state == "starting" {
                "waits"
            } else {
                "next"
            }
        } else if e.session.session_id.is_none() || pending(e) {
            "waits"
        } else {
            "same"
        };
        drop(chats);
        self.poke();
        if changed {
            crate::errln!(
                "faustiand: mcp chat {chat}: {key} {}",
                if on { "on" } else { "off" }
            );
            self.events.lock().unwrap().chat_mcp(&chat);
        }
        let applies = if applies == "waits" && self.mcp_due(&chat) {
            "now"
        } else {
            applies
        };
        Ok(json!({"chat": chat, "key": key, "on": on, "applies": applies}))
    }

    /// The chat's MCP choices go to its agent if one waits ([`pending`]) and the agent is at rest
    /// ([`busy`]): it stops, and a new one takes up its session at once with the servers the
    /// choices give, as a chat that slept and woke. Its settings come back; a message sent
    /// meanwhile waits for it. True when it started again.
    pub(super) fn mcp_due(self: &Arc<Self>, key: &str) -> bool {
        let mut chats = self.chats.lock().unwrap();
        let Some(e) = chats.get_mut(key) else {
            return false;
        };
        if e.chat.closed || !pending(e) || !reloads(e) || busy(e).is_some() {
            return false;
        }
        let Some(old) = e.session.agent.take() else {
            return false;
        };
        let s = &mut e.session;
        // Its token goes with its agent: the next session gets a new one.
        s.team_token = None;
        s.busy = false;
        if let Some(sid) = s.session_id.take() {
            s.saved_session = Some(sid.0);
        }
        s.scheduled.clear();
        s.self_turn_at = None;
        s.self_turn_started_at = None;
        e.chat.keep_settings();
        e.chat.close_open();
        e.chat.options.clear();
        e.chat.commands.clear();
        e.chat.can_steer = false;
        e.chat.set_state("starting");
        e.chat.keep();
        let (k, account, folder) = (
            e.chat.key.clone(),
            e.chat.account.clone(),
            e.chat.folder.clone(),
        );
        self.events.lock().unwrap().list(Self::summaries(&chats));
        drop(chats);
        crate::errln!("faustiand: mcp chat {key}: its agent takes up its session again");
        let me = self.clone();
        // The old agent ends first: two never hold the session at once.
        tokio::spawn(async move {
            old.shutdown_with(Duration::from_secs(1)).await;
            me.open_session(k, account, folder).await;
        });
        true
    }

    /// Each open chat whose MCP choice waits takes it if its agent is at rest now (the sleep
    /// round's look: a question answered or a scheduled job done ends no turn).
    pub(super) fn mcp_due_all(self: &Arc<Self>) {
        let keys: Vec<String> = self
            .chats
            .lock()
            .unwrap()
            .values()
            .filter(|e| pending(e))
            .map(|e| e.chat.key.clone())
            .collect();
        for k in keys {
            self.mcp_due(&k);
        }
    }
}
