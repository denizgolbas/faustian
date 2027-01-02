//! The chats the hub runs: each one's transcript (items in `schema/chat-items.json` shape), its
//! delta ring for resumes, and its subscribers. A change is one `chat.delta` (`schema/hub/
//! events.json`) sent to every subscriber in the chat lane, so a page and its deltas keep order.

use faustian_hub_wire::{Conn, Lane};
use faustian_proto::{Event, Msg};
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;

/// Deltas kept per chat for `chat.subscribe {since}`.
pub const RING: usize = 2000;
/// Items in a first page when `tail` is not given.
pub const TAIL: usize = 50;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// A UUID-shaped id, unique within this process (time, process id, counter).
pub fn new_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let t = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let p = std::process::id() as u64;
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (t >> 32) as u32,
        (t >> 16) as u16,
        (t & 0xfff) as u16,
        (p & 0xfff) as u16,
        n & 0xffff_ffff_ffff
    )
}

/// UTF-16 length (what `DeltaText.at` counts).
pub fn utf16_len(s: &str) -> u64 {
    s.encode_utf16().count() as u64
}

pub struct Sub {
    pub conn: Conn,
    pub id: String,
}

/// A title's length at most, in characters.
pub const TITLE_MAX: usize = 120;

/// A permission question's detail in a chat's row (what it would run or write), in characters.
pub const DETAIL_MAX: usize = 400;

/// The longest model id kept (`usage.model`); Claude's are about 30 characters.
const MODEL_MAX: usize = 100;
/// A handover's transcript at most, in characters (the files changed come after).
pub const HANDOVER_MAX: usize = 14000;
/// The longest first message a history row carries (characters, "…" included when cut).
pub const FIRST_MAX: usize = 2000;

/// A notice the hub writes in a chat: its `text` in English, a stable `code` the window can say
/// in the user's language, and `args`, the variable parts by name (the codes and their args:
/// `ChatItems` `NoticeItem` in the schema).
#[derive(Debug)]
pub struct Notice {
    pub code: &'static str,
    pub args: Value,
    pub text: String,
}

impl Notice {
    pub fn new(code: &'static str, args: Value, text: impl Into<String>) -> Self {
        Notice {
            code,
            args,
            text: text.into(),
        }
    }

    /// A notice the agent's adapter gave (ACP `notice {severity, title, description}`, sent
    /// because the hub says it takes them: "Model fallback", "Auto mode unavailable", an MCP
    /// server's start…): `agent_notice {severity, title, description}`, its words as they came
    /// (cut to 200 and 2000 characters). None without a title.
    /// The MCP servers a notice of Claude's adapter says did not start, and whether they wait
    /// for a sign-in: `MCP server "x" failed to start`, `MCP server "x" needs authentication`
    /// or `3 MCP servers failed to start` (their names quoted in the description). None for
    /// any other notice.
    pub fn mcp_servers(update: &Value) -> Option<(Vec<String>, bool)> {
        let title = update["title"].as_str()?.trim();
        if let Some(rest) = title.strip_prefix("MCP server \"") {
            for (end, auth) in [
                ("\" failed to start", false),
                ("\" needs authentication", true),
            ] {
                if let Some(name) = rest.strip_suffix(end)
                    && !name.is_empty()
                {
                    return Some((vec![name.to_string()], auth));
                }
            }
            return None;
        }
        // The count says how many names come first: the error after them may quote too.
        let count: usize = title
            .strip_suffix(" MCP servers failed to start")?
            .parse()
            .ok()?;
        let description = update["description"].as_str().unwrap_or("");
        let names: Vec<String> = description
            .split('"')
            .skip(1)
            .step_by(2)
            .take(count)
            .filter(|x| !x.is_empty())
            .map(str::to_string)
            .collect();
        (!names.is_empty()).then_some((names, false))
    }

    pub fn from_agent(update: &Value) -> Option<Notice> {
        let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
        let title = cut(update["title"].as_str()?.trim(), 200);
        if title.is_empty() {
            return None;
        }
        let description = cut(update["description"].as_str().unwrap_or("").trim(), 2000);
        let severity = update["severity"]
            .as_str()
            .filter(|s| matches!(*s, "info" | "warning" | "error"))
            .unwrap_or("info");
        let text = if description.is_empty() {
            title.clone()
        } else {
            format!("{title}: {description}")
        };
        Some(Notice::new(
            "agent_notice",
            json!({"severity": severity, "title": title, "description": description}),
            text,
        ))
    }
}

pub struct Chat {
    pub key: String,
    pub nickname: String,
    pub account: String,
    pub folder: String,
    pub state: String,
    pub epoch: u64,
    pub items: Vec<Value>,
    pub seq: u64,
    pub ring: VecDeque<(u64, Map<String, Value>)>,
    pub subs: Vec<Sub>,
    /// `n` of the agent item that is being written, if any.
    pub open_agent: Option<usize>,
    pub open_thought: Option<usize>,
    /// The user items that joined a running turn (steered, [`Chat::interject`]): not a turn's
    /// start ([`Chat::turn_reply`]).
    joined: std::collections::BTreeSet<usize>,
    /// The agent's item being written was cut by a user item that joined the turn
    /// ([`Chat::interject`]): its next words go on from it.
    agent_cut: bool,
    /// The agent items that go on from the one before them, cut only by a user item that joined
    /// the turn: one text with it ([`Chat::turn_reply`]).
    goes_on: std::collections::BTreeSet<usize>,
    pub last_activity: u64,
    /// Changed since it was last saved.
    pub dirty: bool,
    /// No agent process behind it (a saved chat back in a new hub): `sleeping` in its summary
    /// while idle, as in v2. Its next message wakes it (a state change ends this).
    pub asleep: bool,
    /// Its agent is starting again after it slept (its next message woke it): `waking` in its
    /// meta, so the page says "uyanıyor" and not "başlıyor", until it is ready (any other state).
    pub waking: bool,
    /// Closed: in the history (`chats.history`), not the open list.
    pub closed: bool,
    /// The settings it had when its agent last stopped (its model first; [`settings_of`]): set
    /// again once its next agent has its session ([`crate::hub`]), as v2's `restoreOptions`
    /// sets them. Saved with it, so a hub that starts again has them too, but for a mode that
    /// acts without asking: that one comes back only in this hub.
    pub kept_settings: Vec<Kept>,
    /// Its marks (`chat.flag`), saved with it.
    pub starred: bool,
    pub important: bool,
    /// Started with the team on (or put on it): on the team's work ([`crate::reach`]); saved.
    pub team: bool,
    /// How many cards asking the user whether an agent may reach it are open in it
    /// (`crate::hub`'s `reach_ask`): while one is, an idle chat's state is `permission`. Not
    /// saved: a card open when the hub ended is refused when it starts again.
    pub asking: usize,
    /// The user turned on its automatic approval (`chat.autoApprove`, the app's only): the hub
    /// answers its agent's permission questions "allow once" itself. Off when it starts, never
    /// passed on to a chat it starts or hands over to, and not saved: after the hub starts again
    /// it is off.
    pub auto_approve: bool,
    /// Its agent's settings ([`crate::options`] rows); none while no agent runs.
    pub options: Vec<Value>,
    /// How its last turn ended: "done", "interrupted" or "limit" (none before one, or when it
    /// came back from disk); with "limit", when the limit opens again (ms), if the agent said.
    pub stop: Option<&'static str>,
    pub resets_at: Option<i64>,
    /// What its agent last said of the account's rate limit ([`crate::limit::rate_limit`]);
    /// kept in memory only.
    pub rate_limit: Option<Value>,
    /// Failed while its agent was starting, so no turn ran (not cut short): the code of the
    /// notice that says why (`sign_in_needed`, `agent_did_not_start`…). Gone once the chat is
    /// anything but failed; not saved (a chat back from disk is idle, its next message starts
    /// it).
    pub not_started: Option<&'static str>,
    /// The user's messages waiting for the running turn to end (the hub's queue, as the meta
    /// says it).
    pub queued: Vec<String>,
    /// The attachments of `queued`'s messages, by place (saved with them; not in the meta).
    pub queued_attachments: Vec<Vec<Value>>,
    /// Which of them `chat.steer` takes into a running turn, by place (the hub's rule).
    pub queued_steerable: Vec<bool>,
    /// Who sent each of them, by place: `{chat, name}` for another agent's, none for the
    /// user's (`{}` in the meta; not saved: what waited comes back as the user's).
    pub queued_from: Vec<Option<Value>>,
    /// How many of `queued`, at its front, are held: they waited when the hub ended or the chat
    /// was closed, and go only when the user says (saved with it, as `queued` is).
    pub held: usize,
    /// How much of the agent's context the session uses (`{used, size}`), once it said.
    pub usage: Option<Value>,
    /// The agent's slash commands (`{name, description}`), as it last said; none while no agent
    /// runs.
    pub commands: Vec<Value>,
    /// Whether its agent takes a message into the running turn (`chat.steer`); false while no
    /// agent runs.
    pub can_steer: bool,
    /// How many of its subagents run now (the hub counts them).
    pub subagents: usize,
    /// The settings its agent offered last (kept when the agent ends): the new agent dialog
    /// offers its account's model and effort choices from them.
    pub seen_options: Vec<Value>,
    /// The chat it was handed over from (`chat.handover`): `{chat, name, title, account}`; saved
    /// with it.
    pub handed_from: Option<Value>,
    /// The chat it was handed over to: `{chat, name, account}`; saved with it.
    pub handed_to: Option<Value>,
    /// The open chats its agent may write to (`list_chats`' `canMessage` `true` or `"ask"`):
    /// each one's nickname, and whether the user is asked first; set by the hub as they change
    /// (its `set_peers`), said in its `chats.list` row only; not saved.
    pub peers: Vec<(String, bool)>,
    /// The team chat whose agent started it (`start_agent`, [`crate::team`]): `{chat, name}`,
    /// with `closed: true` while that chat is closed or deleted; saved with it.
    pub started_by: Option<Value>,
    /// How far down a chain of agents' starts it is: 0 for one the user started.
    pub team_depth: u32,
    /// Told when the chat changed in a way worth writing at once ([`Chat::keep`]): the hub saves
    /// then instead of at its next tick, so a hub that dies does not take it along.
    pub saver: Option<Arc<Notify>>,
    /// The project its folder is in ([`crate::places::Project`]): read when the chat is made or
    /// comes back from disk, and again each time a turn ends (its agent may have switched the
    /// branch); not saved.
    pub project: Option<crate::places::Project>,
    /// The title its agent gave it (Claude's adapter's `session_info_update`): said beside its
    /// name (`agentTitle`), never in place of it; saved.
    pub agent_title: Option<String>,
    /// Its own MCP choices (`chat.mcpSet`): the servers turned off for it alone, and those
    /// given to it although they go only to the chats they are given to; their keys, saved at
    /// once ([`crate::mcp::servers::Chosen`]).
    pub mcp: crate::mcp::servers::Chosen,
    /// The sign-in pages its MCP servers gave ([`crate::mcp_signin`]): each card's id and its
    /// address. In memory only, never in an item, saved or sent but to the window that opens
    /// it (`chat.signin`); a card back from disk, or whose agent ended, has none: expired.
    pub sign_ins: Vec<SignIn>,
    /// The agent's words held back while one of them may be such an address
    /// ([`Chat::stream_masked`]): of its answer, and of its thinking. Never kept.
    pub held_agent: String,
    pub held_thought: String,
}

/// A sign-in page of the chat's ([`Chat::sign_ins`]): its card's id, its address and, when the
/// agent asked for it as ACP's URL elicitation, our id of that request (answered with the card).
#[derive(Debug, Clone)]
pub struct SignIn {
    pub card: String,
    pub url: String,
    pub asked: Option<u64>,
}

/// A sign-in card's answer ([`Chat::sign_in_answer`]): its state now, the page's address to open
/// (with "Giriş yap" only) and our id of the agent's request, when it asked for the page.
#[derive(Debug, Clone)]
pub struct Answered {
    pub state: String,
    pub url: Option<String>,
    pub asked: Option<u64>,
}

/// A setting kept for a chat's next agent ([`settings_of`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub id: String,
    pub value: String,
    /// The value acts without asking: the user chose it, confirming, in this hub. It is set
    /// again on a chat woken or opened again here, never after the hub starts again (as
    /// automatic approval is off then), so it is not saved.
    pub automatic: bool,
}

/// A chat's settings (`options` rows) to set again on its next agent: each one's id and current
/// value, its model first (v2's order: a model may change what the others offer).
pub fn settings_of(options: &[Value]) -> Vec<Kept> {
    let mut all: Vec<(bool, Kept)> = options
        .iter()
        .filter_map(|o| {
            let (id, current) = (o["id"].as_str()?, o["current"].as_str()?);
            let kept = Kept {
                id: id.to_string(),
                value: current.to_string(),
                automatic: crate::options::is_automatic(o, current),
            };
            Some((o["category"] != "model", kept))
        })
        .collect();
    all.sort_by_key(|(later, _)| *later);
    all.into_iter().map(|(_, k)| k).collect()
}

impl Chat {
    /// Its agent stops (it sleeps or is closed): its settings are kept for the next one.
    pub fn keep_settings(&mut self) {
        if !self.options.is_empty() {
            self.kept_settings = settings_of(&self.options);
        }
    }

    pub fn new(key: String, nickname: String, account: String, folder: String, epoch: u64) -> Self {
        let project = crate::places::Project::of(&folder);
        Chat {
            key,
            nickname,
            account,
            folder,
            state: "starting".into(),
            epoch,
            items: Vec::new(),
            seq: 0,
            ring: VecDeque::new(),
            subs: Vec::new(),
            open_agent: None,
            open_thought: None,
            joined: Default::default(),
            agent_cut: false,
            goes_on: Default::default(),
            last_activity: now_ms(),
            dirty: true,
            asleep: false,
            waking: false,
            closed: false,
            kept_settings: Vec::new(),
            starred: false,
            important: false,
            team: false,
            auto_approve: false,
            asking: 0,
            options: Vec::new(),
            stop: None,
            resets_at: None,
            rate_limit: None,
            not_started: None,
            queued: Vec::new(),
            queued_attachments: Vec::new(),
            queued_steerable: Vec::new(),
            queued_from: Vec::new(),
            held: 0,
            usage: None,
            commands: Vec::new(),
            can_steer: false,
            subagents: 0,
            seen_options: Vec::new(),
            handed_from: None,
            handed_to: None,
            peers: Vec::new(),
            started_by: None,
            team_depth: 0,
            saver: None,
            project,
            agent_title: None,
            mcp: crate::mcp::servers::Chosen::default(),
            sign_ins: Vec::new(),
            held_agent: String::new(),
            held_thought: String::new(),
        }
    }

    /// A saved chat, back in a hub whose epoch is `epoch`: idle (its agent starts with the next
    /// message), its items as they were, `seq` from 0.
    pub fn from_saved(s: crate::store::Saved, epoch: u64) -> Self {
        let mut c = Chat::new(s.key, s.nickname, s.account, s.folder, epoch);
        c.state = "idle".into();
        c.items = s.items;
        c.last_activity = s.last_activity;
        c.dirty = false;
        c.asleep = true;
        c.closed = s.closed;
        c.kept_settings = s
            .settings
            .into_iter()
            .map(|(id, value)| Kept {
                id,
                value,
                automatic: false,
            })
            .collect();
        c.starred = s.starred;
        c.important = s.important;
        c.team = s.team;
        c.handed_from = s.handed_from;
        c.handed_to = s.handed_to;
        c.started_by = s.started_by;
        c.team_depth = s.team_depth;
        c.held = s.queued.len();
        c.queued = s.queued;
        // What waited comes back as the user's: one goes into a turn when it has no attachments.
        c.queued_steerable = (0..c.queued.len())
            .map(|i| s.queued_attachments.get(i).is_none_or(Vec::is_empty))
            .collect();
        c.queued_attachments = s.queued_attachments;
        c.stop = match s.stop.as_deref() {
            Some("done") => Some("done"),
            Some("interrupted") => Some("interrupted"),
            Some("limit") => Some("limit"),
            _ => None,
        };
        c.resets_at = s.resets_at.filter(|_| c.stop == Some("limit"));
        c.agent_title = s.agent_title;
        c.mcp = crate::mcp::servers::Chosen {
            off: s.mcp_off,
            on: s.mcp_on,
        };
        // A sign-in card that still asked or waited: its page went with the hub that had it.
        for item in &mut c.items {
            if item["kind"] == "signin" && matches!(item["state"].as_str(), Some("ask" | "waiting"))
            {
                item["state"] = json!("expired");
            }
        }
        c
    }

    /// The chat to save (`session_id`: its agent's session, if any).
    pub fn to_saved(&self, session_id: Option<String>) -> crate::store::Saved {
        crate::store::Saved {
            key: self.key.clone(),
            nickname: self.nickname.clone(),
            account: self.account.clone(),
            folder: self.folder.clone(),
            session_id,
            last_activity: self.last_activity,
            items: self.items.clone(),
            closed: self.closed,
            // Its settings as they are while an agent has them, else as they were kept; not a
            // mode that acts without asking (it does not outlive this hub).
            settings: if self.options.is_empty() {
                self.kept_settings.clone()
            } else {
                settings_of(&self.options)
            }
            .into_iter()
            .filter(|k| !k.automatic)
            .map(|k| (k.id, k.value))
            .collect(),
            starred: self.starred,
            important: self.important,
            team: self.team,
            handed_from: self.handed_from.clone(),
            handed_to: self.handed_to.clone(),
            started_by: self.started_by.clone(),
            team_depth: self.team_depth,
            queued: self.queued.clone(),
            queued_attachments: self.queued_attachments.clone(),
            // A turn at work when the chat is written is cut short if the hub ends now.
            stop: if self.at_work() {
                Some("interrupted".into())
            } else {
                self.stop.map(str::to_string)
            },
            resets_at: self.resets_at.filter(|_| !self.at_work()),
            agent_title: self.agent_title.clone(),
            mcp_off: self.mcp.off.clone(),
            mcp_on: self.mcp.on.clone(),
        }
    }

    /// Asleep and idle: `sleeping` in its row and its meta.
    pub fn sleeping(&self) -> bool {
        self.asleep && self.state == "idle"
    }

    /// Its agent stopped (the sleep rule, or closed): asleep until its next message, with a
    /// delta so a page that shows it marks it.
    pub fn fall_asleep(&mut self) {
        if !self.asleep {
            self.asleep = true;
            self.meta_changed();
        }
    }

    /// A turn runs or waits on the user's answer.
    fn at_work(&self) -> bool {
        matches!(self.state.as_str(), "running" | "permission")
    }

    pub fn meta(&self) -> Value {
        let mut m = json!({
            "nickname": self.nickname,
            "state": self.state,
            "cwd": self.folder,
            "account": self.account,
            "options": self.options,
            "queued": self.queued,
            "held": self.held,
            "commands": self.commands,
            "canSteer": self.can_steer,
            "outcome": self.outcome(),
        });
        if let Some(t) = &self.agent_title {
            m["agentTitle"] = json!(t);
        }
        // Said only while on: the page marks the chat ("Otomatik onay").
        if self.auto_approve {
            m["autoApprove"] = json!(true);
        }
        // Said only while it sleeps, as in its row: the page marks the chat ("☾ Uyuyor").
        if self.sleeping() {
            m["sleeping"] = json!(true);
        }
        // Said only while it wakes: the page says "uyanıyor" for "başlıyor".
        if self.waking {
            m["waking"] = json!(true);
        }
        if self.queued_attachments.iter().any(|a| !a.is_empty()) {
            let counts: Vec<usize> = (0..self.queued.len())
                .map(|i| self.queued_attachments.get(i).map_or(0, Vec::len))
                .collect();
            m["queuedAttachments"] = json!(counts);
        }
        if self.queued_steerable.iter().any(|s| !s) {
            let steerable: Vec<bool> = (0..self.queued.len())
                .map(|i| self.queued_steerable.get(i).copied().unwrap_or(true))
                .collect();
            m["queuedSteerable"] = json!(steerable);
        }
        if self.queued_from.iter().any(Option::is_some) {
            let from: Vec<Value> = (0..self.queued.len())
                .map(|i| {
                    self.queued_from
                        .get(i)
                        .cloned()
                        .flatten()
                        .unwrap_or_else(|| json!({}))
                })
                .collect();
            m["queuedFrom"] = json!(from);
        }
        if let Some(u) = &self.usage {
            m["usage"] = u.clone();
        }
        if let Some(at) = self.resets_at.filter(|_| self.outcome() == "limit") {
            m["resetsAt"] = json!(at);
        }
        if let Some(code) = self.not_started.filter(|_| self.outcome() == "not_started") {
            m["notStarted"] = json!(code);
        }
        if self.team {
            m["team"] = json!(true);
        }
        if let Some(by) = &self.started_by {
            m["startedBy"] = by.clone();
        }
        if let Some(from) = &self.handed_from {
            let mut from = from.clone();
            // The copies it took over are the hub's to remove with it, not the meta's.
            if let Some(o) = from.as_object_mut() {
                o.remove("kept");
            }
            m["handedFrom"] = from;
        }
        if let Some(to) = &self.handed_to {
            m["handedTo"] = to.clone();
        }
        m
    }

    /// Asks the hub to write the chat now: it was opened, the user wrote, a turn ended, or it
    /// was closed.
    pub fn keep(&mut self) {
        self.dirty = true;
        if let Some(saver) = &self.saver {
            saver.notify_one();
        }
    }

    /// The meta changed but nothing happened in the chat: a delta with it, `lastActivity` kept.
    fn meta_changed(&mut self) {
        self.emit(Vec::new(), true);
    }

    /// Something happened in the chat, as its user sees it: a message, an answer, a step of the
    /// agent's (an item other than a hub's notice, added or changed). A state, its settings, a
    /// name or a notice is no activity, so a hub started again and its chats waking up do not
    /// all become "now" ([`Chat::emit`] leaves `lastActivity` as it is).
    fn active(&mut self, n: usize) {
        if self.items.get(n).is_some_and(|i| i["kind"] != "notice") {
            self.last_activity = now_ms();
        }
    }

    /// Whether it is a team chat (`chat.team`; a delta with the meta, written at once).
    pub fn set_team(&mut self, on: bool) {
        if self.team != on {
            self.team = on;
            self.meta_changed();
            self.keep();
        }
    }

    /// Whether the chat that started it is closed (or deleted) now: its `startedBy` says so
    /// (a delta with the meta, written at once).
    pub fn set_starter_closed(&mut self, closed: bool) {
        let Some(by) = self.started_by.as_mut() else {
            return;
        };
        if (by.get("closed") == Some(&json!(true))) == closed {
            return;
        }
        if closed {
            by["closed"] = json!(true);
        } else if let Some(o) = by.as_object_mut() {
            o.remove("closed");
        }
        self.meta_changed();
        self.keep();
    }

    /// The chat it was handed over to (a delta with the meta).
    pub fn set_handed_to(&mut self, to: Value) {
        self.handed_to = Some(to);
        self.meta_changed();
    }

    /// The messages waiting now, how many of them at the front are held, and each one's
    /// attachments, whether `chat.steer` takes it into a running turn, and who sent it, by
    /// place (a delta with the meta when they changed; written at once: they are the user's
    /// words).
    pub fn set_queued(
        &mut self,
        queued: Vec<String>,
        held: usize,
        attachments: Vec<Vec<Value>>,
        steerable: Vec<bool>,
        from: Vec<Option<Value>>,
    ) {
        if self.queued != queued
            || self.held != held
            || self.queued_attachments != attachments
            || self.queued_steerable != steerable
            || self.queued_from != from
        {
            self.queued = queued;
            self.held = held;
            self.queued_attachments = attachments;
            self.queued_steerable = steerable;
            self.queued_from = from;
            self.meta_changed();
            self.keep();
        }
    }

    /// The context the session uses now: `{used, size, model?}`, model being the one Claude's
    /// adapter says answered (`_claude/model`), which may not be the one chosen (a fallback);
    /// a delta with the meta when it changed.
    pub fn set_usage(&mut self, used: u64, size: u64, model: Option<&str>) {
        let mut usage = json!({"used": used, "size": size});
        // The model the usage belongs to (the one that answered last), kept from the last update
        // that said it.
        let model = model
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(|m| m.chars().take(MODEL_MAX).collect::<String>())
            .or_else(|| {
                self.usage
                    .as_ref()
                    .and_then(|u| u["model"].as_str().map(String::from))
            });
        if let Some(m) = model {
            usage["model"] = json!(m);
        }
        if self.usage.as_ref() != Some(&usage) {
            self.usage = Some(usage);
            self.meta_changed();
        }
    }

    /// The agent's slash commands now (a delta with the meta when they changed).
    pub fn set_commands(&mut self, commands: Vec<Value>) {
        if self.commands != commands {
            self.commands = commands;
            self.meta_changed();
        }
    }

    /// Turns its automatic approval on or off (a delta with the meta when it changed); whether
    /// it changed.
    pub fn set_auto_approve(&mut self, on: bool) -> bool {
        if self.auto_approve == on {
            return false;
        }
        self.auto_approve = on;
        self.meta_changed();
        true
    }

    /// Whether its agent takes a message into the running turn now (a delta with the meta when
    /// it changed).
    pub fn set_can_steer(&mut self, can: bool) {
        if self.can_steer != can {
            self.can_steer = can;
            self.meta_changed();
        }
    }

    pub fn summary(&self) -> Value {
        let mut row = json!({
            "key": self.key,
            "window": "hub",
            "nickname": self.nickname,
            "tool": "claude",
            "toolName": "Claude Code",
            "account": self.account,
            "folder": self.folder,
            "state": self.state,
            "waitingPermission": self.state == "permission",
            "autoApprove": self.auto_approve,
            "sleeping": self.sleeping(),
            "starred": self.starred,
            "important": self.important,
            "options": self.options,
            "outcome": self.outcome(),
            "subagents": self.subagents,
            "lastActivity": self.last_activity,
        });
        if let Some(p) = &self.project {
            p.fields(&mut row);
        }
        if let Some(at) = self.resets_at.filter(|_| self.outcome() == "limit") {
            row["resetsAt"] = json!(at);
        }
        if let Some(code) = self.not_started.filter(|_| self.outcome() == "not_started") {
            row["notStarted"] = json!(code);
        }
        if self.team {
            row["team"] = json!(true);
        }
        // Whom its agent may write to (the app's header: "Konuşabilir: N ajan"); said only while
        // there are some, nicknames only.
        if !self.peers.is_empty() {
            let peers: Vec<Value> = self
                .peers
                .iter()
                .map(|(nick, ask)| json!({"nick": nick, "ask": ask}))
                .collect();
            row["peers"] = json!(peers);
        }
        if let Some(by) = &self.started_by {
            row["startedBy"] = by.clone();
        }
        if let Some(t) = self.title() {
            row["title"] = json!(t);
        }
        if let Some(t) = &self.agent_title {
            row["agentTitle"] = json!(t);
        }
        if let Some(p) = self.open_permission() {
            row["permission"] = p;
        }
        // How full its context is, as the chat's bar says it (the app's "Bağlam N%"); said only
        // once its agent told the hub (`usage_update`).
        if let Some(ctx) = self.context_percent() {
            row["ctx"] = json!(ctx);
        }
        row
    }

    /// How full the context is, in whole percent: `used * 100 / size`, a half rounded up, as v2
    /// has it (its `Math.round`; the counts are never negative). None while no usage was said or
    /// when its size is 0.
    pub fn context_percent(&self) -> Option<u64> {
        let u = self.usage.as_ref()?;
        let (used, size) = (
            u128::from(u["used"].as_u64()?),
            u128::from(u["size"].as_u64()?),
        );
        if size == 0 {
            return None;
        }
        // round(used * 100 / size) = floor((200 * used + size) / (2 * size)), in integers.
        u64::try_from((200 * used + size) / (2 * size)).ok()
    }

    /// The permission question the chat waits on (its latest open one): `{title, item, askedAt,
    /// detail, toolKind?, options}` (askedAt: the item's time, ms), the title at most [`TITLE_MAX`] characters and the detail at most
    /// [`DETAIL_MAX`], so that a queue of them (the app's Bekleyenler) answers it from the row.
    /// Looked for only while the chat asks.
    fn open_permission(&self) -> Option<Value> {
        if self.state != "permission" {
            return None;
        }
        let p = self
            .items
            .iter()
            .rev()
            .find(|i| i["kind"] == "permission" && i["state"] == "open")?;
        let title: String = p["title"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(TITLE_MAX)
            .collect();
        let detail: String = p["detail"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(DETAIL_MAX)
            .collect();
        let options: Vec<Value> = p["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| json!({"id": o["id"], "name": o["name"], "kind": o["kind"]}))
            .collect();
        let mut row = json!({"title": title, "item": p["id"], "askedAt": p["time"],
            "detail": detail, "options": options});
        if let Some(k) = p["toolKind"].as_str() {
            row["toolKind"] = json!(k);
        }
        // A card of the hub's own (`reach_ask`, `more_items`): its code and args, so a list of
        // the questions says it in the user's words as the chat's card does.
        if let Some(code) = p["code"].as_str() {
            row["code"] = json!(code);
            if p["args"].is_object() {
                row["args"] = p["args"].clone();
            }
        }
        Some(row)
    }

    /// The chat's title: the first line of its first user message, at most [`TITLE_MAX`]
    /// characters ("…" when cut); none before a message. A chat handed over from another has
    /// that one's title (its first message is the handover).
    pub fn title(&self) -> Option<String> {
        if let Some(t) = self.handed_from.as_ref().and_then(|f| f["title"].as_str()) {
            return Some(t.to_string());
        }
        let first = self.items.iter().find(|i| i["kind"] == "user")?;
        let line = first["text"]
            .as_str()?
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())?;
        if line.chars().count() <= TITLE_MAX {
            return Some(line.to_string());
        }
        let cut: String = line.chars().take(TITLE_MAX - 1).collect();
        Some(format!("{}…", cut.trim_end()))
    }

    /// Whether `s` is in any of its items or waiting messages (a text, an attachment's path):
    /// a kept image another chat still names stays when a chat is deleted.
    pub fn mentions(&self, s: &str) -> bool {
        fn walk(v: &Value, s: &str) -> bool {
            match v {
                Value::String(t) => t.contains(s),
                Value::Array(a) => a.iter().any(|v| walk(v, s)),
                Value::Object(o) => o.values().any(|v| walk(v, s)),
                _ => false,
            }
        }
        self.items.iter().any(|v| walk(v, s))
            || self.queued.iter().any(|t| t.contains(s))
            || self.queued_attachments.iter().flatten().any(|v| walk(v, s))
    }

    /// The attachments the hub copied into the chat's folder for it ([`crate::attach`], `kept`):
    /// its user items' and waiting messages', and those of the chat it was handed over from (its
    /// transcript names them; they go with it, [`crate::attach::left_over`]).
    pub fn kept_copies(&self) -> Vec<Value> {
        self.items
            .iter()
            .filter_map(|i| i["attachments"].as_array())
            .flatten()
            .chain(self.queued_attachments.iter().flatten())
            .chain(
                self.handed_from
                    .as_ref()
                    .and_then(|f| f["kept"].as_array())
                    .into_iter()
                    .flatten(),
            )
            .filter(|a| a["kept"] == true)
            .cloned()
            .collect()
    }

    /// The chat so far as text for another agent (v2's `transcriptOf`): what the user asked
    /// (with the place of each attachment, so the agent can open it) and what the agent
    /// answered (each at most 2000 characters), then the files it changed. A long one keeps its
    /// first 3000 characters and its last part, [`HANDOVER_MAX`] in all.
    pub fn transcript(&self) -> String {
        let cut = |s: &str| s.chars().take(2000).collect::<String>();
        let mut lines = Vec::new();
        let mut files: Vec<String> = Vec::new();
        for i in &self.items {
            let text = i["text"].as_str().unwrap_or("");
            match i["kind"].as_str() {
                Some("user") if i.get("label").is_none() => {
                    let mut line = format!("USER: {}", cut(text));
                    for a in i["attachments"].as_array().into_iter().flatten() {
                        if let Some(p) = a["path"].as_str() {
                            let kind = a["kind"].as_str().unwrap_or("file");
                            line.push_str(&format!("\n[attached {kind}: {p}]"));
                        }
                    }
                    lines.push(line)
                }
                Some("agent") => lines.push(format!("AGENT: {}", cut(text))),
                Some("tool") if i["toolKind"] == "edit" && i["status"] != "failed" => {
                    for d in i["diffs"].as_array().into_iter().flatten() {
                        if let Some(p) = d["path"].as_str()
                            && !files.iter().any(|f| f == p)
                        {
                            files.push(p.to_string());
                        }
                    }
                }
                _ => {}
            }
        }
        let mut text = lines.join("\n\n");
        let n = text.chars().count();
        if n > HANDOVER_MAX {
            let head: String = text.chars().take(3000).collect();
            let tail: String = text.chars().skip(n - (HANDOVER_MAX - 3000)).collect();
            text = format!("{head}\n\n[…]\n\n{tail}");
        }
        if !files.is_empty() {
            text.push_str("\n\nFILES CHANGED:");
            for f in files {
                text.push_str(&format!("\n- {f}"));
            }
        }
        text
    }

    /// Its first user message, whole (trimmed), at most [`FIRST_MAX`] characters ("…" when
    /// cut); none before a message. The history card shows it.
    pub fn first_message(&self) -> Option<String> {
        let first = self.items.iter().find(|i| i["kind"] == "user")?;
        let text = first["text"].as_str()?.trim();
        if text.is_empty() {
            return None;
        }
        if text.chars().count() <= FIRST_MAX {
            return Some(text.to_string());
        }
        let cut: String = text.chars().take(FIRST_MAX - 1).collect();
        Some(format!("{}…", cut.trim_end()))
    }

    /// Where its work stands, in v2's words (`chatoutcome.js` `outcomeOf`): working and waiting
    /// while a turn runs (waiting: for a permission answer), not_started when its agent failed to
    /// start; a failed chat is interrupted when its agent died in a turn (the hub then set its
    /// stop so), else error ("Hata": its last turn had finished, or none ran, so there is nothing
    /// to go on with); done after an answer, ready before one.
    pub fn outcome(&self) -> &'static str {
        match (self.state.as_str(), self.stop) {
            ("running" | "starting", _) => "working",
            ("permission", _) => "waiting",
            ("failed", _) if self.not_started.is_some() => "not_started",
            (_, Some("limit")) => "limit",
            ("failed", Some("interrupted")) => "interrupted",
            ("failed", _) => "error",
            (_, Some(stop)) => stop,
            _ if self.items.iter().any(|i| i["kind"] == "agent") => "done",
            _ => "ready",
        }
    }

    /// How its last turn ended (see [`Chat::stop`]).
    pub fn set_stop(&mut self, stop: &'static str, resets_at: Option<i64>) {
        self.stop = Some(stop);
        self.resets_at = resets_at.filter(|_| stop == "limit");
    }

    /// The agent's answer in the last turn (its text after the last user item).
    pub fn last_reply(&self) -> String {
        let from = self
            .items
            .iter()
            .rposition(|i| i["kind"] == "user")
            .map_or(0, |k| k + 1);
        self.items[from..]
            .iter()
            .filter(|i| i["kind"] == "agent")
            .filter_map(|i| i["text"].as_str())
            .collect()
    }

    /// The agent's own words in its last turn, as v2's session gives them at a turn's end: its
    /// text items since the turn's user item (never a user's message, a tool's output or a
    /// notice), joined by a blank line and trimmed; with the id of the last of them (empty when
    /// it said nothing). A message that joined the turn is not its start, as in v2 (its
    /// `items.slice(start)`), and the words it cut are one text again, with nothing between
    /// ([`Chat::interject`]): an `ITEM:` line stays whole.
    pub fn turn_reply(&self) -> (String, String) {
        let from = self
            .items
            .iter()
            .enumerate()
            .rposition(|(n, i)| i["kind"] == "user" && !self.joined.contains(&n))
            .map_or(0, |k| k + 1);
        let mut reply = String::new();
        let mut last = None;
        for (n, i) in self.items.iter().enumerate().skip(from) {
            if i["kind"] != "agent" {
                continue;
            }
            if last.is_some() && !self.goes_on.contains(&n) {
                reply.push_str("\n\n");
            }
            reply.push_str(i["text"].as_str().unwrap_or_default());
            last = Some(i["id"].as_str().unwrap_or_default());
        }
        (
            last.unwrap_or_default().to_string(),
            crate::projects::frontmatter::js_trim(&reply).to_string(),
        )
    }

    /// The last `tail` items as a page (`ChatPage`).
    pub fn page(&self, tail: usize, sub: Option<&str>, reset: bool) -> Value {
        let total = self.items.len();
        self.range(total.saturating_sub(tail), total, sub, reset)
    }

    /// Items `lo..hi` as a page (`ChatPage`); `nextBefore` when items come before `lo`.
    pub fn range(&self, lo: usize, hi: usize, sub: Option<&str>, reset: bool) -> Value {
        let total = self.items.len();
        let hi = hi.min(total);
        let lo = lo.min(hi);
        let mut p = json!({
            "chat": self.key,
            "epoch": self.epoch,
            "seq": self.seq,
            "total": total,
            "first": if lo == hi { total } else { lo },
            "items": self.items[lo..hi].to_vec(),
            "meta": self.meta(),
            "form": "light",
        });
        if lo > 0 && lo < hi {
            p["nextBefore"] = json!(lo);
        }
        if let Some(s) = sub {
            p["sub"] = json!(s);
        }
        if reset {
            p["reset"] = json!(true);
        }
        p
    }

    /// `chat.page`: the `limit` items before `before`, from `after + 1`, or around `around`;
    /// with none of them, the last `limit`.
    pub fn page_at(
        &self,
        before: Option<u64>,
        after: Option<u64>,
        around: Option<u64>,
        limit: usize,
    ) -> Value {
        let total = self.items.len();
        let (lo, hi) = match (before, after, around) {
            (Some(b), _, _) => {
                let b = (b as usize).min(total);
                (b.saturating_sub(limit), b)
            }
            (None, Some(a), _) => {
                let lo = (a as usize).saturating_add(1);
                (lo, lo.saturating_add(limit))
            }
            (None, None, Some(c)) => {
                let lo = (c as usize).saturating_sub(limit / 2);
                (lo, lo.saturating_add(limit))
            }
            (None, None, None) => (total.saturating_sub(limit), total),
        };
        self.range(lo, hi, None, false)
    }

    /// The deltas after `seq`, when the ring still has all of them.
    pub fn since(&self, epoch: u64, seq: u64) -> Option<Vec<(u64, Map<String, Value>)>> {
        if epoch != self.epoch || seq > self.seq {
            return None;
        }
        let first_kept = self.ring.front().map_or(self.seq + 1, |(n, _)| *n);
        if seq + 1 < first_kept {
            return None;
        }
        Some(
            self.ring
                .iter()
                .filter(|(n, _)| *n > seq)
                .cloned()
                .collect(),
        )
    }

    /// Raises `seq`, keeps the delta in the ring and sends it to the subscribers; how many got it.
    fn emit(&mut self, ops: Vec<Value>, with_meta: bool) -> usize {
        self.seq += 1;
        self.dirty = true;
        let mut d = Map::new();
        d.insert("chat".into(), json!(self.key));
        d.insert("epoch".into(), json!(self.epoch));
        d.insert("total".into(), json!(self.items.len()));
        d.insert("ops".into(), Value::Array(ops));
        if with_meta {
            d.insert("meta".into(), self.meta());
        }
        self.ring.push_back((self.seq, d.clone()));
        while self.ring.len() > RING {
            self.ring.pop_front();
        }
        let seq = self.seq;
        self.subs.retain(|s| {
            !s.conn.is_closed() && s.conn.send_in(Lane::Chat, &delta(&s.id, seq, &d)).is_ok()
        });
        self.subs.len()
    }

    /// `test.emit`'s delta: a text op on item 0 adding `"<text> <seq>"` (the items are left as
    /// they are); the new `seq` and how many subscribers got it.
    pub fn test_text(&mut self, text: &str) -> (u64, usize) {
        let add = format!("{text} {}", self.seq + 1);
        self.last_activity = now_ms();
        let live = self.emit(
            vec![json!({"op": "text", "n": 0, "field": "text", "at": 0, "add": add})],
            false,
        );
        (self.seq, live)
    }

    /// Adds an item (`kind`, `text`); its `n`.
    pub fn add(&mut self, kind: &str, text: &str) -> usize {
        self.add_with(kind, text, &[])
    }

    /// [`Chat::add`] with the message's attachments (a user item's, [`crate::attach`]).
    pub fn add_with(&mut self, kind: &str, text: &str, attachments: &[Value]) -> usize {
        let n = self.items.len();
        let mut item = json!({
            "kind": kind,
            "id": new_id(),
            "n": n,
            "rev": 0,
            "time": now_ms(),
            "text": text,
        });
        if !attachments.is_empty() {
            item["attachments"] = json!(attachments);
        }
        self.items.push(item.clone());
        self.active(n);
        self.emit(vec![json!({"op": "upsert", "item": item})], false);
        if kind == "user" {
            self.keep();
        }
        n
    }

    /// Adds a notice of the hub's ([`Notice`]): `kind` notice, its text, code and args.
    pub fn notice(&mut self, n: &Notice) -> usize {
        let mut f = Map::new();
        f.insert("kind".into(), json!("notice"));
        f.insert("text".into(), json!(n.text));
        f.insert("code".into(), json!(n.code));
        f.insert("args".into(), n.args.clone());
        self.add_item(f).0
    }

    /// MCP servers that did not start, or wait for a sign-in (`auth`), in the chat's one MCP
    /// line (v2's `mcp` item, `{failed, auth}` of `{name}`): a server is listed once. Only the
    /// names are kept, not the agent's words on why: those may carry a path ("spawn /Users/…").
    pub fn mcp_line(&mut self, names: &[String], auth: bool) {
        let n = match self.items.iter().rposition(|i| i["kind"] == "mcp") {
            Some(n) => n,
            None => {
                let mut f = Map::new();
                f.insert("kind".into(), json!("mcp"));
                f.insert("failed".into(), json!([]));
                f.insert("auth".into(), json!([]));
                self.add_item(f).0
            }
        };
        let list = if auth { "auth" } else { "failed" };
        let listed = |i: &Value, name: &str| {
            i[list]
                .as_array()
                .is_some_and(|l| l.iter().any(|x| x["name"] == name))
        };
        let new: Vec<&String> = names
            .iter()
            .filter(|x| !listed(&self.items[n], x))
            .collect();
        if new.is_empty() {
            return;
        }
        let new: Vec<Value> = new.into_iter().map(|x| json!({"name": x})).collect();
        self.update_item(n, |i| {
            if let Some(Value::Array(l)) = i.get_mut(list) {
                l.extend(new);
            }
        });
    }

    /// The addresses of its sign-in pages ([`Chat::sign_ins`]), to mask where they show.
    pub fn sign_in_urls(&self) -> Vec<String> {
        self.sign_ins.iter().map(|s| s.url.clone()).collect()
    }

    /// A sign-in card for `server`'s page at `url`, once for what gave it (`by`: Claude Code's
    /// stand-in tool, `("toolId", its call)`, or ACP's URL elicitation, `("elicitationId", the
    /// agent's id)`, with `asked`, our id of the request): the card says the page's host only,
    /// the address stays in [`Chat::sign_ins`]. False when no card was made (one is there
    /// already, or the address has no host).
    pub fn sign_in_card(
        &mut self,
        server: &str,
        url: &str,
        by: (&str, &str),
        asked: Option<u64>,
    ) -> bool {
        let given = self
            .items
            .iter()
            .any(|i| i["kind"] == "signin" && i[by.0] == by.1);
        let Some(host) = crate::mcp_signin::host_of(url).filter(|_| !given) else {
            return false;
        };
        let mut card = crate::mcp_signin::card(server, &host);
        card.insert(by.0.into(), json!(by.1));
        let (_, id) = self.add_item(card);
        self.sign_ins.push(SignIn {
            card: id,
            url: url.to_string(),
            asked,
        });
        true
    }

    /// The agent says the page it asked for with `elicitation_id` is done with: its card that
    /// asked or waited says the sign-in went through.
    pub fn sign_in_finished(&mut self, elicitation_id: &str) {
        let Some(n) = self.items.iter().position(|i| {
            i["kind"] == "signin"
                && !elicitation_id.is_empty()
                && i["elicitationId"] == elicitation_id
                && matches!(i["state"].as_str(), Some("ask" | "waiting"))
        }) else {
            return;
        };
        self.update_item(n, |i| {
            i.insert("state".into(), json!("done"));
        });
    }

    /// The user's answer on sign-in card `item` (`chat.signin`): "Giriş yap" (`accept`) makes it
    /// wait for the sign-in and gives its page's address, once; "Geç" skips it. One whose
    /// address is gone is expired. With our id of the agent's request when it asked for it
    /// (to answer it so). `None` when there is no such card; `Err` with its state when it was
    /// answered already.
    pub fn sign_in_answer(&mut self, item: &str, accept: bool) -> Option<Result<Answered, String>> {
        let n = self
            .items
            .iter()
            .position(|i| i["kind"] == "signin" && i["id"] == item)?;
        let state = self.items[n]["state"].as_str().unwrap_or("").to_string();
        if state != "ask" {
            return Some(Err(state));
        }
        let given = self.sign_ins.iter().find(|s| s.card == item).cloned();
        let asked = given.as_ref().and_then(|s| s.asked);
        let url = given.map(|s| s.url).filter(|_| accept);
        let state = match (accept, &url) {
            (_, Some(_)) => "waiting",
            (false, None) => "skipped",
            (true, None) => "expired",
        };
        self.update_item(n, |i| {
            i.insert("state".into(), json!(state));
        });
        Some(Ok(Answered {
            state: state.to_string(),
            url,
            asked,
        }))
    }

    /// The agent that gave its sign-in pages ended (its listener for their answers with it):
    /// each card that asked or waited is expired, and the addresses are gone.
    pub fn sign_ins_expired(&mut self) {
        self.sign_ins.clear();
        let open: Vec<usize> = (0..self.items.len())
            .filter(|&n| {
                self.items[n]["kind"] == "signin"
                    && matches!(self.items[n]["state"].as_str(), Some("ask" | "waiting"))
            })
            .collect();
        for n in open {
            self.update_item(n, |i| {
                i.insert("state".into(), json!("expired"));
            });
        }
    }

    /// A tool of an MCP server was used (`name`, `mcp__<server>__<tool>`): its sign-in card that
    /// waited for the page says it went through (v2's `signInFromTool`).
    pub fn sign_in_used(&mut self, name: &str) {
        let waiting: Vec<usize> = (0..self.items.len())
            .filter(|&n| {
                let i = &self.items[n];
                i["kind"] == "signin"
                    && i["state"] == "waiting"
                    && i["prefix"].as_str().is_some_and(|p| name.starts_with(p))
            })
            .collect();
        for n in waiting {
            self.update_item(n, |i| {
                i.insert("state".into(), json!("done"));
            });
        }
    }

    /// [`Chat::stream`], but in a chat that has a sign-in page, the agent's words that may be
    /// its address (from `https://` until a space, a line's end or the turn's end) are held
    /// back until they are whole and then go masked: no piece of the address goes anywhere.
    pub fn stream_masked(&mut self, kind: &str, text: &str) {
        let held = if kind == "agent" {
            &mut self.held_agent
        } else {
            &mut self.held_thought
        };
        if self.sign_ins.is_empty() && held.is_empty() {
            self.stream(kind, text);
            return;
        }
        let mut all = std::mem::take(held);
        all.push_str(text);
        let keep = all.split_off(crate::mcp_signin::open_from(&all));
        if kind == "agent" {
            self.held_agent = keep;
        } else {
            self.held_thought = keep;
        }
        let go = self.hidden(all);
        if !go.is_empty() {
            self.stream(kind, &go);
        }
    }

    /// What [`Chat::stream_masked`] held back goes now, masked (the turn ended, or an item came
    /// between).
    pub fn flush_held(&mut self) {
        for kind in ["thought", "agent"] {
            let held = std::mem::take(if kind == "agent" {
                &mut self.held_agent
            } else {
                &mut self.held_thought
            });
            if !held.is_empty() {
                let go = self.hidden(held);
                self.stream(kind, &go);
            }
        }
    }

    /// `text` with the chat's sign-in addresses masked ([`crate::mcp_signin::hide`]).
    pub fn hidden(&self, text: String) -> String {
        if self.sign_ins.is_empty() {
            return text;
        }
        crate::mcp_signin::hide(&text, &self.sign_in_urls()).unwrap_or(text)
    }

    /// Item `n`'s `text` with the chat's sign-in addresses masked, sent again whole, when one is
    /// in it ([`crate::mcp_signin::hide`]): the agent may say the address in its own words.
    pub fn hide_sign_ins(&mut self, n: usize) {
        if self.sign_ins.is_empty() {
            return;
        }
        let urls = self.sign_in_urls();
        let Some(hidden) = self
            .items
            .get(n)
            .and_then(|i| i["text"].as_str())
            .and_then(|t| crate::mcp_signin::hide(t, &urls))
        else {
            return;
        };
        self.update_item(n, |i| {
            i.insert("text".into(), json!(hidden));
        });
    }

    /// A notice of why the chat's agent did not start. A step of its set-up (`setup_needed`,
    /// `sign_in_needed`) said just before, the same but for whether a message waits and for the
    /// agent's own words (`error`, when it was the agent that refused), is said again in place,
    /// not twice; the earlier steps' notices are done with ([`Chat::steps_done`]).
    pub fn start_notice(&mut self, n: &Notice) {
        let step = |code: &str| matches!(code, "setup_needed" | "sign_in_needed");
        if step(n.code)
            && let Some(Value::Object(last)) = self.items.last()
            && last.get("kind") == Some(&json!("notice"))
            && last.get("code") == Some(&json!(n.code))
            && !last.contains_key("resolved")
        {
            let but_queued = |a: &Value| {
                let mut a = a.clone();
                if let Some(o) = a.as_object_mut() {
                    o.remove("queued");
                    o.remove("error");
                }
                a
            };
            if last.get("args").map(but_queued) == Some(but_queued(&n.args)) {
                let at = self.items.len() - 1;
                self.update_item(at, |item| {
                    item.insert("text".into(), json!(n.text));
                    item.insert("args".into(), n.args.clone());
                });
                return;
            }
        }
        if step(n.code) {
            self.steps_done();
        }
        self.notice(n);
    }

    /// The set-up steps' notices said so far (`setup_needed`, `sign_in_needed`) are done with:
    /// each gets `resolved: true`, so the window can fold it away; a later step, or the agent
    /// starting, says what holds now.
    pub fn steps_done(&mut self) {
        let open: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                i["kind"] == "notice"
                    && matches!(i["code"].as_str(), Some("setup_needed" | "sign_in_needed"))
                    && i.get("resolved").is_none()
            })
            .map(|(n, _)| n)
            .collect();
        for n in open {
            self.update_item(n, |item| {
                item.insert("resolved".into(), json!(true));
            });
        }
    }

    /// The chat could not be written to its file (`error`, the system's words: no content): said
    /// once (`not_saved`), until it is written again ([`Chat::saved_again`]). Meanwhile it is
    /// kept as it is while the hub runs, and each change tries again.
    pub fn not_saved(&mut self, error: &str) {
        if self.open_not_saved().is_some() {
            return;
        }
        self.notice(&Notice::new(
            "not_saved",
            json!({"error": error}),
            format!(
                "This chat could not be saved ({error}). It is kept while the hub runs and \
                 saved once its data folder can be written again."
            ),
        ));
    }

    /// Whether the chat is said not to be saved ([`Chat::not_saved`]) and that holds still.
    pub fn save_failing(&self) -> bool {
        self.open_not_saved().is_some()
    }

    /// The chat was written again: its `not_saved` notice gets `resolved: true`.
    pub fn saved_again(&mut self) {
        if let Some(n) = self.open_not_saved() {
            self.update_item(n, |item| {
                item.insert("resolved".into(), json!(true));
            });
        }
    }

    fn open_not_saved(&self) -> Option<usize> {
        self.items.iter().rposition(|i| {
            i["kind"] == "notice" && i["code"] == "not_saved" && i.get("resolved").is_none()
        })
    }

    /// Adds an item made of `fields` (its `kind` and the rest; `id`, `n`, `rev` and `time` are
    /// set here); its `n` and `id`.
    pub fn add_item(&mut self, fields: Map<String, Value>) -> (usize, String) {
        let n = self.items.len();
        let id = new_id();
        let mut item = Map::new();
        item.insert(
            "kind".into(),
            fields.get("kind").cloned().unwrap_or(json!("notice")),
        );
        item.insert("id".into(), json!(id));
        item.insert("n".into(), json!(n));
        item.insert("rev".into(), json!(0));
        item.insert("time".into(), json!(now_ms()));
        for (k, v) in fields {
            item.entry(k).or_insert(v);
        }
        let item = Value::Object(item);
        self.items.push(item.clone());
        self.active(n);
        self.emit(vec![json!({"op": "upsert", "item": item})], false);
        (n, id)
    }

    /// A turn failed for want of balance or credit (v2's `balanceFailed`): a `balance` card
    /// with the agent's own words (`reason`, cut to 300 characters), the message to send again
    /// (`retry`: the last one the user wrote) and, when `free` is given, the free model the
    /// agent offers ("Continue on a free model"); the page offers another account too. Its `n`.
    pub fn balance_card(&mut self, reason: &str, free: Option<Value>) -> usize {
        let reason: String = reason.split_whitespace().collect::<Vec<_>>().join(" ");
        let reason = match reason.char_indices().nth(299) {
            Some((at, _)) => format!("{}…", &reason[..at]),
            None => reason,
        };
        let retry = self
            .items
            .iter()
            .rfind(|i| i["kind"] == "user")
            .and_then(|i| i["text"].as_str())
            .unwrap_or("")
            .to_string();
        let mut f = Map::new();
        f.insert("kind".into(), json!("balance"));
        f.insert("state".into(), json!("ask"));
        f.insert("reason".into(), json!(reason));
        f.insert("retry".into(), json!(retry));
        if let Some(mut free) = free {
            if let Some(o) = free.as_object_mut() {
                o.remove("current");
            }
            f.insert("free".into(), free);
        }
        self.add_item(f).0
    }

    /// The chat went to another account: a balance card still asking is answered so ("other").
    pub fn balance_handed_over(&mut self) {
        let asking: Vec<usize> = (0..self.items.len())
            .filter(|&n| self.items[n]["kind"] == "balance" && self.items[n]["state"] == "ask")
            .collect();
        for n in asking {
            self.update_item(n, |i| {
                i.insert("state".into(), json!("other"));
            });
        }
    }

    /// Changes item `n` with `f` (its `rev` goes up) and sends it again whole.
    pub fn update_item(&mut self, n: usize, f: impl FnOnce(&mut Map<String, Value>)) {
        let Some(Value::Object(item)) = self.items.get_mut(n) else {
            return;
        };
        f(item);
        let rev = item.get("rev").and_then(Value::as_u64).unwrap_or(0) + 1;
        item.insert("rev".into(), json!(rev));
        let item = Value::Object(item.clone());
        self.active(n);
        self.emit(vec![json!({"op": "upsert", "item": item})], false);
    }

    /// Appends text to item `n`'s `text`.
    pub fn append(&mut self, n: usize, add: &str) {
        if add.is_empty() {
            return;
        }
        let Some(item) = self.items.get_mut(n) else {
            return;
        };
        let old = item["text"].as_str().unwrap_or("").to_string();
        let at = utf16_len(&old);
        item["text"] = json!(old + add);
        item["rev"] = json!(item["rev"].as_u64().unwrap_or(0) + 1);
        self.active(n);
        self.emit(
            vec![json!({"op": "text", "n": n, "field": "text", "at": at, "add": add})],
            false,
        );
    }

    /// Agent or thought text as it streams: into the open item of that kind, or a new one.
    pub fn stream(&mut self, kind: &str, text: &str) {
        let slot = if kind == "agent" {
            self.open_agent
        } else {
            self.open_thought
        };
        match slot {
            Some(n) => self.append(n, text),
            None => {
                let n = self.add(kind, text);
                if kind == "agent" {
                    if std::mem::take(&mut self.agent_cut) {
                        self.goes_on.insert(n);
                    }
                    self.open_agent = Some(n);
                    self.open_thought = None;
                } else {
                    self.open_thought = Some(n);
                }
            }
        }
    }

    /// Ends the items being written (a turn or a tool call came between).
    pub fn close_open(&mut self) {
        self.flush_held();
        self.open_agent = None;
        self.open_thought = None;
        self.agent_cut = false;
    }

    /// A user item joins the running turn (a steered message): the items being written end
    /// before it, and the agent's words that go on after it are one text with those before
    /// ([`Chat::turn_reply`]): the hub cut them, not the agent. Where its items begin, for
    /// [`Chat::joined_since`] once they are added.
    pub fn interject(&mut self) -> usize {
        let cut = self.open_agent.is_some();
        self.close_open();
        self.agent_cut = cut;
        self.items.len()
    }

    /// The items from `from` on are a message that joined the running turn: not its start.
    pub fn joined_since(&mut self, from: usize) {
        self.joined.extend(from..self.items.len());
    }

    /// Its agent's settings now: a delta with the meta when they changed (no activity).
    pub fn set_options(&mut self, options: Vec<Value>) {
        if self.options == options {
            return;
        }
        if !options.is_empty() {
            self.seen_options = options.clone();
        }
        self.options = options;
        self.emit(Vec::new(), true);
    }

    /// Another nickname: a delta with the meta (a name is no activity, so `lastActivity` stays).
    /// The title its agent gave it now (cut to [`TITLE_MAX`] characters; an empty one is none):
    /// a delta with the meta when it changed. Its name stays as it is.
    pub fn set_agent_title(&mut self, title: &str) {
        let t: String = title.trim().chars().take(TITLE_MAX).collect();
        let t = (!t.is_empty()).then_some(t);
        if self.agent_title != t {
            self.agent_title = t;
            self.meta_changed();
        }
    }

    pub fn rename(&mut self, nickname: &str) {
        if self.nickname == nickname {
            return;
        }
        self.nickname = nickname.into();
        self.emit(Vec::new(), true);
    }

    /// Failed while its agent was starting, for the reason `code` (the notice's that says it).
    pub fn fail_start(&mut self, code: &'static str) {
        self.not_started = Some(code);
        self.set_state("failed");
    }

    pub fn set_state(&mut self, state: &str) {
        // A card asking the user stays in sight once a turn ends.
        let state = if state == "idle" && self.asking > 0 {
            "permission"
        } else {
            state
        };
        if state != "failed" {
            self.not_started = None;
        }
        if self.state != state {
            let was_at_work = self.at_work();
            self.state = state.into();
            // An agent that starts for a chat that slept wakes it; any next state ends that.
            self.waking = state == "starting" && self.asleep;
            self.asleep = false;
            self.emit(Vec::new(), true);
            // A turn that starts is written too: a hub that dies during it says it was cut short.
            if was_at_work != self.at_work() {
                self.keep();
            }
            if was_at_work && !self.at_work() {
                self.project = crate::places::Project::of(&self.folder);
            }
        }
    }
}

pub fn delta(sub: &str, seq: u64, fields: &Map<String, Value>) -> Msg {
    Msg::Event(Event {
        event: "chat.delta".into(),
        sub: Some(sub.to_string()),
        seq: Some(seq),
        data: fields.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use faustian_proto::generated::types::{ChatDelta, ChatPage};

    fn chat() -> Chat {
        Chat::new(
            "hub:1".into(),
            "Chat 1".into(),
            "claude".into(),
            "/tmp".into(),
            7,
        )
    }

    /// A chat's settings are kept, its model first, and saved, but for a mode that acts without
    /// asking: that one does not outlive the hub.
    #[test]
    fn a_chats_settings_are_saved_but_not_a_mode_that_acts_without_asking() {
        let mut c = chat();
        let row = |id: &str, category: &str, current: &str, values: &[&str]| {
            let choices: Vec<Value> = values
                .iter()
                .map(|v| json!({"value": v, "name": v}))
                .collect();
            json!({"id": id, "name": id, "category": category, "type": "select",
                "currentValue": current, "options": choices})
        };
        c.set_options(crate::options::parse(&json!([
            row(
                "mode",
                "mode",
                "bypassPermissions",
                &["default", "bypassPermissions"]
            ),
            row("model", "model", "opus", &["default", "opus"]),
        ])));
        c.keep_settings();
        let kept: Vec<(&str, &str, bool)> = c
            .kept_settings
            .iter()
            .map(|k| (k.id.as_str(), k.value.as_str(), k.automatic))
            .collect();
        assert_eq!(
            kept,
            [
                ("model", "opus", false),
                ("mode", "bypassPermissions", true)
            ]
        );
        let saved = c.to_saved(None);
        assert_eq!(saved.settings, [("model".to_string(), "opus".to_string())]);
        let back = Chat::from_saved(saved, 8);
        assert_eq!(
            back.kept_settings,
            [Kept {
                id: "model".into(),
                value: "opus".into(),
                automatic: false
            }]
        );
    }

    /// The chat list's order and "now": a message, an answer, a step or a change of one is
    /// activity; a state (an agent waking, starting, idle again), settings, a name or a hub's
    /// notice is not.
    #[test]
    fn only_what_happens_in_the_chat_is_activity() {
        let mut c = chat();
        let quiet = |c: &mut Chat| c.last_activity = 5;
        quiet(&mut c);
        c.set_state("starting");
        c.set_state("idle");
        c.set_options(vec![json!({"id": "model"})]);
        c.rename("Docs");
        c.set_usage(10, 100, None);
        c.notice(&Notice::new("adapter_version", json!({}), "x"));
        let n = c.items.len() - 1;
        c.update_item(n, |i| {
            i.insert("resolved".into(), json!(true));
        });
        assert_eq!(c.last_activity, 5, "none of it is activity");

        for act in [
            (|c: &mut Chat| {
                c.add("user", "hi");
            }) as fn(&mut Chat),
            |c| c.stream("agent", "yes"),
            |c| c.stream("agent", " and more"),
            |c| {
                let n = c
                    .add_item(
                        serde_json::from_value(json!({"kind": "tool", "title": "ls"})).unwrap(),
                    )
                    .0;
                c.update_item(n, |i| {
                    i.insert("status".into(), json!("completed"));
                });
            },
        ] {
            quiet(&mut c);
            act(&mut c);
            assert!(c.last_activity > 5, "activity");
        }
    }

    #[test]
    fn the_usage_says_the_model_that_answered() {
        let mut c = chat();
        c.set_usage(10, 100, None);
        assert_eq!(c.meta()["usage"], json!({"used": 10, "size": 100}));
        c.set_usage(20, 100, Some(" claude-sonnet-5-5 "));
        assert_eq!(
            c.meta()["usage"],
            json!({"used": 20, "size": 100, "model": "claude-sonnet-5-5"})
        );
        let seq = c.seq;
        c.set_usage(20, 100, None);
        assert_eq!(c.seq, seq, "kept when an update does not say it: no delta");
        c.set_usage(30, 100, Some(&"m".repeat(300)));
        assert_eq!(
            c.meta()["usage"]["model"].as_str().unwrap().len(),
            MODEL_MAX
        );
    }

    /// The list row's `ctx`, the percent the chat's bar says. The cases are v2's: its shell
    /// summary gives `ctx: ss.usage && ss.usage.size ? Math.round((ss.usage.used * 100) /
    /// ss.usage.size) : null` (v2 `extension.js` `shellSummary`, line 2715, at 824d0c7).
    #[test]
    fn the_list_row_says_how_full_the_context_is_as_v2_rounds_it() {
        let ctx = |used: u64, size: u64| {
            let mut c = chat();
            c.set_usage(used, size, None);
            c.summary().get("ctx").cloned()
        };
        assert_eq!(ctx(1000, 200_000), Some(json!(1)), "0.5 → 1");
        assert_eq!(ctx(25, 200), Some(json!(13)), "12.5 → 13");
        assert_eq!(ctx(52_000, 200_000), Some(json!(26)));
        assert_eq!(ctx(24, 200), Some(json!(12)), "12 stays");
        assert_eq!(ctx(1, 3), Some(json!(33)), "33.3 → 33");
        assert_eq!(ctx(2, 3), Some(json!(67)), "66.7 → 67");
        assert_eq!(
            ctx(250_000, 200_000),
            Some(json!(125)),
            "past its size, as v2 says it"
        );
        assert_eq!(ctx(u64::MAX, u64::MAX), Some(json!(100)), "no overflow");
        assert_eq!(ctx(10, 0), None, "size 0: no field");
        assert!(
            chat().summary().get("ctx").is_none(),
            "no usage said: no field"
        );
    }

    #[test]
    fn the_agents_title_is_said_beside_the_name() {
        let mut c = chat();
        let name = c.nickname.clone();
        assert!(c.summary().get("agentTitle").is_none() && c.meta().get("agentTitle").is_none());
        let seq = c.seq;
        c.set_agent_title("  Fix the login page ");
        assert_eq!(
            (&c.summary()["agentTitle"], &c.meta()["agentTitle"]),
            (&json!("Fix the login page"), &json!("Fix the login page"))
        );
        assert_eq!(c.nickname, name, "the name stays");
        assert_eq!(c.seq, seq + 1, "a delta with the meta");
        c.set_agent_title("Fix the login page");
        assert_eq!(c.seq, seq + 1, "the same again is no delta");
        c.set_agent_title(&"x".repeat(300));
        assert_eq!(c.agent_title.as_ref().unwrap().len(), TITLE_MAX);
        c.set_agent_title("  ");
        assert_eq!(c.agent_title, None, "an empty one is none");
        c.set_agent_title("Again");
        let back = Chat::from_saved(c.to_saved(None), 1);
        assert_eq!(back.agent_title.as_deref(), Some("Again"), "saved");
    }

    #[test]
    fn an_adapters_notice_is_said_with_its_own_words() {
        let n = Notice::from_agent(&json!({"sessionUpdate": "notice", "severity": "warning",
            "title": "Model fallback", "description": "Opus is busy, so Sonnet answers."}))
        .unwrap();
        assert_eq!(n.code, "agent_notice");
        assert_eq!(
            n.args,
            json!({"severity": "warning", "title": "Model fallback",
                "description": "Opus is busy, so Sonnet answers."})
        );
        assert_eq!(n.text, "Model fallback: Opus is busy, so Sonnet answers.");
        let bare =
            Notice::from_agent(&json!({"title": "Remote Control connected", "severity": "odd"}))
                .unwrap();
        assert_eq!(
            (
                bare.text.as_str(),
                &bare.args["severity"],
                &bare.args["description"]
            ),
            ("Remote Control connected", &json!("info"), &json!(""))
        );
        assert!(
            Notice::from_agent(&json!({"severity": "info"})).is_none(),
            "no title"
        );
        let long = Notice::from_agent(&json!({"title": "x".repeat(300)})).unwrap();
        assert_eq!(long.args["title"].as_str().unwrap().len(), 200);
    }

    /// The adapter's notices of MCP servers that did not start name them (as many as the
    /// count says, not words the error after them quotes); another notice names none. They
    /// go in one line, each server once, by name only.
    #[test]
    fn an_adapters_mcp_notices_are_one_line_of_names() {
        let of = |title: &str, description: &str| {
            Notice::mcp_servers(&json!({"sessionUpdate": "notice", "title": title,
                "description": description}))
        };
        assert_eq!(
            of(
                "MCP server \"a b\" failed to start",
                "spawn /home/u/x ENOENT"
            ),
            Some((vec!["a b".to_string()], false))
        );
        assert_eq!(
            of("MCP server \"gh\" needs authentication", ""),
            Some((vec!["gh".to_string()], true))
        );
        assert_eq!(
            of(
                "3 MCP servers failed to start",
                "The tools of \"x\", \"y\" and \"z\" are unavailable in this session. bad \"q\""
            ),
            Some((vec!["x".into(), "y".into(), "z".into()], false))
        );
        for (title, description) in [
            ("Model fallback", "Opus is busy"),
            ("MCP server \"\" failed to start", ""),
            ("MCP server \"gh\" is slow", ""),
            ("many MCP servers failed to start", "\"x\""),
            ("2 MCP servers failed to start", "no names"),
        ] {
            assert_eq!(of(title, description), None, "{title}");
        }

        let mut c = chat();
        c.mcp_line(&["a".into()], false);
        c.mcp_line(&["g".into()], true);
        c.mcp_line(&["a".into(), "b".into()], false);
        c.add("agent", "hi");
        c.mcp_line(&["a".into()], false);
        let lines: Vec<&Value> = c.items.iter().filter(|i| i["kind"] == "mcp").collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(
            (&lines[0]["failed"], &lines[0]["auth"], &lines[0]["rev"]),
            (
                &json!([{"name": "a"}, {"name": "b"}]),
                &json!([{"name": "g"}]),
                &json!(3)
            ),
            "a server already listed changes nothing"
        );
    }

    #[test]
    fn a_summary_says_where_the_work_stands() {
        let mut c = chat();
        let row = |c: &Chat| {
            let s = c.summary();
            (s["outcome"].clone(), s["waitingPermission"].clone())
        };
        assert_eq!(row(&c), (json!("working"), json!(false)), "starting");
        c.state = "idle".into();
        assert_eq!(row(&c), (json!("ready"), json!(false)));
        c.state = "permission".into();
        assert_eq!(row(&c), (json!("waiting"), json!(true)));
        c.state = "idle".into();
        c.add("agent", "hi");
        assert_eq!(row(&c), (json!("done"), json!(false)));
        // Its agent died after the turn had finished: an error, as v2's outcomeOf says; in a
        // turn (the hub set its stop so): cut short.
        c.state = "failed".into();
        assert_eq!(row(&c), (json!("error"), json!(false)));
        c.set_stop("interrupted", None);
        assert_eq!(row(&c), (json!("interrupted"), json!(false)));
        let typed: faustian_proto::generated::types::ChatSummary =
            serde_json::from_value(c.summary()).unwrap();
        assert_eq!(typed.waiting_permission, Some(false));
    }

    #[test]
    fn a_row_says_the_permission_question_it_waits_on() {
        let mut c = chat();
        let obj = |v: Value| v.as_object().unwrap().clone();
        let (_, id) = c.add_item(obj(json!({"kind": "permission", "title": "Run ls",
            "detail": "ls -la", "toolKind": "execute", "state": "open",
            "options": [{"id": "y", "name": "Allow", "kind": "allow_once"},
                        {"id": "n", "name": "Reject", "kind": "reject_once"}]})));
        assert!(
            c.summary().get("permission").is_none(),
            "only while it asks"
        );
        c.state = "permission".into();
        assert_eq!(
            c.summary()["permission"],
            json!({"title": "Run ls", "item": id, "askedAt": c.items[0]["time"],
                "detail": "ls -la", "toolKind": "execute",
                "options": [{"id": "y", "name": "Allow", "kind": "allow_once"},
                            {"id": "n", "name": "Reject", "kind": "reject_once"}]})
        );
        let typed: faustian_proto::generated::types::ChatSummary =
            serde_json::from_value(c.summary()).unwrap();
        let typed = typed.permission.unwrap();
        assert_eq!(
            (typed.title.as_str(), typed.options.unwrap().len()),
            ("Run ls", 2)
        );
        c.items[0]["state"] = json!("decided");
        assert!(c.summary().get("permission").is_none(), "answered");
        // A card of the hub's own says its code and args, for the user's words.
        let args = json!({"what": "call", "count": 60, "most": 50, "fromName": "Uşak 1"});
        let (_, id) = c.add_item(obj(json!({"kind": "permission", "code": "more_items",
            "args": args, "title": "Uşak 1 wants to change 60 work items in one go. Allow?",
            "state": "open", "options": [{"id": "allow", "name": "Allow", "kind": "allow_once"}]})));
        let row = &c.summary()["permission"];
        assert_eq!(
            (&row["item"], &row["code"], &row["args"]),
            (&json!(id), &json!("more_items"), &args)
        );
        let typed: faustian_proto::generated::types::ChatSummary =
            serde_json::from_value(c.summary()).unwrap();
        assert_eq!(
            typed.permission.unwrap().code.as_deref(),
            Some("more_items")
        );
    }

    #[test]
    fn a_team_chat_says_so_in_its_row_and_meta_and_another_does_not() {
        let mut c = chat();
        assert!(c.summary().get("team").is_none() && c.meta().get("team").is_none());
        c.team = true;
        assert_eq!(
            (&c.summary()["team"], &c.meta()["team"]),
            (&json!(true), &json!(true))
        );
        assert!(c.to_saved(None).team, "saved");
    }

    #[test]
    fn a_title_is_the_first_line_of_the_first_message() {
        let mut c = chat();
        assert_eq!(c.title(), None);
        assert!(c.summary().get("title").is_none(), "none before a message");
        c.add("notice", "a notice first");
        c.add("user", "\n  Fix the login page  \nwith details below");
        c.add("user", "a later message");
        assert_eq!(c.summary()["title"], "Fix the login page");
        let mut long = chat();
        long.add("user", &"é".repeat(300));
        let t = long.title().unwrap();
        assert_eq!(t.chars().count(), TITLE_MAX, "cut, with the ellipsis");
        assert!(t.ends_with('…'));
    }

    #[test]
    fn a_transcript_says_where_the_attachments_are_and_a_chat_knows_what_it_names() {
        let mut c = chat();
        let att = vec![
            json!({"kind": "file", "name": "notes.txt", "path": "/w/notes.txt"}),
            json!({"kind": "image", "name": "shot.png", "mimeType": "image/png",
                "path": "/h/attachments/1-0-shot.png", "size": 8}),
        ];
        c.add_with("user", "look", &att);
        assert_eq!(
            c.transcript(),
            "USER: look\n[attached file: /w/notes.txt]\n[attached image: /h/attachments/1-0-shot.png]"
        );
        assert!(c.mentions("/h/attachments/1-0-shot.png"), "an attachment");
        assert!(!c.mentions("/h/attachments/2-0-other.png"));
        c.add("agent", "I opened /h/attachments/3-0-said.png");
        assert!(c.mentions("/h/attachments/3-0-said.png"), "a text");
        c.queued = vec!["see /h/attachments/4-0-waits.png".into()];
        c.queued_attachments = vec![vec![
            json!({"kind": "image", "path": "/h/attachments/5-0-q.png"}),
        ]];
        assert!(
            c.mentions("/h/attachments/4-0-waits.png"),
            "a waiting message"
        );
        assert!(
            c.mentions("/h/attachments/5-0-q.png"),
            "a waiting attachment"
        );
    }

    #[test]
    fn a_transcript_says_what_was_asked_answered_and_changed() {
        let mut c = chat();
        c.add("user", "Fix the login page");
        c.add("thought", "not in it");
        c.add("agent", "Done.");
        let obj = |v: Value| v.as_object().unwrap().clone();
        c.add_item(obj(
            json!({"kind": "user", "text": "from an agent", "label": "Chat 2"}),
        ));
        for (status, path) in [
            ("completed", "/w/a.rs"),
            ("failed", "/w/b.rs"),
            ("completed", "/w/a.rs"),
        ] {
            c.add_item(obj(
                json!({"kind": "tool", "toolKind": "edit", "status": status,
                "diffs": [{"path": path, "newText": "x"}]}),
            ));
        }
        assert_eq!(
            c.transcript(),
            "USER: Fix the login page\n\nAGENT: Done.\n\nFILES CHANGED:\n- /w/a.rs"
        );

        // Long: its beginning and its latest part, each message at most 2000 characters.
        let mut long = chat();
        for n in 0..20 {
            long.add("user", &format!("{n}{}", "x".repeat(3000)));
        }
        let t = long.transcript();
        assert_eq!(
            t.chars().count(),
            HANDOVER_MAX + "\n\n[…]\n\n".chars().count()
        );
        assert!(t.starts_with("USER: 0x"));
        assert!(t.contains("\n\n[…]\n\n"));
        assert!(t.contains("USER: 19x"), "the latest part");
        assert!(!t.contains(&"x".repeat(2001)), "each message cut");
    }

    #[test]
    fn a_notice_of_the_hubs_carries_its_code_and_args_beside_its_text() {
        let mut c = chat();
        let n = c.notice(&Notice::new(
            "turn_failed",
            json!({"error": "boom"}),
            "the turn failed: boom",
        ));
        let item = &c.items[n];
        assert_eq!(
            (&item["kind"], &item["text"], &item["code"], &item["args"]),
            (
                &json!("notice"),
                &json!("the turn failed: boom"),
                &json!("turn_failed"),
                &json!({"error": "boom"})
            )
        );
        serde_json::from_value::<faustian_proto::generated::types::Item>(item.clone()).unwrap();
    }

    #[tokio::test]
    async fn a_chat_asks_to_be_written_at_once_when_the_user_writes_and_when_a_turn_ends() {
        let saver = Arc::new(Notify::new());
        let mut c = chat();
        c.saver = Some(saver.clone());
        let asked = || async {
            tokio::time::timeout(std::time::Duration::from_millis(100), saver.notified())
                .await
                .is_ok()
        };
        c.add("agent", "streamed text waits for the tick");
        assert!(!asked().await, "not for what the agent streams");
        c.add("user", "hello");
        assert!(asked().await, "the user's message");
        c.set_state("running");
        assert!(
            asked().await,
            "a turn that starts (a hub that dies in it says it was cut short)"
        );
        c.set_state("permission");
        assert!(!asked().await, "not while it goes on");
        c.set_state("idle");
        assert!(asked().await, "the turn's end");
        c.set_state("running");
        assert!(asked().await);
        c.set_state("failed");
        assert!(asked().await, "a turn that failed");
    }

    #[test]
    fn the_meta_says_whether_the_agent_takes_a_message_into_its_turn() {
        let mut c = chat();
        assert_eq!(c.meta()["canSteer"], false, "no agent yet");
        let seq = c.seq;
        c.set_can_steer(true);
        assert_eq!(c.seq, seq + 1, "a delta");
        assert_eq!(c.ring.back().unwrap().1["meta"]["canSteer"], true);
        c.set_can_steer(true);
        assert_eq!(c.seq, seq + 1, "no delta when it stays the same");
        serde_json::from_value::<faustian_proto::generated::types::ChatMeta>(c.meta()).unwrap();
    }

    #[test]
    fn a_chat_handed_over_keeps_the_title_of_the_work_and_its_links() {
        let mut c = chat();
        c.add("user", "You are taking over work from another agent");
        c.handed_from = Some(
            json!({"chat": "hub:1", "name": "Chat 1", "title": "Fix the login page", "account": "a"}),
        );
        assert_eq!(c.summary()["title"], "Fix the login page");
        assert_eq!(c.meta()["handedFrom"]["chat"], "hub:1");
        assert!(c.meta().get("handedTo").is_none());
        let back = Chat::from_saved(c.to_saved(None), 8);
        assert_eq!(back.handed_from, c.handed_from, "saved with it");
    }

    #[test]
    fn a_chat_whose_agent_did_not_start_says_why_until_it_is_anything_else() {
        let mut c = chat();
        c.fail_start("sign_in_needed");
        assert_eq!(
            (&c.summary()["outcome"], &c.summary()["notStarted"]),
            (&json!("not_started"), &json!("sign_in_needed"))
        );
        assert_eq!(c.meta()["notStarted"], "sign_in_needed");
        c.set_state("starting");
        assert_eq!(c.summary()["outcome"], "working");
        assert!(c.summary().get("notStarted").is_none());
        // Failing otherwise (the agent exited before any turn): an error.
        c.set_state("failed");
        assert_eq!(c.summary()["outcome"], "error");
        assert!(c.meta().get("notStarted").is_none());
        // Not saved: back from disk it is idle, as any.
        c.fail_start("agent_too_slow");
        let back = Chat::from_saved(c.to_saved(None), 2);
        assert_eq!(back.summary()["outcome"], "ready");
    }

    /// The reply whose `ITEM:` lines are read is the agent's own words in its last turn, as
    /// v2's session gives it: never the user's message, a tool's output or a notice.
    #[test]
    fn a_turns_reply_is_the_agents_own_words_only() {
        let mut c = chat();
        c.add("user", "Before.\nITEM: done: an old turn's");
        c.add("agent", "Old.\nITEM: done: old");
        c.add("user", "Go on.\nITEM: done: the user's");
        c.add("agent", "Looked.");
        let mut tool = Map::new();
        tool.insert("kind".into(), json!("tool"));
        tool.insert("text".into(), json!("ITEM: done: a tool's"));
        tool.insert("output".into(), json!("ITEM: done: a tool's"));
        c.add_item(tool);
        c.notice(&Notice::new(
            "turn_failed",
            json!({}),
            "ITEM: done: a notice's",
        ));
        let (n, _) = c.add_item({
            let mut m = Map::new();
            m.insert("kind".into(), json!("agent"));
            m.insert("text".into(), json!("  Done.\nITEM: done: mine\n"));
            m
        });
        let id = c.items[n]["id"].as_str().unwrap().to_string();
        assert_eq!(
            c.turn_reply(),
            (id, "Looked.\n\n  Done.\nITEM: done: mine".to_string())
        );
        // A turn the agent said nothing in: no reply, and no item.
        c.add("user", "ITEM: done: only the user's");
        assert_eq!(c.turn_reply(), (String::new(), String::new()));
    }

    /// A message that joins the running turn (steered) shows between the agent's words, but the
    /// turn's reply is read from the turn's own user item, as v2's, and the words it cut are one
    /// text again: an `ITEM:` line cut there stays whole. A cut of the agent's own (a tool call)
    /// is a blank line, as ever.
    #[test]
    fn a_message_joining_the_turn_leaves_the_replys_item_line_whole() {
        let mut c = chat();
        c.add("user", "Go.");
        c.stream("agent", "Looked.");
        c.close_open();
        c.stream("agent", "echo: Go.\nITEM: ");
        let from = c.interject();
        c.add("user", "Rengi de mavi olsun.");
        c.joined_since(from);
        c.stream("agent", "done: Fatura ekranı yapıldı");
        let last = c.items.last().unwrap()["id"].as_str().unwrap().to_string();
        assert_eq!(
            c.turn_reply(),
            (
                last,
                "Looked.\n\necho: Go.\nITEM: done: Fatura ekranı yapıldı".to_string()
            )
        );
        // The next turn (`next_turn` ends what was being written): read from its own user
        // item, nothing of the last one.
        c.close_open();
        c.add("user", "Again.");
        c.stream("agent", "ITEM: done: again");
        assert_eq!(c.turn_reply().1, "ITEM: done: again");
    }

    #[test]
    fn a_chat_saved_during_a_turn_comes_back_with_the_turn_cut_short() {
        let mut c = chat();
        c.add("user", "hello");
        c.set_state("running");
        c.add("agent", "half an ans");
        let back = Chat::from_saved(c.to_saved(None), 8);
        assert_eq!(back.summary()["outcome"], "interrupted");
        assert_eq!(back.meta()["outcome"], "interrupted");

        // A turn that ended keeps how it ended; the limit keeps when it opens again.
        c.set_state("idle");
        c.set_stop("limit", Some(1767225600000));
        let back = Chat::from_saved(c.to_saved(None), 8);
        assert_eq!(
            (&back.meta()["outcome"], &back.meta()["resetsAt"]),
            (&json!("limit"), &json!(1767225600000i64))
        );
        c.set_stop("done", None);
        assert_eq!(
            Chat::from_saved(c.to_saved(None), 8).summary()["outcome"],
            "done"
        );
    }

    #[test]
    fn what_waited_is_saved_and_comes_back_held() {
        let mut c = chat();
        c.set_queued(
            vec!["one".into(), "two".into()],
            0,
            Vec::new(),
            vec![true, true],
            vec![None, None],
        );
        assert!(c.meta().get("queuedFrom").is_none(), "none from an agent");
        assert_eq!(
            (c.meta()["queued"].clone(), c.meta()["held"].clone()),
            (json!(["one", "two"]), json!(0))
        );
        assert!(
            c.meta().get("queuedAttachments").is_none(),
            "none with none"
        );
        assert!(
            c.meta().get("queuedSteerable").is_none(),
            "absent when each one is"
        );
        let shot = json!({"kind": "image", "name": "a.png", "path": "/h/attachments/a.png"});
        c.set_queued(
            vec!["one".into(), "two".into()],
            0,
            vec![vec![], vec![shot.clone(), shot]],
            vec![true, false],
            vec![Some(json!({"chat": "hub:2", "name": "Chat 2"})), None],
        );
        assert_eq!(
            c.meta()["queuedFrom"],
            json!([{"chat": "hub:2", "name": "Chat 2"}, {}]),
            "who sent each"
        );
        assert_eq!(
            c.meta()["queuedAttachments"],
            json!([0, 2]),
            "how many each has"
        );
        assert_eq!(c.meta()["queuedSteerable"], json!([true, false]));
        let back = Chat::from_saved(c.to_saved(None), 8);
        assert_eq!(
            (back.meta()["queued"].clone(), back.meta()["held"].clone()),
            (json!(["one", "two"]), json!(2)),
            "all of it held"
        );
        assert_eq!(
            back.meta()["queuedAttachments"],
            json!([0, 2]),
            "and its attachments"
        );
        assert_eq!(
            back.meta()["queuedSteerable"],
            json!([true, false]),
            "the one with attachments goes as its own turn"
        );
        serde_json::from_value::<faustian_proto::generated::types::ChatMeta>(back.meta()).unwrap();
    }

    #[test]
    fn a_balance_card_has_the_agents_words_the_message_and_is_answered_by_a_handover() {
        let mut c = chat();
        c.add("user", "first");
        c.add("user", "the last one");
        let long = format!("402   Insufficient\nBalance {}", "x".repeat(400));
        let free =
            json!({"id": "model", "value": "zen-free", "name": "Zen (free)", "current": false});
        let n = c.balance_card(&long, Some(free));
        let card = &c.items[n];
        assert_eq!(card["state"], "ask");
        assert_eq!(card["retry"], "the last one");
        let reason = card["reason"].as_str().unwrap();
        assert!(reason.starts_with("402 Insufficient Balance x"), "{reason}");
        assert_eq!(reason.chars().count(), 300, "cut, with …");
        assert_eq!(
            card["free"],
            json!({"id": "model", "value": "zen-free", "name": "Zen (free)"})
        );
        let none = c.balance_card("402", None);
        assert!(c.items[none].get("free").is_none());
        // Another account: every card still asking is answered so.
        c.update_item(none, |i| {
            i.insert("state".into(), json!("free"));
        });
        c.balance_handed_over();
        assert_eq!(c.items[n]["state"], "other");
        assert_eq!(c.items[none]["state"], "free", "an answered one stays");
    }

    #[test]
    fn a_saved_chat_sleeps_until_its_next_message() {
        assert_eq!(
            chat().summary()["sleeping"],
            false,
            "a new chat has its agent"
        );
        let mut c = Chat::from_saved(chat().to_saved(None), 8);
        assert_eq!(
            (&c.summary()["state"], &c.summary()["sleeping"]),
            (&json!("idle"), &json!(true))
        );
        // Its meta says so too, for the page's mark ("☾ Uyuyor").
        assert_eq!(c.meta()["sleeping"], true);
        c.set_state("starting");
        assert_eq!(c.summary()["sleeping"], false, "woken by a message");
        let (_, woke) = c.ring.back().unwrap();
        assert!(woke["meta"].get("sleeping").is_none(), "{woke:?}");
        c.set_state("idle");
        assert_eq!(c.summary()["sleeping"], false);
        assert!(c.meta().get("sleeping").is_none());
        // Its agent stops again (the sleep rule, or closed): a delta carries the mark, once.
        c.fall_asleep();
        let (seq, slept) = c.ring.back().unwrap().clone();
        assert_eq!(slept["meta"]["sleeping"], true);
        assert_eq!(c.summary()["sleeping"], true);
        c.fall_asleep();
        assert_eq!(c.ring.back().unwrap().0, seq, "no second delta");
    }

    #[test]
    fn a_chat_that_slept_says_it_wakes_until_it_is_ready() {
        // A chat starting for the first time is not waking.
        let new = chat();
        assert_eq!(new.state, "starting");
        assert!(new.meta().get("waking").is_none(), "{:?}", new.meta());
        // One that slept, woken by its next message: its meta says so (the page's "uyanıyor").
        let mut c = Chat::from_saved(chat().to_saved(None), 8);
        assert!(c.meta().get("waking").is_none(), "asleep, not waking");
        c.set_state("starting");
        assert_eq!(c.meta()["waking"], true);
        let (_, woke) = c.ring.back().unwrap();
        assert_eq!(woke["meta"]["waking"], true, "{woke:?}");
        // Ready (any state after starting): no more.
        c.set_state("running");
        assert!(c.meta().get("waking").is_none());
        let (_, ready) = c.ring.back().unwrap();
        assert!(ready["meta"].get("waking").is_none(), "{ready:?}");
        // Asleep again and its start failed: it wakes again on the next message.
        c.fall_asleep();
        c.set_state("starting");
        c.fail_start("agent_exited");
        assert!(c.meta().get("waking").is_none());
        // Started again after a failure, it was not asleep: starting, not waking.
        c.set_state("starting");
        assert!(c.meta().get("waking").is_none(), "{:?}", c.meta());
    }

    #[test]
    fn streamed_text_is_one_item_with_utf16_offsets() {
        let mut c = chat();
        c.add("user", "hi");
        c.stream("agent", "Hé");
        c.stream("agent", "llo 😀");
        c.stream("agent", "!");
        assert_eq!(c.items.len(), 2);
        assert_eq!(c.items[1]["text"], "Héllo 😀!");
        let (_, last) = c.ring.back().unwrap();
        // "Héllo 😀" is 8 UTF-16 units (the emoji is two).
        assert_eq!(last["ops"][0]["at"], 8);
        c.close_open();
        c.stream("agent", "next");
        assert_eq!(c.items.len(), 3);
    }

    #[test]
    fn pages_and_deltas_read_as_the_schema_types() {
        let mut c = chat();
        c.add("user", "hi");
        c.stream("agent", "a");
        c.stream("agent", "b");
        c.set_state("idle");
        let page: ChatPage = serde_json::from_value(c.page(TAIL, Some("s1"), false)).unwrap();
        assert_eq!((page.total, page.first, page.seq), (2, 0, 4));
        for (_, d) in &c.ring {
            let _: ChatDelta = serde_json::from_value(Value::Object(d.clone())).unwrap();
        }
    }

    #[test]
    fn chat_page_reads_before_after_and_around() {
        let mut c = chat();
        for i in 0..10 {
            c.add("user", &i.to_string());
        }
        let ns = |p: &Value| -> Vec<u64> {
            p["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["n"].as_u64().unwrap())
                .collect()
        };
        let p = c.page_at(Some(6), None, None, 3);
        assert_eq!(ns(&p), [3, 4, 5]);
        assert_eq!(
            (p["first"].as_u64(), p["nextBefore"].as_u64()),
            (Some(3), Some(3))
        );
        assert_eq!(ns(&c.page_at(Some(2), None, None, 5)), [0, 1]);
        assert!(
            c.page_at(Some(2), None, None, 5)
                .get("nextBefore")
                .is_none(),
            "the start"
        );
        assert_eq!(ns(&c.page_at(None, Some(7), None, 5)), [8, 9]);
        assert_eq!(ns(&c.page_at(None, None, Some(5), 3)), [4, 5, 6]);
        assert_eq!(ns(&c.page_at(None, None, None, 2)), [8, 9]);
        let empty = c.page_at(None, Some(20), None, 5);
        assert_eq!((ns(&empty).len(), empty["first"].as_u64()), (0, Some(10)));
        let _: ChatPage = serde_json::from_value(c.page_at(Some(6), None, None, 3)).unwrap();
    }

    #[test]
    fn since_replays_only_from_the_ring_of_the_same_epoch() {
        let mut c = chat();
        for i in 0..5 {
            c.add("user", &i.to_string());
        }
        assert_eq!(c.since(7, 3).unwrap().len(), 2);
        assert_eq!(c.since(7, 5).unwrap().len(), 0);
        assert!(c.since(8, 3).is_none(), "another epoch");
        assert!(c.since(7, 9).is_none(), "ahead of the chat");
    }
}
