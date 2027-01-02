//! The ops faustiand answers (Ü0 scope) and the agent sessions behind them.
//!
//! - `hub.status` (with `clients` connected and chats whose agent is `working`)
//! - `hub.stop {ifIdle?}` → `{stopping}`: stops the hub (its agents are shut down). With
//!   `ifIdle: true` (the app's window closing) only when no other client is connected and no
//!   agent is at work; else `{stopping: false, clients, working}` and the idle rule ends it later
//! - `agent.start {account, folder, prompt?, nickname?, model?, effort?, mode?, worktree?,
//!   team?}` → `{chat, nickname, state, folder?, branch?}`: a new chat
//!   (named `Chat N` when no nickname is given, `Sohbet N` in a hub started with
//!   `FAUSTIAN_LANG=tr`; one another chat has is refused), in a new git
//!   worktree of the folder's repository with `worktree: true` ([`crate::worktree`]; its folder
//!   and branch are in the answer); with `team: true` it is on the team (saved with the
//!   chat; [`crate::team`]: on the team's work, every agent chat having the tools); the agent starts in the background (ACP
//!   `initialize`, `session/new`), then the prompt is sent
//! - `chat.send {chat, text}` → `{chat, status}`: a user item, then ACP `session/prompt`; a
//!   message sent while the agent is starting or busy waits its turn (in the meta's `queued`),
//!   and is a user item once it goes
//! - `chat.subscribe {chat, tail?, since?}` → `ChatPage` (answered in the chat lane), then
//!   `chat.delta` events; `chat.unsubscribe {sub}`
//! - `chat.page {chat, before?|after?|around?, limit?}` → `ChatPage`
//! - `chat.stop {chat}` → `{chat, state}`: cancels the running turn; the next waiting message
//!   goes once it has ended (as v2)
//! - `chat.unqueue {chat, index, text?}` → `{chat, text, queued}`: takes a waiting message back
//!   (the agent never saw it, and the chat has no item of it)
//! - `chat.steer {chat, index, text?}` → `{chat, outcome, queued}`: a waiting message goes into
//!   the running turn (ACP `_session/steering`) when the agent can; else it waits again
//! - `chat.handover {chat, account, nickname?}` → `{chat, nickname, state, from}`: the work goes
//!   on in a new chat with another account, started from the old one's transcript; the two
//!   link to each other (meta `handedFrom`, `handedTo`); the old one closes once the new one
//!   is at work ([`crate::handover`])
//! - `chat.restart {chat}` → `{chat, state}`: a failed chat's agent starts again, its session
//!   taken up
//! - `chat.close {chat, stop?}` → `{chat, closed}`: as a tab's close button: the agent ends and
//!   the chat leaves the open list (`chat.gone`) for the history; a chat at work needs
//!   `stop: true` (its turn ends, waiting messages are dropped), else `NEEDS_CONFIRM`
//! - `places.list {limit?}` → `{places, worktrees}`: the folders to start an agent in ([`crate::places`]),
//!   each with its branch and open chats; and the worktrees the hub made ([`crate::worktree`]),
//!   each with its branch, repository, open chats and whether it keeps work (uncommitted
//!   changes, commits only its branch has), so the window can say which still stand
//! - `chats.history {limit?}` → `ChatSummary` rows of the closed chats, newest first, each with
//!   `first` (its first message, cut at 2000 characters)
//! - `chat.resume {chat}` → `{chat, state, sleeping}`: a closed chat is open again, asleep (a
//!   message to a closed chat does this too); its next message starts an agent that takes up
//!   its session (`session/load`)
//! - `chat.forget {chat}` → `{chat}`: deletes the chat (its agent ends, its file goes, `chat.gone`
//!   to events subscribers; the pasted images it kept go too, unless another chat still names
//!   them; a file attached by its path is never touched); its key is not given again, by this
//!   hub or a later one
//! - `chat.flag {chat, flag, on}` → `{chat, flag, on}`: sets or clears a mark, `starred` or
//!   `important` (saved with the chat; its row says so)
//! - `chat.rename {chat, nickname}` → `{chat, nickname}`: trimmed, at most 200 characters; one
//!   another chat has (as a nickname or a key) is refused, so a nickname names one chat
//! - `chat.option {chat, option, value, confirmed?}` → `{chat, options}`: sets one of the chat's
//!   settings (its row's and meta's `options`, the agent's ACP `configOptions`) on its running
//!   agent ([`crate::options`]); a mode that acts without asking needs `confirmed` ("yes" or the
//!   value), else `NEEDS_CONFIRM`. A chat whose agent starts in such a mode is set back to one
//!   that asks, with a notice, before its first message goes.
//! - `permission.answer {chat, item, option}` → `{chat, decision, decidedBy}`: answers the
//!   agent's open permission question (a `permission` item, state `open`; the chat's state is
//!   `permission` meanwhile) with an "allow once" or "reject" option. Questions still open when
//!   the turn stops or ends are answered "cancelled".
//! - `accounts.list` → `{accounts: [{id, label, tool, toolName, signedIn?, signIn?, plan?, running,
//!   models, model, levels, level, limit?, resetsAt?}]}` (folders
//!   under `<root>/accounts`, each of its card's tool, and Antigravity's card with none: see
//!   [`crate::accounts::single_rows`]; `signedIn` absent where its folder cannot say); one not signed in has `signIn: {command, then?}`, the command to
//!   paste in a terminal and what to type in it after (`/login`; none in a fresh folder: Claude
//!   Code opens on its sign-in by itself); one whose last turn stopped
//!   at its usage limit has `limit: true` (and `resetsAt`, ms, when the agent said) until then;
//!   `rateLimit {status, type?, utilization?, resetsAt?, seenAt}`: what its agents last said of
//!   its rate limit (Claude Code's rate limit events), since the hub started; `usage [{name,
//!   group?, percent, resetsAt}]`: the same as v2's usage bars list it, once a use was said.
//!   A root with no account folder yet gets the default one, `claude` (its folder made, not
//!   signed in), so the sign-in command is there from the first start. The app's look renews,
//!   in the background, the sign-in key of each signed-in account unused for hours ([`renew`]:
//!   a session of its agent opened and ended, no message, no chat; a refused one marks it as
//!   needing its sign-in)
//! - `chats.list` → `ChatSummary` rows of the open chats
//! - `events.subscribe {kinds?, since?}` → `{sub, seq, list, reset?}`, then `chat.list` events
//!   when the list changes ([`crate::events`]), and `projects.changed {project, items}` when a
//!   project's files change ([`crate::projects::watch`]); `events.unsubscribe {sub}`
//!
//! A chat's `meta.state`: starting → idle ⇄ running; failed when the agent cannot start or exits.
//! A failed chat says why in a notice, with what to do (sign in, install the adapter or
//! Node.js), and its next message tries again. Starting has a time limit
//! (`FAUSTIAN_AGENT_START_MS`, 120 s by default): an agent that does not answer fails the chat
//! instead of leaving it starting.
//!
//! Chats are saved under the data root ([`crate::store`]) and come back when the hub starts
//! again, idle with their items. The next message starts an agent that takes up the saved
//! session (ACP `session/load`) when it can; else a new session, and a notice says so.
//!
//! With `FAUSTIAN_TEST_OPS=1` (hub-client's suite runs against this hub so), also:
//! - `test.emit {chat, n?, text?}` → `{seq, live}`: `n` deltas, each a text op on item 0 adding
//!   `"<text> <seq>"`; `live` = deltas handed to subscribers
//! - `test.drop {client}` → `{dropped}`: ends that connection (`welcome.client`) with no `bye`
//! - `test.limit {key, value?}` → `{key, value}`: sets a row of the limit registry's stand-in
//!   ([`crate::limits`]; no `value`: back to its default); one out of its range is refused
//! - `test.sleepRound {noTree?}` → `{chats: {<key>: slept | why it stays awake}}`: a round of the
//!   sleep rule now ([`sleeper`]), each chat whose agent is awake with what it found; `noTree`:
//!   as if the process tree could not be read
//! - `test.renewals` → `{accounts: {<id>: {tries, busy, renewed}}}`: each account's key renewals
//!   since the hub started ([`renew`])
//! - `test.wakes` → `{wakes}`: how many times the daemon's loop woke (an idle hub sleeps)
//! - `test.origin {pid}` → `{origin, agentOf}`: where that process is in the hub's process tree,
//!   as a connection from it would be said ([`crate::tree`]); for a process that does not dial
//!   the hub's socket (its MCP endpoint)
//! - a chat named in `chat.subscribe` or `test.emit` that does not exist is made (no agent)

use crate::chats::{Chat, Notice, Sub, TAIL, delta};
use crate::compaction;
use crate::handover;
use crate::limit;
use crate::mcp_signin;
use crate::options;
use crate::places;
use crate::subagents;
use crate::tools;

mod chat_mcp;
mod finished;
mod lines;
mod owner;
pub(crate) use owner::CARD_OPS;
mod renew;
mod sleeper;
mod team_ops;
use faustian_agent::{
    self as agent, Agent, AgentEvent, ClaudeOpts, PermAnswer, PermissionId, PermissionPolicy,
    SessionId, SessionOpts, StopReason,
};
use faustian_hub_wire::{Conn, Handler, HubError, Lane};
use faustian_proto::{Call, ErrorCode, Role};
use jiff::Timestamp;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// Writes a line in the hub's log: what happened, and its data.
pub type Say = Arc<dyn Fn(&str, Value) + Send + Sync>;

struct Session {
    agent: Option<Arc<Agent>>,
    session_id: Option<SessionId>,
    busy: bool,
    /// The turns sent so far: which one a stop waits on ([`Hub::give_up_turn`]).
    turn_no: u64,
    queue: VecDeque<Waiting>,
    /// Open permission questions: item id → the agent's request and the item's `n`.
    perms: HashMap<String, (PermissionId, usize)>,
    /// The session saved with the chat (a chat loaded from disk or closed, until its agent has
    /// a session again).
    saved_session: Option<String>,
    /// Counts `chat.close`s: an agent start begun before one does not go on after it.
    closes: u64,
    /// The agent's tool calls: its `toolCallId` → the tool item's `n`.
    tools: HashMap<String, usize>,
    /// The running turn's plan item (`n`); a turn's plan is one item, changed in place.
    plan: Option<usize>,
    /// The agent's subagents: their session id → the subagent item's `n`.
    subs: HashMap<String, usize>,
    /// The tool call that handed a subagent its task (the task message's id) → the subagent's
    /// session id: a tool call naming it as its parent is the subagent's.
    task_ids: HashMap<String, String>,
    /// A subagent's tool calls: their `toolCallId` → the subagent's session id.
    nested: HashMap<String, String>,
    /// The agent's compactions: their `compactionId` → the compaction item's `n`.
    compactions: HashMap<String, usize>,
    /// The settings `agent.start` asked for (`model`, `effort`, `mode`: kind and value), set
    /// once its session is open, before its first message goes.
    start_with: Vec<(&'static str, String)>,
    /// Handed over (`chat.handover`) and to close once the new chat is at work
    /// ([`handover`]).
    handover: Option<Handover>,
    /// A team chat's token for this session ([`crate::team`]): only in memory.
    team_token: Option<String>,
    /// The running turn's place in a chain of agents' messages (the user's: 0), and the team
    /// message it answers, if it does.
    turn_hops: u32,
    turn_msg: Option<u64>,
    /// When it sent its last team messages (for [`crate::team::may_send`]).
    team_sent: VecDeque<Instant>,
    /// When, in the last hour, it sent messages to chats on its work, and started agents on its
    /// work (plan/18 `agents.sameWorkHourly`, `agents.sameWorkStarts`); forgotten when the user
    /// writes to it.
    same_sent: VecDeque<Instant>,
    same_starts: VecDeque<Instant>,
    /// The folder of the work-item project whose item the chat works on (the reach rules'
    /// `project`: [`crate::reach`]), once it is bound to one.
    work_project: Option<String>,
    /// The user let its agent start agents past the deepest chain (plan/18
    /// `agents.nestedStart`, asked once for the chat, as v2's `mayStartToo`).
    deeper_ok: bool,
    /// The turn's answer to a team message, to go back once the turn is over.
    reply_out: Option<(u64, String)>,
    /// What the agent's session has cost so far, as it says it (`usage_update`'s `cost`), and
    /// what it had when the running turn began: the turn's cost is the difference
    /// ([`crate::usage`]).
    cost: Option<(f64, String)>,
    cost_before: Option<f64>,
    /// The chat's folder as the system has it (a link followed, /tmp on macOS), read once when
    /// the chat is made or loaded, off the chats' lock ([`team_ops::real_folder`]); none for a
    /// test op's chat.
    real_folder: Option<String>,
    /// Its agent's calls of the tools that leave work inside it (a wakeup, a cron job, a
    /// watch: [`crate::sleep::SCHEDULERS`]), by `toolCallId`: while one is not over, the chat
    /// does not sleep.
    scheduled: HashMap<String, crate::sleep::Scheduled>,
    /// The last update of a turn its agent began on its own (none of the hub's prompts running),
    /// and when that turn began (ms).
    self_turn_at: Option<i64>,
    self_turn_started_at: Option<i64>,
    /// The MCP servers its session was given (ACP `mcpServers`): they may run under its agent.
    mcp_given: Vec<Value>,
    /// The chat's own MCP choices they were picked with, and what its agent connects to: a
    /// choice made since waits for the agent to be at rest ([`Hub::mcp_due`]).
    mcp_chosen: Option<crate::mcp::servers::Chosen>,
    mcp_caps: Option<crate::mcp::servers::Caps>,
    /// The servers of this session its agent said did not start, and those that wait for a
    /// sign-in (their names; the chat's MCP line keeps them for good).
    mcp_failed: Vec<String>,
    mcp_auth: Vec<String>,
    /// Messages being steered into the running turn ([`Hub::steer_in`]), by their tag, with
    /// their place in the queue: the agent's answer ([`AgentEvent::Steered`]) shows one or puts
    /// it back.
    steering: HashMap<u64, (Waiting, usize)>,
}

/// A message waiting for the agent: a user item only once it goes (taken back, it leaves none),
/// unless it was one from the start (`agent.start`'s prompt, the chat's title). A held one (it
/// waited when the hub ended or the chat was closed) is not sent by itself: the user sends it
/// (`chat.steer`) or takes it back (`chat.unqueue`). Held ones come first.
struct Waiting {
    text: String,
    shown: bool,
    held: bool,
    /// Its attachments, as its user item says them ([`crate::attach`]).
    attachments: Vec<Value>,
    /// Another team chat's message or answer, not the user's ([`crate::team`]).
    from: Option<team_ops::From>,
    /// Its place in a chain of agents' messages (the user's: 0).
    hops: u32,
    /// Faustian's own message to the chat (an item's prompt, a review sent back): its user item
    /// says so with v2's label, and the user did not write it ([`crate::handover`]).
    label: Option<String>,
}

impl Waiting {
    fn new(text: impl Into<String>, shown: bool) -> Self {
        Waiting {
            text: text.into(),
            shown,
            held: false,
            attachments: Vec::new(),
            from: None,
            hops: 0,
            label: None,
        }
    }

    /// Whether a message the user sends with `text` and `attachments` is this one again: the
    /// user's, the same text, and no files or files of the same names.
    fn is_again(&self, text: &str, attachments: &[Value]) -> bool {
        let names = |a: &[Value]| a.iter().map(|f| f["name"].clone()).collect::<Vec<_>>();
        self.from.is_none()
            && self.text == text
            && (attachments.is_empty() || names(attachments) == names(&self.attachments))
    }

    /// Whether `chat.steer` takes it into a running turn: text only, and the user's (one with
    /// attachments, another agent's, or Faustian's own with a label, goes as its own turn, as in
    /// v2).
    fn steerable(&self) -> bool {
        self.attachments.is_empty() && self.from.is_none() && self.label.is_none()
    }

    fn with(mut self, attachments: Vec<Value>) -> Self {
        self.attachments = attachments;
        self
    }

    fn labelled(mut self, label: Option<&str>) -> Self {
        self.label = label.map(str::to_string);
        self
    }
}

/// A user item that says Faustian sent it (`label`, v2's `session.send(text, {label})`).
fn add_labelled(chat: &mut Chat, text: &str, label: &str, attachments: &[Value]) {
    let mut item = Map::new();
    item.insert("kind".into(), json!("user"));
    item.insert("text".into(), json!(text));
    item.insert("label".into(), json!(label));
    if !attachments.is_empty() {
        item.insert("attachments".into(), json!(attachments));
    }
    chat.add_item(item);
    chat.keep();
}

/// What the old chat's agent is asked when a chat is handed over with a summary.
const SUMMARY_REQUEST: &str = "This chat is being handed over to another agent, who will \
    continue the work in this folder. Write the handover for it: the goal, what is done, what is \
    left, the decisions made and why, the files changed, and how to check the work. Only the \
    handover, no other words.";

/// How a chat was handed over: with the chat's transcript, with a summary its own agent
/// wrote, or with the transcript for the new chat to summarize itself (why: `limit`, its
/// account is at its usage limit; `failed`, its agent did not start or its turn did not end
/// well).
#[derive(Debug, Clone, PartialEq)]
enum Way {
    Transcript,
    Summary,
    SummaryByNext(&'static str),
}

/// The new chat's first message: now (with the way it was handed over), or once the old chat's
/// agent has written the summary.
enum First {
    Now((String, Way)),
    Asked,
}

/// The new chat's first message for a handover the `way` it went, from `body` (the transcript,
/// or the summary).
fn handover_prompt(way: Way, body: &str) -> (String, Way) {
    let text = match way {
        Way::Transcript => format!(
            "You are taking over work from another agent (Claude Code). Continue from this \
             handover; ask me if something essential is missing.\n\n{body}"
        ),
        Way::Summary => format!(
            "You are taking over work from another agent (Claude Code). It wrote this \
             handover; continue from it, and ask me if something essential is missing.\n\n{body}"
        ),
        Way::SummaryByNext(_) => format!(
            "You are taking over work from another agent (Claude Code), which could not write \
             a handover. Here is its chat's transcript. First write a short summary of where the \
             work stands (the goal, what is done, what is left), then continue; ask me if \
             something essential is missing.\n\n{body}"
        ),
    };
    (text, way)
}

/// The notice in the new chat that says which way the handover took (`handover_way {way,
/// reason, name}`): `transcript`, `summary` (the old chat's agent wrote it) or
/// `summary_by_next` (this chat summarizes the transcript; reason `limit` or `failed`).
fn way_notice(way: &Way, name: &str) -> Notice {
    let (code, reason, text) = match way {
        Way::Transcript => (
            "transcript",
            "",
            "The handover is the chat's transcript.".to_string(),
        ),
        Way::Summary => (
            "summary",
            "",
            format!("The handover is a summary {name} wrote."),
        ),
        Way::SummaryByNext(why) => (
            "summary_by_next",
            *why,
            match *why {
                "limit" => format!(
                    "{name} could not write a summary: its account is at its usage limit. This \
                     chat summarizes the transcript itself."
                ),
                _ => format!(
                    "{name} could not write a summary. This chat summarizes the transcript itself."
                ),
            },
        ),
    };
    Notice::new(
        "handover_way",
        json!({"way": code, "reason": reason, "name": name}),
        text,
    )
}

/// A chat handed over and waiting to close.
struct Handover {
    /// The new chat's key.
    next: String,
    /// How many items the old chat had then (a message of the user's after them keeps it).
    seen: usize,
    /// Since when it may close (it closes [`handover::CLOSE_AFTER`] later).
    ready_since: Option<Instant>,
    /// Handed over with a summary its agent writes: the index of the item that asks for it.
    /// Once that turn has ended, the new chat gets the summary as its first message (or, when
    /// it did not end well, the transcript to summarize itself).
    summary: Option<usize>,
}

impl Session {
    fn new(queue: VecDeque<Waiting>) -> Self {
        Session {
            agent: None,
            session_id: None,
            busy: false,
            turn_no: 0,
            queue,
            perms: HashMap::new(),
            saved_session: None,
            closes: 0,
            tools: HashMap::new(),
            plan: None,
            subs: HashMap::new(),
            task_ids: HashMap::new(),
            nested: HashMap::new(),
            compactions: HashMap::new(),
            start_with: Vec::new(),
            handover: None,
            team_token: None,
            turn_hops: 0,
            same_sent: VecDeque::new(),
            same_starts: VecDeque::new(),
            work_project: None,
            deeper_ok: false,
            turn_msg: None,
            team_sent: VecDeque::new(),
            reply_out: None,
            cost: None,
            cost_before: None,
            real_folder: None,
            scheduled: HashMap::new(),
            self_turn_at: None,
            self_turn_started_at: None,
            mcp_given: Vec::new(),
            mcp_chosen: None,
            mcp_caps: None,
            mcp_failed: Vec::new(),
            mcp_auth: Vec::new(),
            steering: HashMap::new(),
        }
    }
}

struct Entry {
    chat: Chat,
    session: Session,
}

pub struct Hub {
    root: PathBuf,
    epoch: u64,
    /// A new chat's name without a nickname, before its number ([`chat_word`]).
    chat_word: &'static str,
    chats: Mutex<BTreeMap<String, Entry>>,
    next_chat: AtomicU64,
    next_sub: AtomicU64,
    /// The tag of the next message steered into a turn ([`Hub::steer_in`]).
    next_steer: AtomicU64,
    stop: watch::Sender<bool>,
    me: Weak<Hub>,
    /// `FAUSTIAN_TEST_OPS=1`: the test ops are answered.
    test_ops: bool,
    /// A line in the hub's log.
    say: Say,
    /// The agents' process trees: whose a connection is ([`crate::tree`]).
    tree: crate::tree::Tree,
    /// Where chats are saved.
    store: crate::store::Store,
    /// The server, for how many clients are connected (set once it exists).
    server: std::sync::OnceLock<faustian_hub_wire::Server>,
    /// The team socket's address, once it listens ([`crate::team`]); none: no team tools.
    team_address: std::sync::OnceLock<faustian_link::discover::Address>,
    /// The port of the HTTP MCP endpoint the hub keeps ([`crate::mcp::keep`]), while it has one.
    mcp_port: std::sync::OnceLock<watch::Receiver<Option<u16>>>,
    /// Started with `--headless` (a server with no screen): no window ever comes, and the CLI
    /// takes the hub as running without one (`hub.status`'s `headless`).
    headless: AtomicBool,
    /// The MCP clients outside Faustian and their grants (`remote/clients.json`).
    clients: crate::mcp::clients::Clients,
    /// The team messages waiting for their answers (locked after `chats`, never before).
    team: Mutex<team_ops::State>,
    /// The user's reach setting and what the user said on cards ([`crate::reach_file`],
    /// [`team_ops::ask`]; locked alone, or after `chats`).
    reach: Mutex<team_ops::ask::ReachNow>,
    /// The connections that made a call, by `welcome.client` (only with `test_ops`).
    conns: Mutex<HashMap<String, Conn>>,
    /// Hub-wide events and their subscribers (locked after `chats`, never before).
    events: Mutex<crate::events::Events>,
    /// The terminals (`term.*`, [`crate::term`]).
    terms: crate::term::Terms,
    /// The owner cards open, and the proven window they go to ([`owner`]).
    owner: Mutex<owner::Cards>,
    /// Held while chats are written or deleted (before `chats`), so a save does not bring back
    /// the file of a chat deleted meanwhile.
    saving: Mutex<()>,
    /// Told by a chat that wants writing at once ([`Chat::keep`]); the daemon then saves.
    save_wanted: Arc<tokio::sync::Notify>,
    /// Told when something may have changed (a call, a connection that ended, a chat's change):
    /// the daemon then publishes the list and saves, and is otherwise quiet ([`Hub::poke`]).
    changed: tokio::sync::Notify,
    /// How many times the daemon woke ([`Hub::woke`]; `hub.status` says it with `test_ops`).
    wakes: AtomicU64,
    /// The round that puts idle chats to sleep runs ([`sleeper`]): only while an agent is awake.
    sleeper_on: AtomicBool,
    /// Each chat's open CPU window, by key ([`crate::sleep::cpu_reason`]).
    sleep_samples: Mutex<HashMap<String, crate::sleep::Sample>>,
    /// The accounts signed in when last looked ([`Hub::accounts_seen`]).
    signed_in: Mutex<std::collections::BTreeSet<String>>,
    /// The chats working on an item (`item.start`, `item.continue`), by key: where their
    /// session id is written once known ([`crate::projects::start::session_known`]).
    item_chats: Mutex<HashMap<String, crate::projects::start::Bound>>,
    /// Those of them waiting on a permission when last looked ([`Hub::publish_list`]): their
    /// items need the user, and `projects.changed` says so when that starts or ends.
    item_asking: Mutex<std::collections::HashSet<String>>,
    /// Those chats as their items finish: closed on their own ([`finished`]).
    finished: Mutex<finished::Finished>,
    /// The accounts `accounts.changed` last said ([`Hub::accounts_seen`]): the same again is not
    /// said again.
    accounts_told: Mutex<Option<Vec<Value>>>,
    /// When `accounts.changed` last went for what agents said of rate limits, and whether one
    /// waits to go ([`Hub::rate_heard`]).
    rate_told: Mutex<RateTold>,
    /// The one wake-up at the nearest reset an account's kept rate limit says, when its row
    /// turns `allowed` ([`Hub::rate_reset_arm`]): that time (ms) and its task.
    rate_reset: Mutex<Option<(i64, tokio::task::AbortHandle)>>,
    /// Each account's background renewals of its sign-in key ([`renew`]), by account.
    renewals: Mutex<HashMap<String, renew::Renewal>>,
    /// The limit registry's rows the accounts follow ([`crate::limits`]; its stand-in until the
    /// registry exists).
    limits: Mutex<crate::limits::MemLimits>,
    /// Held from a start's count of its account's agents at work to its chat in the list, while
    /// `accounts.parallelPerAccount` is set: two starts at once do not both pass the limit.
    start_gate: Mutex<()>,
    /// Each account's usage windows already warned of ([`Hub::quota_heard`]): by window, the
    /// period (its reset) and the highest share told in it.
    quota_told: Mutex<QuotaTold>,
    /// Added to the wall clock where rate limits are read against it (ms): 0 but in this file's
    /// tests, whose tokio clock is paused.
    clock_skew: std::sync::atomic::AtomicI64,
    /// What each account's agents last said it is signed in as ([`AgentEvent::Auth`]), by
    /// account; locked alone, never with another lock held.
    auth: Mutex<BTreeMap<String, AuthSeen>>,
    /// Whether the hub still takes new connections ([`Hub::not_listening`]): `hub.stop` is
    /// answered once it does not.
    listening: watch::Sender<bool>,
    /// Whether the answer to `hub.stop` is written out ([`Hub::stop_answered`]).
    stop_answered: watch::Sender<bool>,
    /// The watch of the projects' files ([`crate::projects::watch`]; none: the system gave
    /// none), and the folders the app last gave to look in; locked alone.
    projects_watch: Mutex<ProjectsWatch>,
    /// How many times each project changed as the hub saw it (`project.snapshot`'s `seq`).
    projects_seq: crate::projects::Seqs,
    /// How many work items each chat's agent made (`create_items`), against v2's limit.
    item_counts: crate::projects::agent::Counts,
}

/// [`Hub::projects_watch`].
#[derive(Default)]
struct ProjectsWatch {
    watch: Option<crate::projects::watch::Watch>,
    folders: Vec<String>,
    /// Whether the hub's log said the system would not watch.
    told: bool,
}

/// What an account's agent last said it is signed in as (Claude's adapter's
/// `_auth/status_update`: [`AgentEvent::Auth`]), kept while the account's `.claude.json` is as it
/// was then (`stamp`, its time of change): a sign-in or out in a terminal writes it, and the
/// file says again until an agent says otherwise. Nothing is read from the keychain.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AuthSeen {
    kind: String,
    label: String,
    stamp: Option<std::time::SystemTime>,
}

impl AuthSeen {
    fn signed_in(&self) -> bool {
        self.kind != "none"
    }
}

/// When the account folder's `.claude.json` last changed; none when it is not there.
fn claude_json_stamp(dir: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(dir.join(".claude.json"))
        .and_then(|m| m.modified())
        .ok()
}

/// Why a chat with `account` cannot start: Claude Code was never signed in with its folder (the
/// agent would fail later with a less clear error), as `signed_in` says ([`Hub::may_start_as`]).
/// The stand-in agent (tests) needs no sign-in.
/// The environment a sign-in terminal of `tool` gets for the account folder `dir`: its variable
/// set to the folder (none for a tool with one sign-in for the computer). OpenCode's data folder
/// (XDG_DATA_HOME) is read by other programs too: mise keeps its installed programs there, so,
/// as v2 does, it is pointed back at its own (`MISE_DATA_DIR`) when it is there and not set
/// already. `var` reads the hub's environment; `home` is the user's home folder.
fn sign_in_env(
    tool: &agent::Tool,
    dir: &Path,
    var: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    home: Option<PathBuf>,
) -> Vec<(String, String)> {
    let Some(name) = tool.env else {
        return Vec::new();
    };
    let mut env = vec![(name.to_string(), dir.to_string_lossy().into_owned())];
    if name == "XDG_DATA_HOME" && var("MISE_DATA_DIR").is_none() {
        let data = var("XDG_DATA_HOME")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .or_else(|| home.map(|h| h.join(".local").join("share")));
        if let Some(mise) = data.map(|d| d.join("mise")).filter(|m| m.is_dir()) {
            env.push(("MISE_DATA_DIR".into(), mise.to_string_lossy().into_owned()));
        }
    }
    env
}

fn sign_in_needed(root: &Path, account: &str, signed_in: bool) -> Option<Notice> {
    if std::env::var_os(agent::TEST_ACP_ENV).is_some_and(|v| !v.is_empty())
        && std::env::var_os(TEST_SIGN_IN_ENV).is_none_or(|v| v != "1")
    {
        return None;
    }
    let dir = agent::account_dir(root, account);
    (!signed_in).then(|| {
        Notice::new(
            "sign_in_needed",
            json!({"account": account, "command": agent::sign_in_command(&dir), "then": agent::sign_in_then(&dir).unwrap_or_default()}),
            format!(
                "The account \"{account}\" is not signed in to Claude Code yet. Sign in once in a terminal: {}",
                sign_in_then_again(&dir)
            ),
        )
    })
}

/// The agent refused to open a session for want of a sign-in (ACP's `authRequired`): as
/// [`sign_in_needed`], with the agent's own words (`error`).
fn sign_in_refused(root: &Path, account: &str, error: &str) -> Notice {
    let dir = agent::account_dir(root, account);
    Notice::new(
        "sign_in_needed",
        json!({"account": account, "command": agent::sign_in_command(&dir), "then": agent::sign_in_then(&dir).unwrap_or_default(), "error": error}),
        format!(
            "The account \"{account}\" is not signed in to Claude Code (the agent said: {error}). Sign in once in a terminal: {}",
            sign_in_then_again(&dir)
        ),
    )
}

/// What kind of failure an agent that did not start had, for the window to say it in a short
/// sentence of the user's language before the raw error (`agent_did_not_start`'s args):
/// `exited` (with `code`, null when a signal ended it), `not_found` and `no_permission` (its
/// program could not be run), else `other`.
fn did_not_start_kind(e: &agent::AgentError) -> Map<String, Value> {
    let mut args = Map::new();
    let kind = match e {
        agent::AgentError::Exited { code, .. } => {
            args.insert("code".into(), json!(code));
            "exited"
        }
        agent::AgentError::Spawn(e) if e.kind() == std::io::ErrorKind::NotFound => "not_found",
        agent::AgentError::Spawn(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            "no_permission"
        }
        _ => "other",
    };
    args.insert("kind".into(), json!(kind));
    args
}

/// The first of `needs` ([`agent::setup`]) a chat must have before it starts: `claude` only
/// while its account is not signed in, then Node.js, then the adapter.
fn first_need(needs: &[agent::Need], signed_in: bool) -> Option<&agent::Need> {
    ["claude", "node", "adapter"]
        .into_iter()
        .filter(|w| *w != "claude" || !signed_in)
        .find_map(|w| needs.iter().find(|n| n.what == w))
}

/// What this computer still lacks for a chat with `account` to start, as the first notice to
/// say, in the order it is done: the `claude` command when the account is not signed in yet
/// (the sign-in command runs it; signed in, the adapter does with its bundled copy), Node.js,
/// then the adapter. Its command alone, not the next steps' ([`agent::setup`]: nothing with the
/// stand-in agent).
fn setup_needed(root: &Path, signed_in: bool) -> Option<Notice> {
    let needs = agent::setup(root);
    let need = first_need(&needs, signed_in)?;
    // A command is followed by spaces, never by a period: copied with one it breaks (npm reads
    // `@0.116.0.` as the version).
    let how = match (&need.command, need.url) {
        (Some(c), Some(u)) => format!("Install it as {u} says, or in a terminal: {c}{THEN_AGAIN}"),
        (Some(c), None) => format!("Install it in a terminal: {c}{THEN_AGAIN}"),
        (None, Some(u)) => then_again(&format!("Install it as {u} says")),
        (None, None) => then_again("Install it"),
    };
    let what = match need.what {
        "claude" => "Claude Code (the `claude` command) is not installed; signing in needs it.",
        "node" => "Node.js (`node`) was not found; Claude Code's adapter runs on it.",
        _ => "Claude Code's ACP adapter is not installed.",
    };
    let looked = need
        .looked
        .map(|l| format!(" Looked in: {l}."))
        .unwrap_or_default();
    Some(Notice::new(
        "setup_needed",
        json!({
            "what": need.what,
            "command": need.command.clone().unwrap_or_default(),
            "url": need.url.unwrap_or_default(),
            "looked": need.looked.unwrap_or_default(),
        }),
        format!("{what}{looked} {how}"),
    ))
}

/// A test with the stand-in agent sets this to "1" to have the sign-in looked at all the same
/// ([`sign_in_needed`]).
pub const TEST_SIGN_IN_ENV: &str = "FAUSTIAN_TEST_SIGN_IN";

/// The user's language, as the app that starts the hub gives it (`tr`, `en`): a new chat is named
/// in it, once, as it is kept (a chat named before keeps its name).
pub const LANG_ENV: &str = "FAUSTIAN_LANG";

/// Whether `lang` ([`LANG_ENV`], as the app gives it or as a locale names it) is Turkish.
fn turkish(lang: Option<&str>) -> bool {
    lang.is_some_and(|l| l.trim().to_ascii_lowercase().starts_with("tr"))
}

/// A new chat's name before its number in `lang` ([`LANG_ENV`]): `Sohbet` in Turkish, else
/// `Chat`.
fn chat_word(lang: Option<&str>) -> &'static str {
    if turkish(lang) { "Sohbet" } else { "Chat" }
}

/// The command that makes an agent of `tool` reconnect its MCP servers, as v2 sends it: Codex's
/// `/mcp reconnect`, Claude Code's `/mcp reconnect all`; another tool has none.
fn mcp_refresh_text(tool: &str) -> Option<&'static str> {
    match tool {
        "claude" => Some("/mcp reconnect all"),
        "codex" => Some("/mcp reconnect"),
        _ => None,
    }
}

/// The MCP refresh message's label in `lang` ([`LANG_ENV`]), v2's `mcpRefreshLabel`.
fn mcp_refresh_label(lang: Option<&str>) -> &'static str {
    if turkish(lang) {
        "MCP Yenileme"
    } else {
        "MCP Refresh"
    }
}

/// The accounts signed in now, by their ids.
fn signed_in(root: &Path) -> std::collections::BTreeSet<String> {
    agent::list_accounts(root)
        .iter()
        .filter(|r| r["signedIn"] == true)
        .filter_map(|r| Some(r["id"].as_str()?.to_string()))
        .collect()
}

/// The account a root with none has (`accounts.list`): Claude Code's, under its own name.
pub const DEFAULT_ACCOUNT: &str = "claude";

/// The fields of a tool's input that say what it would do (a command, a path, a URL …), in
/// the order v2 reads them (`extension/session.js`).
const INPUT_KEYS: &[&str] = &[
    "command",
    "Command",
    "CommandLine",
    "file_path",
    "filePath",
    "path",
    "Path",
    "AbsolutePath",
    "TargetFile",
    "pattern",
    "Pattern",
    "query",
    "Query",
    "url",
    "Url",
    "prompt",
    "Prompt",
];

/// A permission card's `detail`: the first of [`INPUT_KEYS`] in the tool's `rawInput` that is
/// text, else empty.
fn tool_detail(tool_call: &Value) -> String {
    INPUT_KEYS
        .iter()
        .find_map(|k| tool_call["rawInput"][*k].as_str())
        .unwrap_or("")
        .to_string()
}

/// Whether the chat's state says its agent is at work: starting, in a turn, or asking a question
/// of its own. A chat that only shows a card asking the user whether another agent may reach it
/// ([`team_ops::ask`]) is not: its agent is idle.
fn at_work_state(e: &Entry) -> bool {
    match e.chat.state.as_str() {
        "starting" | "running" => true,
        "permission" => e.session.busy || !e.session.perms.is_empty(),
        _ => false,
    }
}

/// Whether an open chat waits for the user: a permission question or a card asking them (v2's
/// `liveState` `permission`, which makes an item's `needsYou`).
fn waits_on_you(chat: &Chat) -> bool {
    !chat.closed && chat.state == "permission"
}

/// Answers the open permission questions "cancelled" (the turn stopped or ended) and marks
/// their items so.
fn cancel_perms(e: &mut Entry) {
    for (_, (perm, n)) in e.session.perms.drain() {
        if let Some(agent) = &e.session.agent {
            agent.answer_permission(perm, PermAnswer::Cancelled);
        }
        e.chat.update_item(n, |it| {
            it.insert("state".into(), json!("cancelled"));
        });
    }
    if e.chat.state == "permission" {
        e.chat
            .set_state(if e.session.busy { "running" } else { "idle" });
    }
}

/// Answers the chat's open permission question `item` with its `option` (of `kind`), decided by
/// `by`: "you" (`permission.answer`) or "auto" (the chat's automatic approval). The question
/// stays as a decided card in the chat, with who decided it.
fn decide_permission(e: &mut Entry, item: &str, option: &str, kind: &str, by: &str) {
    let Some((perm, n)) = e.session.perms.remove(item) else {
        return;
    };
    if let Some(agent) = &e.session.agent {
        agent.answer_permission(perm, PermAnswer::Selected(option.to_string()));
    }
    e.chat.update_item(n, |it| {
        it.insert("state".into(), json!("decided"));
        it.insert("chosenId".into(), json!(option));
        it.insert("decision".into(), json!(kind));
        it.insert("decidedBy".into(), json!(by));
    });
    if e.session.perms.is_empty() && e.chat.state == "permission" {
        e.chat.set_state("running");
    }
}

/// The chat's automatic approval (`chat.autoApprove`) for its open question `item`: answered with
/// its "allow once" option (`decidedBy: "auto"`). One with no such option is left for the user;
/// whether it was answered.
fn auto_allow(e: &mut Entry, item: &str) -> bool {
    let Some(&(_, n)) = e.session.perms.get(item) else {
        return false;
    };
    let once = e.chat.items[n]["options"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|o| o["kind"] == "allow_once")
        .and_then(|o| o["id"].as_str())
        .map(str::to_string);
    let Some(option) = once else {
        return false;
    };
    decide_permission(e, item, &option, "allow_once", "auto");
    true
}

/// An ACP `plan` update's entries as the plan item's: `{text, done}`.
fn plan_entries(update: &Value) -> Value {
    let entries: Vec<Value> = update["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            json!({
                "text": e["content"].as_str().unwrap_or(""),
                "done": e["status"] == "completed",
            })
        })
        .collect();
    Value::Array(entries)
}

/// An ACP `available_commands_update`'s commands as the meta's: `{name, description}`. Sign-in
/// commands are left out (as v2 does): accounts are signed in from the accounts list.
fn commands(update: &Value) -> Vec<Value> {
    update["availableCommands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let name = c["name"].as_str()?;
            let sign_in = name.eq_ignore_ascii_case("login") || name.eq_ignore_ascii_case("logout");
            (!sign_in).then(
                || json!({"name": name, "description": c["description"].as_str().unwrap_or("")}),
            )
        })
        .collect()
}

/// The subagent whose tool call this is, if it is one's (v2's rule): the one its parent tool
/// call handed a task to, the one it already belongs to, or the one whose session sent it.
fn tool_owner(s: &Session, tool_id: &str, u: &Value, from_sub: Option<&str>) -> Option<String> {
    let parent = u["_meta"]["claudeCode"]["parentToolUseId"].as_str();
    if let Some(sub) = parent.and_then(|p| s.task_ids.get(p)) {
        return Some(sub.clone());
    }
    s.nested
        .get(tool_id)
        .cloned()
        .or_else(|| from_sub.map(str::to_string))
}

/// The subagent item of session `sub`, made on first sight; its `n`.
fn subagent_item(e: &mut Entry, sub: &str) -> usize {
    if let Some(&n) = e.session.subs.get(sub) {
        return n;
    }
    e.chat.close_open();
    let (n, _) = e.chat.add_item(subagents::fresh(sub));
    e.session.subs.insert(sub.to_string(), n);
    n
}

/// Counts the chat's running subagents again (its row says how many).
fn count_subagents(e: &mut Entry) {
    let items = &e.chat.items;
    e.chat.subagents = e
        .session
        .subs
        .values()
        .filter(|&&n| items.get(n).is_some_and(subagents::running))
        .count();
}

/// A tool call's part of its agent's commands, for the chat's agent terminal (m8yolw,
/// [`crate::term::Terms::agent_show`]): what its adapter says in `_meta` (`terminal_info`: it is
/// a command; `terminal_output_delta`; `terminal_input`, Codex's, shown only; `terminal_exit`),
/// under the terminal id it gives (the tool call's own when none), with its command line (its
/// `rawInput`'s, else its item's input).
/// An update that says none of these, nor a command line, gives none.
fn agent_piece(e: &Entry, id: &str, u: &Value) -> Option<crate::term::AgentPiece> {
    let meta = &u["_meta"];
    let (info, exit) = (&meta["terminal_info"], &meta["terminal_exit"]);
    let text = crate::tools::terminal_text(u);
    let typed = meta["terminal_input"]["data"].as_str();
    let said = crate::tools::command_of(u);
    if !info.is_object() && !exit.is_object() && text.is_none() && typed.is_none() && said.is_none()
    {
        return None;
    }
    let term = [
        &info["terminal_id"],
        &exit["terminal_id"],
        &meta["terminal_output_delta"]["terminal_id"],
        &meta["terminal_output"]["terminal_id"],
        &meta["terminal_input"]["terminal_id"],
    ]
    .into_iter()
    .find_map(Value::as_str)
    .unwrap_or(id);
    let command = said
        .map(str::to_string)
        .or_else(|| {
            let n = *e.session.tools.get(id)?;
            e.chat.items.get(n)?["input"].as_str().map(str::to_string)
        })
        .unwrap_or_default();
    Some(crate::term::AgentPiece {
        id: term.to_string(),
        command,
        begins: info.is_object(),
        text: text.map(|t| match t {
            crate::tools::Said::More(t) | crate::tools::Said::Whole(t) => t.to_string(),
        }),
        whole: matches!(text, Some(crate::tools::Said::Whole(_))),
        input: typed.map(str::to_string),
        exit: exit.is_object().then(|| exit["exit_code"].as_i64()),
    })
}

/// Its tool calls still pending or in progress are over (a failed turn, an ended agent, a closed
/// chat): failed, as v2 ends them.
fn end_tools(e: &mut Entry) {
    let mut open: Vec<usize> = e
        .session
        .tools
        .values()
        .copied()
        .filter(|&n| {
            e.chat
                .items
                .get(n)
                .is_some_and(|i| i["status"] == "pending" || i["status"] == "in_progress")
        })
        .collect();
    open.sort_unstable();
    for n in open {
        e.chat.update_item(n, |i| {
            i.insert("status".into(), json!("failed"));
        });
    }
}

/// The agent's process ended: its subagents that still ran ended with it.
fn end_subagents(e: &mut Entry) {
    let running: Vec<usize> = e
        .session
        .subs
        .values()
        .copied()
        .filter(|&n| e.chat.items.get(n).is_some_and(subagents::running))
        .collect();
    for n in running {
        e.chat.update_item(n, subagents::end);
    }
    count_subagents(e);
}

/// Whether an agent can work in `folder`, and if not, why, in words the person who picked it
/// understands (with a code and args for their language, as a notice has): none given
/// (`folder_none`), not a full path (`folder_not_full_path`), not there (`folder_missing`),
/// unreachable (`folder_unreachable`), a file (`folder_is_file`), or not readable
/// (`folder_unreadable`).
pub fn check_folder(folder: &Path) -> Result<(), Notice> {
    let shown = folder.display();
    let f = json!({"folder": shown.to_string()});
    let with = |error: String| json!({"folder": shown.to_string(), "error": error});
    if folder.as_os_str().is_empty() {
        return Err(Notice::new(
            "folder_none",
            json!({}),
            "No folder was given for the agent to work in. Pick one.",
        ));
    }
    if !folder.is_absolute() {
        return Err(Notice::new(
            "folder_not_full_path",
            f,
            format!("The folder \"{shown}\" is not a full path. Pick the folder again."),
        ));
    }
    let denied = |e: &std::io::Error| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            "permission denied".to_string()
        } else {
            e.to_string()
        }
    };
    let meta = match std::fs::metadata(folder) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(Notice::new(
                "folder_missing",
                f,
                format!(
                    "The folder \"{shown}\" does not exist. Pick another one, or create it first."
                ),
            ));
        }
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err(Notice::new(
                "folder_unreachable",
                with(denied(&e)),
                format!(
                    "The folder \"{shown}\" cannot be reached: permission denied. Pick another one, or allow access to it."
                ),
            ));
        }
        Err(e) => {
            return Err(Notice::new(
                "folder_unreachable",
                with(e.to_string()),
                format!("The folder \"{shown}\" cannot be reached: {e}."),
            ));
        }
    };
    if !meta.is_dir() {
        return Err(Notice::new(
            "folder_is_file",
            f,
            format!("\"{shown}\" is a file, not a folder. Pick the folder it is in."),
        ));
    }
    if let Err(e) = std::fs::read_dir(folder) {
        let why = denied(&e);
        return Err(Notice::new(
            "folder_unreadable",
            with(why.clone()),
            format!(
                "The folder \"{shown}\" cannot be read: {why}. Pick another one, or allow access to it."
            ),
        ));
    }
    Ok(())
}

/// A setting `agent.start` asked for (`kind`: model, effort or mode), as the agent offers its
/// settings (`rows`): the option id and value to set, none when it is already so, or what the
/// chat is told instead (not offered, or a mode that acts without asking).
fn start_setting(
    rows: &[Value],
    kind: &str,
    value: &str,
) -> Result<Option<(String, String)>, Notice> {
    let row = rows.iter().find(|o| match kind {
        "model" => is_model_option(o),
        "effort" => !is_model_option(o) && is_level_option(o),
        _ => options::is_mode(o),
    });
    let Some(row) = row else {
        return Err(Notice::new(
            "setting_missing",
            json!({"kind": kind, "value": value}),
            format!("The agent has no {kind} setting, so {value:?} was not set."),
        ));
    };
    let current = row["currentName"]
        .as_str()
        .or(row["current"].as_str())
        .unwrap_or("");
    let offered = row["choices"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["value"] == value);
    if !offered {
        return Err(Notice::new(
            "setting_not_offered",
            json!({"kind": kind, "value": value, "current": current}),
            format!("{value:?} is not a {kind} the agent offers; the chat starts on {current}."),
        ));
    }
    if kind == "mode" && options::is_automatic(row, value) {
        return Err(Notice::new(
            "setting_auto_mode",
            json!({"value": value, "current": current}),
            format!(
                "The mode {value:?} acts without asking, so the chat starts in {current}; choose \
                 it in the chat's settings."
            ),
        ));
    }
    if row["current"] == value {
        return Ok(None);
    }
    let id = row["id"].as_str().unwrap_or("").to_string();
    Ok(Some((id, value.to_string())))
}

/// A model setting (v2's rule): category "model", or no category and "model" in its id.
fn is_model_option(o: &Value) -> bool {
    let id = o["id"].as_str().unwrap_or("").to_lowercase();
    o["category"] == "model"
        || (o["category"].as_str().unwrap_or("").is_empty() && id.contains("model"))
}

/// An effort setting (v2's rule): category "thought_level", or thought, effort or reason in its
/// category or id.
fn is_level_option(o: &Value) -> bool {
    let both = format!(
        "{} {}",
        o["category"].as_str().unwrap_or(""),
        o["id"].as_str().unwrap_or("")
    )
    .to_lowercase();
    o["category"] == "thought_level"
        || ["thought", "effort", "reason"]
            .iter()
            .any(|w| both.contains(w))
}

/// A turn's notice (`turn_failed`, `turn_ended`), or, when the turn stopped at the account's
/// usage limit, `usage_limit {resetsAt, error}` in its place: when it opens again (ms; null when
/// the agent did not say) and the agent's own words (`error`, the turn's error or its last
/// answer), so the window can say it in the user's words without the agent's raw
/// "…|1767225600"; its English text says the limit and the time.
fn at_the_limit(chat: &Chat, n: Notice, error: &str) -> Notice {
    if chat.stop != Some("limit") {
        return n;
    }
    let args = json!({"resetsAt": chat.resets_at, "error": error});
    let when = chat
        .resets_at
        .and_then(|ms| Timestamp::from_millisecond(ms).ok())
        .map(|t| {
            t.to_zoned(jiff::tz::TimeZone::system())
                .strftime("%Y-%m-%d %H:%M")
                .to_string()
        });
    let text = match when {
        Some(w) => format!("The account's usage limit is reached; it opens again at {w}."),
        None => "The account's usage limit is reached.".to_string(),
    };
    Notice::new("usage_limit", args, text)
}

/// The least time between two `accounts.changed` for what agents said of rate limits: a turn's
/// usage updates come one after another.
const RATE_TELL_GAP: Duration = Duration::from_secs(2);

/// How long a stopped turn waits for its agent to end it (`chat.stop`, ACP `session/cancel`)
/// before the hub gives it up and the chat is free again ([`Hub::give_up_turn`]): v2's 5 s
/// (session.js `cancel`). A constant until the limit registry (0zx3k0) has it.
pub const STOP_GRACE: Duration = Duration::from_secs(5);

/// [`Hub::rate_heard`]'s clock.
#[derive(Default)]
struct RateTold {
    last: Option<tokio::time::Instant>,
    due: bool,
}

/// Keeps what the chat's agent said of its account's rate limit; whether it says something new
/// (anything but when it was said).
/// By account, then by usage window (`win5h`, `winWeek/Opus`…): the period (its reset, ms) and
/// the highest share of `accounts.quotaWarn` told in it.
type QuotaTold = HashMap<String, HashMap<String, (i64, i64)>>;

/// Whether a warning at share `at` is at the last of `shares` (accounts.quotaWarn's): the highest
/// of two or more, near the limit; the lower, or the only one, is high use.
fn quota_last(at: i64, shares: &[i64]) -> bool {
    shares.len() > 1 && shares.iter().max() == Some(&at)
}

/// A quota warning's words, the same as the chat pane's (Uşak 93's): "The "Work" account, usage
/// is high: 82% of the 5-hour limit is used. Resets 2027-12-31 10:00 UTC." At the last share
/// ([`quota_last`]), "near the limit".
fn quota_words(label: &str, w: &Value, shares: &[i64]) -> String {
    let window = match (w["name"].as_str(), w["group"].as_str()) {
        (Some("win5h"), None) => "5-hour".to_string(),
        (Some("win5h"), Some(g)) => format!("5-hour ({g})"),
        (_, Some(g)) => format!("weekly ({g})"),
        _ => "weekly".to_string(),
    };
    let level = if quota_last(w["at"].as_i64().unwrap_or(0), shares) {
        "near the limit"
    } else {
        "usage is high"
    };
    let mut words = format!(
        "The \"{label}\" account, {level}: {}% of the {window} limit is used.",
        w["percent"]
    );
    if let Some(at) = w["resetsAt"]
        .as_i64()
        .filter(|ms| *ms > 0)
        .and_then(|ms| Timestamp::from_millisecond(ms).ok())
    {
        words.push_str(&format!(" Resets {} UTC.", at.strftime("%Y-%m-%d %H:%M")));
    }
    words
}

fn said_rate(e: &mut Entry, rl: Value) -> bool {
    let bare = |v: &Value| {
        let mut v = v.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("seenAt");
        }
        v
    };
    let new = e
        .chat
        .rate_limit
        .as_ref()
        .is_none_or(|old| bare(old) != bare(&rl));
    e.chat.rate_limit = Some(rl);
    new
}

/// A turn ended on `error` (or its agent's last words; `data`, its error's data): on the usage
/// limit, or cut off. The limit's reset from what Claude Code said of it when it says one, else
/// from the words. Whether it said something new of the account's rate limit.
fn stopped_by(e: &mut Entry, error: &str, data: &Value) -> bool {
    let now = Timestamp::now();
    let said = limit::rate_limit(&data["rateLimit"], now);
    let new = said.clone().is_some_and(|rl| said_rate(e, rl));
    if data["errorKind"] == "rate_limit" || limit::is_limit_error(error) {
        let at = said
            .and_then(|rl| rl["resetsAt"].as_i64())
            .or_else(|| limit::resets_at(error, now));
        e.chat.set_stop("limit", at);
    } else {
        e.chat.set_stop("interrupted", None);
    }
    new
}

/// A turn is over: the chat is idle again (unless it failed); `true`: send the next message.
fn end_turn(e: &mut Entry) -> bool {
    e.session.busy = false;
    if e.chat.state != "failed" {
        e.chat.set_state("idle");
    }
    true
}

/// Takes the waiting message at `args`' `index` out of `e`'s queue (with `text`, only if it is
/// still the one there; it may have been sent meanwhile): its place and its text.
fn take_waiting(
    e: &mut Entry,
    op: &str,
    args: &Map<String, Value>,
) -> Result<(usize, Waiting), HubError> {
    let index = args
        .get("index")
        .and_then(Value::as_u64)
        .ok_or_else(|| bad(format!("{op} needs index")))? as usize;
    let Some(there) = e.session.queue.get(index).map(|w| w.text.clone()) else {
        return Err(HubError::new(
            ErrorCode::NotFound,
            format!("no waiting message {index}: {} wait", e.session.queue.len()),
        ));
    };
    if args
        .get("text")
        .and_then(Value::as_str)
        .is_some_and(|w| w != there)
    {
        return Err(HubError::new(
            ErrorCode::NotFound,
            "that message is no longer waiting (it may have been sent)",
        ));
    }
    let taken = e.session.queue.remove(index).expect("there");
    set_waiting(e);
    Ok((index, taken))
}

/// The meta's `queued`: the messages waiting now, how many of them at the front are held, how
/// many attachments each has (`queuedAttachments`), and which `chat.steer` takes into a running
/// turn (`queuedSteerable`), and which another agent sent (`queuedFrom`).
fn set_waiting(e: &mut Entry) {
    let waiting = e.session.queue.iter().map(|w| w.text.clone()).collect();
    let held = e.session.queue.iter().take_while(|w| w.held).count();
    let attachments = e
        .session
        .queue
        .iter()
        .map(|w| w.attachments.clone())
        .collect();
    let steerable = e.session.queue.iter().map(Waiting::steerable).collect();
    let from = e
        .session
        .queue
        .iter()
        .map(|w| {
            w.from
                .as_ref()
                .map(|f| json!({"chat": f.key, "name": f.name}))
        })
        .collect();
    e.chat
        .set_queued(waiting, held, attachments, steerable, from);
}

/// A message the agent did not take into its turn waits at `index` again.
fn put_back(e: &mut Entry, waiting: Waiting, index: usize) {
    let at = index.min(e.session.queue.len());
    e.session.queue.insert(at, waiting);
    set_waiting(e);
}

/// Whether a message waits that goes by itself (not a held one).
fn has_waiting(s: &Session) -> bool {
    s.queue.iter().any(|w| !w.held)
}

/// A refusal of a message's attachments ([`crate::attach`]) as the hub's error: its code and
/// args, FAILED when the hub could not keep one.
fn attach_refused(n: Notice) -> HubError {
    let code = if crate::attach::failed(n.code) {
        ErrorCode::Failed
    } else {
        ErrorCode::BadArgs
    };
    refused(code, n)
}

/// A waiting message goes to the agent now: its user item, unless it had one.
fn show_waiting(e: &mut Entry, w: &Waiting) {
    if w.shown {
        return;
    }
    match &w.from {
        // Another agent's: it says whose.
        Some(f) => {
            let mut item = Map::new();
            item.insert("kind".into(), json!("user"));
            item.insert("text".into(), json!(w.text));
            item.insert("label".into(), json!(f.name));
            item.insert("from".into(), json!(f.key));
            e.chat.add_item(item);
            e.chat.keep();
        }
        None => match &w.label {
            Some(label) => add_labelled(&mut e.chat, &w.text, label, &w.attachments),
            None => {
                e.chat.add_with("user", &w.text, &w.attachments);
            }
        },
    }
}

/// A steered message, taken into the running turn: its user item now, between the agent's
/// words, which stay one text ([`Chat::interject`]).
fn show_joining(e: &mut Entry, w: &Waiting) {
    let from = e.chat.interject();
    show_waiting(e, w);
    e.chat.joined_since(from);
}

/// How long an agent may take to start (spawn, `initialize`, the session): 120 s, or
/// `FAUSTIAN_AGENT_START_MS`.
fn start_limit() -> Duration {
    std::env::var("FAUSTIAN_AGENT_START_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map_or(Duration::from_secs(120), Duration::from_millis)
}

/// The folder whose code folders `places.list` looks through: `FAUSTIAN_PLACES_HOME` when set
/// (empty: none); else the user's `home`, only when the hub's data `root` is the user's own
/// (`~/.faustian-preview` or `~/.faustian`) and no stand-in agent runs. A test or a driven app
/// (a scratch data root, the stand-in agent) so never reads, nor starts an agent in, the user's
/// real folders: it looks only where the variable points, a scratch home.
fn places_home(home: Option<&Path>, root: &Path) -> Option<std::path::PathBuf> {
    if let Some(h) = std::env::var_os("FAUSTIAN_PLACES_HOME") {
        return (!h.is_empty()).then(|| h.into());
    }
    if std::env::var_os(agent::TEST_ACP_ENV).is_some_and(|v| !v.is_empty()) {
        return None;
    }
    let home = home?;
    let same = |a: &Path, b: &Path| {
        a == b
            || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
    };
    [".faustian-preview", ".faustian"]
        .iter()
        .any(|d| same(root, &home.join(d)))
        .then(|| home.to_path_buf())
}

/// What follows a command to paste in a notice: spaces, then "Then send your message again."
/// (a period right after the command would be copied with it).
const THEN_AGAIN: &str = "   Then send your message again.";

/// A notice of a start that failed (`setup_needed`, `sign_in_needed`, `agent_did_not_start`,
/// `agent_too_slow`) says in `queued` whether the chat's message waits (it reached no agent).
/// One that waits goes once the agent starts, so its text says that in place of "Then send
/// your message again.": by itself once the step is done (an install or a sign-in, which the
/// hub sees: [`Hub::setup_seen`], [`Hub::accounts_seen`]), else once the agent starts again.
fn waiting_said(mut n: Notice, queued: bool) -> Notice {
    let by_itself = match n.code {
        "setup_needed" | "sign_in_needed" => true,
        "agent_did_not_start" | "agent_too_slow" => false,
        _ => return n,
    };
    n.args["queued"] = json!(queued);
    if queued && let Some(t) = n.text.strip_suffix("Then send your message again.") {
        let tail = if by_itself {
            "Your message waits and goes by itself once that is done."
        } else {
            "Your message waits and goes once the agent starts."
        };
        n.text = format!("{t}{tail}");
    }
    n
}

/// `text` as a sentence, then "Then send your message again."
fn then_again(text: &str) -> String {
    let t = text.trim_end();
    let stop = if t.ends_with('.') { "" } else { "." };
    format!("{t}{stop} Then send your message again.")
}

/// What to do when the agent itself would not start or answer.
fn reinstall_hint(root: &Path) -> String {
    format!(
        "If it keeps happening, reinstall Claude Code's adapter: {}{THEN_AGAIN}",
        agent::install_hint(root)
    )
}

/// What to do when the agent started but could not open a session (a sign-in that expired, say).
/// A turn the agent failed with ACP's `authRequired`: the account's sign-in ended (it expired,
/// or the account was signed out); how to sign in again, and to send the message again then.
fn sign_in_again(root: &Path, account: &str, error: &str) -> Notice {
    let dir = agent::account_dir(root, account);
    Notice::new(
        "sign_in_again",
        json!({"account": account, "command": agent::sign_in_command(&dir), "then": agent::sign_in_then(&dir).unwrap_or_default(), "error": error}),
        format!(
            "The account \"{account}\" is no longer signed in to Claude Code. Sign in again in a terminal: {}",
            sign_in_then_again(&dir)
        ),
    )
}

fn session_hint(root: &Path, account: &str) -> String {
    format!(
        "If the account's sign-in expired, sign in again in a terminal: {}",
        sign_in_then_again(&agent::account_dir(root, account))
    )
}

/// The sign-in's command, what to type in it where it is needed ([`agent::sign_in_then`]), then
/// "Then send your message again.": after spaces when the command is last, so no period is
/// copied with it.
fn sign_in_then_again(dir: &Path) -> String {
    let hint = agent::sign_in_hint(dir);
    if agent::sign_in_then(dir).is_some() {
        then_again(&hint)
    } else {
        format!("{hint}{THEN_AGAIN}")
    }
}

/// A nickname argument: trimmed, `None` when absent or empty, refused over 200 characters.
fn nickname_arg(v: Option<&str>) -> Result<Option<&str>, HubError> {
    let n = v.map(str::trim).filter(|n| !n.is_empty());
    if n.is_some_and(|n| n.chars().count() > 200) {
        return Err(refused(
            ErrorCode::BadArgs,
            Notice::new(
                "nickname_too_long",
                json!({"max": 200}),
                "nickname is longer than 200 characters",
            ),
        ));
    }
    Ok(n)
}

/// A team refusal said on the hub's own socket, as [`refused`] says one: its text, and its code
/// and arguments in `detail`.
fn notice_error(n: Notice) -> HubError {
    let code = match n.code {
        "team_auto_mode" => ErrorCode::Refused,
        "team_option_failed" | "team_not_running" | "team_closed" => ErrorCode::Failed,
        _ => ErrorCode::BadArgs,
    };
    refused(code, n)
}

/// Automatic approval asked of anyone but the app's own connection.
/// The owner's work is the proven window's only (plan/19-pencere-kaniti-tr.md §3): the
/// connection of the app that started the hub, role `ui` with the window key's proof. A `ui`
/// that only read the cookie (an agent with a shell can), the CLI and every other client are
/// refused `proven_window_only` for `op` ([`proven_window_only`]).
fn proven_window(conn: &Conn, op: &str) -> Result<(), HubError> {
    if conn.role() == Role::Ui && conn.proven_ui() {
        return Ok(());
    }
    Err(refused(ErrorCode::Refused, proven_window_only(op)))
}

/// An item's decision, the owner's (vcr45a, plan/19-pencere-kaniti-tr.md §3): accepting,
/// reopening and dropping it, by its own op or by `item.setStatus` to that status. Any other
/// status (done, toReview, running, todo) decides nothing and stays open to the CLI. An agent's
/// own ways (its team tools, its `ITEM:` lines) keep their own rules.
pub(crate) fn owner_decision(op: &str, args: &Map<String, Value>) -> bool {
    match op {
        "item.accept" | "item.reopen" | "item.drop" => true,
        "item.setStatus" => matches!(
            args.get("status").and_then(Value::as_str),
            Some("accepted" | "reopened" | "dropped")
        ),
        _ => false,
    }
}

/// A server's key argument (`key`), as `mcpServers.list` gives it; else `mcp_unknown_key`.
fn mcp_key_arg(args: &Map<String, Value>) -> Result<String, HubError> {
    let key = args.get("key").and_then(Value::as_str).unwrap_or("");
    if crate::mcp::servers::is_key(key) {
        Ok(key.to_string())
    } else {
        Err(mcp_bad(
            "mcp_unknown_key",
            "Not an MCP server's key (mcpServers.list's key).",
        ))
    }
}

/// [`mcp_key_arg`] of a server added in Faustian: one from elsewhere is `mcp_not_own {key}`.
fn mcp_own_key_arg(args: &Map<String, Value>) -> Result<String, HubError> {
    let key = mcp_key_arg(args)?;
    if key.starts_with("faustian:") {
        return Ok(key);
    }
    Err(refused(
        ErrorCode::Refused,
        Notice::new(
            "mcp_not_own",
            json!({"key": key}),
            "Only a server added in Faustian is changed or taken away here; turn this one off, or change it in its own file.",
        ),
    ))
}

/// A bad MCP server argument: its code and words.
fn mcp_bad(code: &'static str, text: &str) -> HubError {
    refused(ErrorCode::BadArgs, Notice::new(code, json!({}), text))
}

fn mcp_nothing_set() -> HubError {
    mcp_bad(
        "mcp_nothing_set",
        "Say what to change: enabled, accounts, sourceAccounts or onlyChats; for an edit, command, args, env, url, headers or what to unset.",
    )
}

/// A server that cannot be added ([`crate::mcp::servers::added`]), in its words.
fn mcp_unfit(why: crate::mcp::servers::Unfit) -> HubError {
    use crate::mcp::servers::Unfit;
    let text = match why {
        Unfit::Name => "A server's name is letters, digits, _, . and - only.",
        Unfit::Command => "Write the command that starts the server.",
        Unfit::Url => "Write an address starting with http:// or https://.",
        Unfit::Scope => "A project's folder is a whole path.",
    };
    mcp_bad(why.code(), text)
}

/// A server not changed in place ([`crate::mcp::servers::edited`]), in its words.
fn mcp_unchanged(why: crate::mcp::servers::Unchanged) -> HubError {
    use crate::mcp::servers::Unchanged;
    match why {
        Unchanged::NotThere => mcp_bad(
            "mcp_unknown_key",
            "No server added in Faustian has this key (mcpServers.list's key).",
        ),
        Unchanged::Nothing => mcp_nothing_set(),
        Unchanged::Unfit(u) => mcp_unfit(u),
    }
}

/// The home whose MCP settings the hub reads ([`crate::mcp::servers`]): the user's, when the
/// root is one of its Faustian folders (`~/.faustian-preview`, `~/.faustian`), or a home inside
/// the root (a test's hub, [`faustian_hub_client::HubProgram::own_home`]). Any other root reads
/// nothing of a home, so a hub started on a scratch root never opens the user's own files.
fn servers_home(home: Option<&Path>, root: &Path) -> Option<PathBuf> {
    let home = home?;
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (h, r) = (real(home), real(root));
    let own = [".faustian-preview", ".faustian"]
        .iter()
        .any(|d| root == home.join(d) || r == h.join(d));
    (own || home.starts_with(root) || h.starts_with(&r)).then(|| home.to_path_buf())
}

/// [`Hub::mcp_servers_list`]'s rows: every server for `folders` (each once, and the folders
/// above each up to the home), with the accounts in `root`.
fn mcp_servers_rows(root: &Path, folders: &[String]) -> Vec<Value> {
    use crate::mcp::servers;
    let home = servers_home(places::home().as_deref(), root);
    let mut looked: Vec<PathBuf> = Vec::new();
    for f in folders {
        for d in servers::folders_up(Path::new(f), home.as_deref()) {
            if !looked.contains(&d) {
                looked.push(d);
            }
        }
    }
    let places = servers::Places {
        home: home.as_deref(),
        root,
    };
    let env = |k: &str| std::env::var(k).ok();
    let list = servers::all(&places, &looked, &servers::read_file, &env);
    let entries = crate::accounts::entries(root);
    let mut ids: Vec<String> = std::fs::read_dir(root.join("accounts"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| std::fs::metadata(e.path()).is_ok_and(|m| m.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    ids.sort();
    let mut accounts: Vec<(servers::Account, Vec<&'static str>)> = ids
        .iter()
        .map(|id| servers_account(root, &entries, id, true, home.as_deref()))
        .collect();
    // A tool with one sign-in for the computer (Antigravity) has a card and no folder.
    for e in &entries {
        let (Some(id), Some(tool)) = (e["id"].as_str(), e["tool"].as_str()) else {
            continue;
        };
        if faustian_agent::tool(tool).is_some_and(|t| t.env.is_none())
            && !ids.iter().any(|i| i == id)
        {
            accounts.push(servers_account(root, &entries, id, false, home.as_deref()));
        }
    }
    let dirs: Vec<PathBuf> = agent::program_path()
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    list.iter()
        .map(|s| servers::row(s, &accounts, &dirs, home.as_deref()))
        .collect()
}

/// An account as [`crate::mcp::servers`] takes it, with the sources its tool reads by itself
/// ([`crate::mcp::servers::native`]): of its folder when it has one (`folder`), else of the home.
fn servers_account(
    root: &Path,
    entries: &[Value],
    id: &str,
    folder: bool,
    home: Option<&Path>,
) -> (crate::mcp::servers::Account, Vec<&'static str>) {
    use crate::mcp::servers;
    let a = servers::Account {
        id: id.to_string(),
        tool: crate::accounts::tool_of(entries, id).id.to_string(),
        is_default: entries
            .iter()
            .any(|e| e["id"].as_str() == Some(id) && e["isDefault"] == true),
    };
    let dir = folder.then(|| agent::account_dir(root, id));
    let n = servers::native(&a, dir.as_deref(), home);
    (a, n)
}

/// What the servers of a chat of `account` in `folder` are picked from: every server found for
/// its folder and the folders above it up to the home, with the choices; its account, the
/// sources its tool reads by itself, the program folders and the home. It opens files: called
/// off the hub's own threads.
struct Found {
    list: Vec<crate::mcp::servers::Server>,
    account: crate::mcp::servers::Account,
    native: Vec<&'static str>,
    dirs: Vec<PathBuf>,
    home: Option<PathBuf>,
}

fn chat_found(root: &Path, account: &str, folder: &str) -> Found {
    use crate::mcp::servers;
    let home = servers_home(places::home().as_deref(), root);
    let looked = servers::folders_up(Path::new(folder), home.as_deref());
    let places = servers::Places {
        home: home.as_deref(),
        root,
    };
    let env = |k: &str| std::env::var(k).ok();
    let list = servers::all(&places, &looked, &servers::read_file, &env);
    let entries = crate::accounts::entries(root);
    let tool = crate::accounts::tool_of(&entries, account);
    let (a, native) = servers_account(root, &entries, account, tool.env.is_some(), home.as_deref());
    let dirs: Vec<PathBuf> = agent::program_path()
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    Found {
        list,
        account: a,
        native,
        dirs,
        home,
    }
}

/// The MCP servers a new chat of `account` in `folder` is given ([`crate::mcp::servers::pick`]):
/// every server found ([`chat_found`]), as the choices and the chat's own (`chosen`) say, less
/// those its tool reads by itself and those whose command is not found. It opens files: called
/// off the hub's own threads.
fn chat_servers(
    root: &Path,
    account: &str,
    folder: &str,
    caps: crate::mcp::servers::Caps,
    chosen: &crate::mcp::servers::Chosen,
) -> crate::mcp::servers::Given {
    let f = chat_found(root, account, folder);
    crate::mcp::servers::pick(
        &f.list,
        &f.account,
        Path::new(folder),
        caps,
        &f.native,
        &f.dirs,
        chosen,
    )
}

/// The hub's log line for what a chat is given ([`Hub::session_servers`]): its key, the servers'
/// names and those left out for a missing command. Names only, never a command, an address or a
/// value of theirs.
fn given_line(key: &str, given: &crate::mcp::servers::Given) -> String {
    let mut line = format!("faustiand: mcp given {key}: {}", given.names().join(", "));
    if !given.skipped.is_empty() {
        line.push_str(&format!("; missing command: {}", given.skipped.join(", ")));
    }
    line
}

/// [`proven_window`]'s refusal, in the hub's language ([`LANG_ENV`]): the CLI says the message
/// as it is.
fn proven_window_only(op: &str) -> Notice {
    let text = if turkish(std::env::var(LANG_ENV).ok().as_deref()) {
        "Bunu yalnız hub'ı başlatan Faustian penceresi yapabilir. Faustian penceresinden \
         onaylayın."
    } else {
        "Only the Faustian window that started the hub may do this. Approve it in the Faustian \
         window."
    };
    Notice::new("proven_window_only", json!({"op": op}), text)
}

/// [`Hub::agent_gate`]'s refusal, in the hub's language ([`LANG_ENV`]): an agent's process
/// (`agent_tree`), or one whose process could not be told (`origin_unknown`).
fn tree_refusal(op: &str, rules: crate::tree::Rules) -> Notice {
    let tr = turkish(std::env::var(LANG_ENV).ok().as_deref());
    match rules {
        crate::tree::Rules::Agent(chat) => {
            let text = if tr {
                format!(
                    "Bu bağlantı bir ajanın süreç ağacından geliyor; ajan {op} yapamaz. Ajan \
                     bunu kendi araçlarıyla (team) yapar. Komutu ajanın açtığı bir kabukta siz \
                     çalıştırdıysanız kendi terminalinizden ya da Faustian penceresinden yapın."
                )
            } else {
                format!(
                    "This connection comes from an agent's process tree; an agent may not do \
                     {op} here. An agent does this with its own (team) tools. If you ran this in \
                     a shell an agent opened, do it from your own terminal or the Faustian \
                     window."
                )
            };
            Notice::new("agent_tree", json!({"op": op, "chat": chat}), text)
        }
        _ => {
            let text = if tr {
                format!(
                    "Bu bağlantının süreci belirlenemedi; ajan kuralları uygulandı, {op} \
                     yapılamaz. Yeniden deneyin."
                )
            } else {
                format!(
                    "This connection's process could not be determined, so the agent's rules \
                     apply and {op} is not allowed. Try again."
                )
            };
            Notice::new("origin_unknown", json!({"op": op}), text)
        }
    }
}

fn bad(msg: impl Into<String>) -> HubError {
    HubError::new(ErrorCode::BadArgs, msg)
}

/// A refusal the window can say in the user's language: `n`'s English text as the message, and
/// its code and args as the error's `detail` (`{code, args}`, as a notice has them).
/// Who changes a limit, from where and how it was approved: a line of the limit history's words
/// ([`crate::limits::history`]).
#[derive(Clone, Copy)]
pub(super) struct LimitBy {
    pub(super) who: &'static str,
    pub(super) from: &'static str,
    pub(super) approval: &'static str,
    /// The op of an owner's connection that is not the proven window: it loosens no protective
    /// or security row (plan/19 §3); `None` when it may.
    pub(super) unproven: Option<&'static str>,
}

impl LimitBy {
    /// The owner, from the app, the CLI or a client: the connection's role. Only the proven
    /// window loosens a protective or security row with `op`.
    fn owner(conn: &Conn, op: &'static str) -> Self {
        use crate::limits::history;
        let role = serde_json::to_value(conn.role()).unwrap_or_default();
        LimitBy {
            who: "owner",
            from: role
                .as_str()
                .and_then(|r| history::word_of(history::FROM, r))
                .unwrap_or("client"),
            approval: "owner",
            unproven: proven_window(conn, op).is_err().then_some(op),
        }
    }

    /// An agent, from its MCP tool, approved as `approval` (`card`, or `none` for a neutral row).
    pub(super) fn agent(approval: &'static str) -> Self {
        LimitBy {
            who: "agent",
            from: "mcp",
            approval,
            unproven: None,
        }
    }
}

/// Sets `key` in `next` as `args` say (`limits.set`'s and `set_limit`'s: one of `value`,
/// `values` or `choice`): the registry's refusal, or what the arguments lack.
pub(super) fn limit_args(
    next: &mut crate::limits::MemLimits,
    key: &str,
    args: &Map<String, Value>,
) -> Result<Result<(), crate::limits::LimitError>, HubError> {
    let given: Vec<&str> = ["value", "values", "choice"]
        .into_iter()
        .filter(|a| args.get(*a).is_some_and(|v| !v.is_null()))
        .collect();
    Ok(match given.as_slice() {
        ["value"] => {
            let v = args["value"]
                .as_i64()
                .ok_or_else(|| bad("limits.set's value is a whole number"))?;
            next.set(key, v)
        }
        ["values"] => {
            let list = args["values"]
                .as_array()
                .and_then(|a| a.iter().map(Value::as_i64).collect::<Option<Vec<_>>>())
                .ok_or_else(|| bad("limits.set's values are whole numbers"))?;
            next.set_list(key, list)
        }
        ["choice"] => {
            let word = args["choice"]
                .as_str()
                .ok_or_else(|| bad("limits.set's choice is a word"))?;
            next.set_choice(key, word)
        }
        _ => return Err(bad("limits.set takes one of value, values or choice")),
    })
}

/// Neither docker nor podman is installed (`docker.*`).
fn docker_not_found() -> HubError {
    refused(
        ErrorCode::Refused,
        Notice::new(
            "docker_not_found",
            json!({}),
            "neither docker nor podman is installed",
        ),
    )
}

/// Whether `s` is a plain container name or id (`docker.shell`): a letter or digit first, then
/// letters, digits, `_`, `.` and `-` (a user may also have `:`, for its group), at most 128.
fn docker_name(s: &str, user: bool) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.len() <= 128
        && chars.all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c) || (user && c == ':'))
}

fn refused(code: ErrorCode, n: Notice) -> HubError {
    let mut e = HubError::new(code, n.text);
    e.detail = json!({"code": n.code, "args": n.args}).as_object().cloned();
    e
}

/// The reach file could not be written: why, as the window can say it.
fn reach_save_error(e: crate::reach_file::SaveError) -> HubError {
    match e {
        crate::reach_file::SaveError::Unreadable(why) => refused(
            ErrorCode::Failed,
            Notice::new(
                "reach_file_unreadable",
                json!({"error": why}),
                format!(
                    "The setting's file (reach.json) cannot be read, so it is left as it is: {why}. Until it is fixed or removed, the user is asked before an agent reaches a chat outside its work."
                ),
            ),
        ),
        crate::reach_file::SaveError::Io(e) => refused(
            ErrorCode::Failed,
            Notice::new(
                "reach_save_failed",
                json!({"error": e.to_string()}),
                format!("The setting could not be saved: {e}."),
            ),
        ),
    }
}

/// Another chat already has `nickname`.
fn nickname_taken(nickname: &str) -> HubError {
    refused(
        ErrorCode::Conflict,
        Notice::new(
            "nickname_taken",
            json!({"nickname": nickname}),
            format!("another chat is named {nickname:?}"),
        ),
    )
}

impl Hub {
    /// `tree`: made before the hub takes any connection or starts any agent ([`Tree::take`]).
    ///
    /// [`Tree::take`]: crate::tree::Tree::take
    pub fn new(
        root: &Path,
        epoch: u64,
        stop: watch::Sender<bool>,
        test_ops: bool,
        say: Say,
        tree: crate::tree::Tree,
    ) -> Arc<Hub> {
        let (limits, unread) = crate::limits::load(root);
        if let Some(why) = unread {
            say(
                "limits.unread",
                json!({"file": crate::limits::FILE, "error": why}),
            );
        }
        tree.say_check(crate::limits::tree_check(&limits));
        Arc::new_cyclic(|me| Hub {
            root: root.to_path_buf(),
            epoch,
            chat_word: chat_word(std::env::var(LANG_ENV).ok().as_deref()),
            chats: Mutex::new(BTreeMap::new()),
            next_chat: AtomicU64::new(0),
            next_sub: AtomicU64::new(0),
            next_steer: AtomicU64::new(0),
            stop,
            me: me.clone(),
            test_ops,
            say,
            tree,
            store: crate::store::Store::new(root),
            server: std::sync::OnceLock::new(),
            team_address: std::sync::OnceLock::new(),
            mcp_port: std::sync::OnceLock::new(),
            headless: AtomicBool::new(false),
            clients: crate::mcp::clients::Clients::load(root),
            team: Mutex::new(team_ops::State::default()),
            reach: Mutex::new(team_ops::ask::ReachNow::new(crate::reach_file::load(root))),
            conns: Mutex::new(HashMap::new()),
            events: Mutex::new(crate::events::Events::new(epoch)),
            terms: {
                let (me, me_too, me_signed) = (me.clone(), me.clone(), me.clone());
                // A sign-in's end is seen on the terminal's own thread.
                let rt = tokio::runtime::Handle::try_current().ok();
                crate::term::Terms::new(
                    faustian_agent::program_path(),
                    faustian_link::discover::home_from_env(),
                    Arc::new(move || {
                        if let Some(hub) = me.upgrade() {
                            hub.poke();
                        }
                    }),
                    // The app's windows get the list (`term.list` on events.subscribe).
                    Arc::new(move || {
                        if let Some(hub) = me_too.upgrade() {
                            let rows = hub.terms.rows();
                            hub.events.lock().unwrap().terms(rows);
                        }
                    }),
                )
                .on_signed_in(Arc::new(move |account| {
                    if let (Some(hub), Some(rt)) = (me_signed.upgrade(), rt.as_ref()) {
                        let account = account.to_string();
                        rt.spawn(async move { hub.signed_in_in_terminal(account).await });
                    }
                }))
            },
            owner: Mutex::default(),
            saving: Mutex::new(()),
            save_wanted: Arc::new(tokio::sync::Notify::new()),
            changed: tokio::sync::Notify::new(),
            wakes: AtomicU64::new(0),
            sleeper_on: AtomicBool::new(false),
            sleep_samples: Mutex::new(HashMap::new()),
            signed_in: Mutex::new(signed_in(root)),
            item_chats: Mutex::new(HashMap::new()),
            item_asking: Mutex::new(std::collections::HashSet::new()),
            finished: Mutex::new(finished::Finished::default()),
            accounts_told: Mutex::new(None),
            rate_told: Mutex::new(RateTold::default()),
            rate_reset: Mutex::new(None),
            renewals: Mutex::new(HashMap::new()),
            limits: Mutex::new(limits),
            start_gate: Mutex::new(()),
            quota_told: Mutex::default(),
            clock_skew: std::sync::atomic::AtomicI64::new(0),
            auth: Mutex::new(BTreeMap::new()),
            listening: watch::channel(true).0,
            stop_answered: watch::channel(false).0,
            projects_watch: Mutex::new(ProjectsWatch::default()),
            projects_seq: crate::projects::Seqs::default(),
            item_counts: crate::projects::agent::Counts::default(),
        })
    }

    /// The watch of the projects' files ([`crate::projects::watch`]): the daemon gives it once,
    /// then the home's projects are watched.
    pub fn set_projects_watch(&self, watch: crate::projects::watch::Watch) {
        self.projects_watch.lock().unwrap().watch = Some(watch);
        self.projects_follow(None);
    }

    /// Watches the projects the hub would read now: the home's, and those in `folders` (the
    /// app's, when it gives them; else the ones it gave last). The first folder the system would
    /// not watch is said once in the hub's log.
    pub fn projects_follow(&self, folders: Option<Vec<String>>) {
        let mut w = self.projects_watch.lock().unwrap();
        if let Some(f) = folders {
            w.folders = f;
        }
        if w.watch.is_none() {
            return;
        }
        let dirs = crate::projects::dirs(places::home().as_deref(), &w.folders);
        let failed = w.watch.as_mut().and_then(|watch| watch.follow(&dirs));
        if let Some(e) = failed
            && !std::mem::replace(&mut w.told, true)
        {
            (self.say)("projects.unwatched", json!({"error": e}));
        }
    }

    /// A burst of changes to the projects' files ([`crate::projects::watch::gather`]):
    /// `projects.changed` to events subscribers, one for each project (every one watched, when
    /// the system lost events). Then a finished item's chat is closed when it may be
    /// ([`finished`]).
    pub fn projects_seen(self: &Arc<Self>, burst: crate::projects::watch::Burst) {
        let mut projects = burst.projects;
        {
            let mut w = self.projects_watch.lock().unwrap();
            if burst.lost
                && let Some(watch) = &w.watch
            {
                for p in watch.projects() {
                    projects.insert(p, None);
                }
            }
            if let Some(e) = burst.failed
                && !std::mem::replace(&mut w.told, true)
            {
                (self.say)("projects.unwatched", json!({"error": e}));
            }
        }
        let mut events = self.events.lock().unwrap();
        for (project, items) in projects {
            events.projects(&project, items.into_iter().flatten().collect());
        }
        drop(events);
        self.note_finished();
    }

    /// The hub takes no new connection any more (it is stopping): the daemon says so once its
    /// listener is gone, and `hub.stop` is answered.
    pub fn not_listening(&self) {
        self.listening.send_replace(false);
    }

    /// Once the answer to `hub.stop` is written to the system (at most `within`): what the
    /// hub ends after it cannot lose the answer, however slowly its writer runs.
    pub async fn stop_answered(&self, within: Duration) {
        let mut answered = self.stop_answered.subscribe();
        let _ = tokio::time::timeout(within, answered.wait_for(|on| *on)).await;
    }

    /// Test ops only: makes the chat `name` (no agent behind it) when there is none.
    fn test_chat(&self, chats: &mut BTreeMap<String, Entry>, name: &str) {
        if !self.test_ops || Self::find(chats, name).is_some() {
            return;
        }
        let mut chat = Chat::new(
            name.into(),
            name.into(),
            "test".into(),
            String::new(),
            self.epoch,
        );
        chat.state = "idle".into();
        chats.insert(
            name.into(),
            Entry {
                chat,
                session: Session::new(VecDeque::new()),
            },
        );
    }

    /// `limits.list {key?}`: the limit registry's rows with their values ([`crate::limits::list`]).
    fn limits_list(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let key = args.get("key").and_then(Value::as_str);
        let rows = crate::limits::list(&*self.limits.lock().unwrap(), key).ok_or_else(|| {
            HubError::new(
                ErrorCode::NotFound,
                format!("no limit {:?}", key.unwrap_or_default()),
            )
        })?;
        Ok(json!({"limits": rows}))
    }

    /// `limits.set {key, value | values | choice}` and `limits.reset {key}` (`reset`): checked
    /// against the key's row (out of its range: refused, the words naming the range), kept in
    /// the data root ([`crate::limits::save`]) with its line of the history, applied at once;
    /// the row as `limits.list` says it. Not saved: nothing changes.
    fn limits_set(
        &self,
        conn: &Conn,
        args: &Map<String, Value>,
        reset: bool,
    ) -> Result<Value, HubError> {
        let key = args
            .get("key")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("limits.set needs key"))?;
        let op = if reset { "limits.reset" } else { "limits.set" };
        self.limits_change(LimitBy::owner(conn, op), key, None, |next| {
            if reset {
                return Ok(next.reset(key));
            }
            limit_args(next, key, args)
        })
    }

    /// `limits.history {key?}`: the limit history's lines, oldest first ([`crate::limits::history`]).
    fn limits_history(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let key = args.get("key").and_then(Value::as_str);
        if let Some(k) = key
            && crate::limits::registry::row_of(k).is_none()
        {
            return Err(HubError::new(
                ErrorCode::NotFound,
                format!("no limit {k:?}"),
            ));
        }
        let limits = self.limits.lock().unwrap();
        let lines: Vec<Value> = limits
            .history(key)
            .map(crate::limits::history::Change::json)
            .collect();
        Ok(json!({"changes": lines}))
    }

    /// `limits.undo {id}`: the limit of the history's line `id` back to its old value, as a set
    /// of it is (checked, kept, a line of its own that says which line it undid).
    fn limits_undo(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| bad("limits.undo needs id"))?;
        let (key, old) = self
            .limits
            .lock()
            .unwrap()
            .history(None)
            .find(|c| c.id == id)
            .map(|c| (c.key, c.old.clone()))
            .ok_or_else(|| HubError::new(ErrorCode::NotFound, format!("no change {id}")))?;
        self.limits_change(LimitBy::owner(conn, "limits.undo"), key, Some(id), |next| {
            Ok(next.put(key, old))
        })
    }

    /// Changes `key` with `change` on a copy of the values; a change that leaves the value as it
    /// was is not a line. Kept with its line (`by` says who, from where, how approved), then
    /// applied; `limits.set {key, reset}` is said (never a value).
    pub(super) fn limits_change(
        &self,
        by: LimitBy,
        key: &str,
        undoes: Option<u64>,
        change: impl FnOnce(
            &mut crate::limits::MemLimits,
        ) -> Result<Result<(), crate::limits::LimitError>, HubError>,
    ) -> Result<Value, HubError> {
        // The finished chats' switch applies to what changes after it (v2's window saw each
        // change at once): what the files say is seen before it changes.
        if key == "projects.closeFinishedChats" {
            self.before_close_setting();
        }
        use crate::limits::{LimitError, history};
        let mut limits = self.limits.lock().unwrap();
        let mut next = limits.clone();
        change(&mut next)?.map_err(|e| match e {
            LimitError::UnknownKey(_) => HubError::new(ErrorCode::NotFound, e.to_string()),
            _ => bad(e.to_string()),
        })?;
        let (old, new) = (limits.kept(key), next.kept(key));
        if old != new {
            let row = crate::limits::registry::row_of(key).expect("a key set is a row's");
            // Neutral, or tighter: anyone who may set it; looser: the proven window only.
            if let Some(op) = by.unproven
                && row.class != crate::limits::registry::Class::Neutral
                && !crate::limits::registry::tighter(row.key, &old, &new)
            {
                return Err(refused(ErrorCode::Refused, proven_window_only(op)));
            }
            next.record(history::Change {
                id: 0,
                at_ms: u64::try_from(self.now_ms()).unwrap_or_default(),
                key: row.key,
                who: by.who,
                from: by.from,
                approval: by.approval,
                old,
                new: new.clone(),
                undoes,
            });
        }
        crate::limits::save(&self.root, &next)
            .map_err(|why| HubError::new(ErrorCode::Failed, format!("not kept: {why}")))?;
        *limits = next;
        self.tree.say_check(crate::limits::tree_check(&*limits));
        let row = crate::limits::list(&*limits, Some(key))
            .and_then(|mut rows| rows.pop())
            .unwrap_or_default();
        drop(limits);
        (self.say)(
            "limits.set",
            json!({"key": key, "reset": new.is_empty(), "undoes": undoes, "who": by.who}),
        );
        Ok(json!({"limit": row}))
    }

    /// `test.limit`: sets (or, without `value`, resets) a row of the limit registry's stand-in.
    fn test_limit(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let key = args
            .get("key")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("test.limit needs key"))?;
        let mut limits = self.limits.lock().unwrap();
        let done = match args.get("value").filter(|v| !v.is_null()) {
            Some(Value::Array(list)) => {
                let list = list
                    .iter()
                    .map(Value::as_i64)
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| bad("test.limit's values are whole numbers"))?;
                limits.set_list(key, list)
            }
            Some(v) => {
                let v = v
                    .as_i64()
                    .ok_or_else(|| bad("test.limit's value is a whole number"))?;
                limits.set(key, v)
            }
            None => limits.reset(key),
        };
        done.map_err(|e| bad(e.to_string()))?;
        self.tree.say_check(crate::limits::tree_check(&*limits));
        use crate::limits::LimitSource;
        let value = match limits.get_list(key) {
            Some(list) => json!(list),
            None => json!(limits.get(key)),
        };
        Ok(json!({"key": key, "value": value}))
    }

    /// `chat.dropMax` in bytes: the most a file dropped or pasted into a message may be (a stored
    /// value out of its range: the default, said).
    fn drop_max(&self) -> u64 {
        crate::limits::drop_max(&*self.limits.lock().unwrap()).unwrap_or_else(|e| {
            (self.say)("limits.unread", json!({"error": e.to_string()}));
            crate::limits::DROP_MAX.default.unwrap_or(50) as u64 * 1024 * 1024
        })
    }

    /// `chat.draftMax`: the most characters a message the user writes may have (a stored value
    /// out of its range: the default, said).
    fn draft_max(&self) -> usize {
        crate::limits::draft_max(&*self.limits.lock().unwrap()).unwrap_or_else(|e| {
            (self.say)("limits.unread", json!({"error": e.to_string()}));
            crate::limits::DRAFT_MAX.default.unwrap_or(100_000) as usize
        })
    }

    /// The user's own message (`chat.send`'s text, `agent.start`'s prompt) no longer than
    /// `chat.draftMax`, read now: a longer one is refused, naming the limit (`message_too_long
    /// {length, max, setting}`), never cut short.
    fn fits_draft(&self, text: &str) -> Result<(), HubError> {
        let max = self.draft_max();
        let length = text.chars().count();
        if length <= max {
            return Ok(());
        }
        Err(refused(
            ErrorCode::BadArgs,
            Notice::new(
                "message_too_long",
                json!({"length": length, "max": max, "setting": crate::limits::DRAFT_MAX.key}),
                format!(
                    "The message has {length} characters; it may have at most {max} (setting: {}).",
                    crate::limits::DRAFT_MAX.key
                ),
            ),
        ))
    }

    /// Whether another agent of `account` may start now: refused once as many of its agents are
    /// at work (starting, in a turn, or asking) as `accounts.parallelPerAccount` allows. While
    /// the limit is set, the gate it gives is held until the start's chat is in the list.
    fn within_parallel(&self, account: &str) -> Result<Option<MutexGuard<'_, ()>>, HubError> {
        let most = crate::limits::parallel_per_account(&*self.limits.lock().unwrap());
        let most = match most {
            Ok(Some(most)) => most,
            Ok(None) => return Ok(None),
            // A stored value out of its range is not run on: the default (no limit), said.
            Err(e) => {
                (self.say)("limits.unread", json!({"error": e.to_string()}));
                return Ok(None);
            }
        };
        let gate = self.start_gate.lock().unwrap_or_else(|e| e.into_inner());
        let at_work = self
            .chats
            .lock()
            .unwrap()
            .values()
            .filter(|e| e.chat.account == account && !e.chat.closed && at_work_state(e))
            .count();
        if at_work >= most {
            return Err(refused(
                ErrorCode::Refused,
                Notice::new(
                    "account_parallel_full",
                    json!({"account": account, "most": most}),
                    format!(
                        "{account} has as many agents at work as its limit allows ({most}, \
                         accounts.parallelPerAccount): start this one once one of them has \
                         finished, or with another account"
                    ),
                ),
            ));
        }
        Ok(Some(gate))
    }

    /// `accounts.quotaWarn`'s shares (a stored list out of its range: the default, said).
    fn quota_shares(&self) -> Vec<i64> {
        crate::limits::quota_warn(&*self.limits.lock().unwrap()).unwrap_or_else(|e| {
            (self.say)("limits.unread", json!({"error": e.to_string()}));
            crate::limits::QUOTA_WARN_DEFAULT.to_vec()
        })
    }

    /// `key`'s agent said something new of its account's rate limit: each of the account's usage
    /// windows that passed a share of `accounts.quotaWarn` it was not yet warned of in this
    /// period (its reset) is said once, in each open chat of the account (notice `quota_warn`),
    /// and in the hub's log. A higher share in the same period is said again; a new period starts over.
    fn quota_heard(&self, key: &str) {
        let shares = self.quota_shares();
        let now = self.now_ms();
        let (account, usage) = {
            let chats = self.chats.lock().unwrap();
            let Some(account) = chats.get(key).map(|e| e.chat.account.clone()) else {
                return;
            };
            let rl = chats
                .values()
                .filter(|e| e.chat.account == account)
                .filter_map(|e| e.chat.rate_limit.as_ref())
                .max_by_key(|rl| rl["seenAt"].as_i64().unwrap_or(0))
                .map(|rl| limit::rate_limit_as_of(rl, now));
            (
                account,
                rl.map(|rl| limit::usage_windows(&rl)).unwrap_or_default(),
            )
        };
        let mut new = Vec::new();
        {
            let mut told = self.quota_told.lock().unwrap();
            let told = told.entry(account.clone()).or_default();
            for w in &usage {
                let Some(warning) = limit::quota_warning(std::slice::from_ref(w), &shares) else {
                    continue;
                };
                let at = warning["at"].as_i64().unwrap_or(0);
                let period = warning["resetsAt"].as_i64().unwrap_or(0);
                let id = match warning["group"].as_str() {
                    Some(g) => format!("{}/{g}", warning["name"].as_str().unwrap_or("")),
                    None => warning["name"].as_str().unwrap_or("").to_string(),
                };
                let again = told
                    .get(&id)
                    .is_some_and(|&(p, had)| p == period && had >= at);
                if !again {
                    told.insert(id, (period, at));
                    new.push(warning);
                }
            }
        }
        if new.is_empty() {
            return;
        }
        // Its card's name, when it has one (the pane says it, else the account's id).
        let card = crate::accounts::entries(&self.root)
            .iter()
            .find(|c| c["id"] == account.as_str())
            .and_then(|c| c["label"].as_str())
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string);
        let label = card.clone().unwrap_or_else(|| account.clone());
        for w in new {
            (self.say)(
                "accounts.quota_warn",
                json!({"account": account, "at": w["at"], "name": w["name"], "group": w["group"]}),
            );
            let mut args = w.clone();
            args["account"] = json!(account);
            if let Some(name) = &card {
                args["label"] = json!(name);
            }
            args["last"] = json!(quota_last(w["at"].as_i64().unwrap_or(0), &shares));
            let notice = Notice::new("quota_warn", args, quota_words(&label, &w, &shares));
            // Every open chat of the account: the user looks at a chat, not at its account.
            let mut chats = self.chats.lock().unwrap();
            for e in chats
                .values_mut()
                .filter(|e| e.chat.account == account && !e.chat.closed)
            {
                e.chat.notice(&notice);
            }
            drop(chats);
            self.poke();
        }
    }

    fn test_emit(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("test.emit needs chat"))?;
        let n = args.get("n").and_then(Value::as_u64).unwrap_or(1);
        let text = args.get("text").and_then(Value::as_str).unwrap_or("delta");
        let mut chats = self.chats.lock().unwrap();
        self.test_chat(&mut chats, name);
        let e = Self::find(&mut chats, name).expect("made above");
        let (mut seq, mut live) = (e.chat.seq, 0);
        for _ in 0..n {
            let (s, l) = e.chat.test_text(text);
            seq = s;
            live += l;
        }
        Ok(json!({"seq": seq, "live": live}))
    }

    /// `test.drop`: ends the connection `client` with no bye. The caller dropping itself gets no
    /// answer (its connection is gone).
    fn test_drop(&self, conn: &Conn, id: u64, args: &Map<String, Value>) {
        let client = args
            .get("client")
            .and_then(Value::as_str)
            .map_or_else(|| conn.label(), str::to_string);
        let target = self.conns.lock().unwrap().remove(&client);
        match target {
            Some(t) => {
                t.abort();
                if t.id() != conn.id() {
                    conn.reply(id, Ok(json!({"dropped": true})));
                }
            }
            None => conn.reply(id, Ok(json!({"dropped": false}))),
        }
    }

    /// Brings the saved chats back (at start, before serving); how many.
    pub fn load(&self) -> usize {
        let (saved, skipped) = self.store.load_all();
        if !skipped.is_empty() {
            (self.say)("chats.skipped", json!({"files": skipped.len()}));
        }
        // Before the lock: reading the disk under it would hold up every call.
        let real: Vec<Option<String>> = saved
            .iter()
            .map(|s| Some(team_ops::real_folder(&s.folder)))
            .collect();
        let mut chats = self.chats.lock().unwrap();
        // A file that could not be read keeps its number: no new chat is written over it.
        let mut top = skipped
            .iter()
            .filter_map(|p| p.file_stem()?.to_str()?.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        for (s, real_folder) in saved.into_iter().zip(real) {
            top = top.max(crate::store::number_of(&s.key).unwrap_or(0));
            // What waited when the hub ended waits again, held: sent when the user says.
            let held = s.queued.iter().enumerate().map(|(i, t)| Waiting {
                held: true,
                ..Waiting::new(t.clone(), false)
                    .with(s.queued_attachments.get(i).cloned().unwrap_or_default())
            });
            let mut session = Session::new(held.collect());
            session.saved_session = s.session_id.clone();
            session.real_folder = real_folder;
            let mut chat = Chat::from_saved(s, self.epoch);
            team_ops::ask::expire_on_load(&mut chat);
            chat.saver = Some(self.save_wanted.clone());
            chats.insert(chat.key.clone(), Entry { chat, session });
        }
        // A deleted chat's number is not given again either.
        self.next_chat
            .fetch_max(top.max(self.store.last()), Ordering::Relaxed);
        chats.len()
    }

    /// Until a chat wants writing at once (then [`Hub::save_dirty`]).
    pub async fn save_wanted(&self) {
        self.save_wanted.notified().await;
    }

    /// Writes the chats that changed since they were last saved. One that cannot be written is
    /// said so in it (`not_saved`) until it is written again.
    pub fn save_dirty(&self) {
        let _saving = self.saving.lock().unwrap();
        let todo: Vec<(crate::store::Saved, bool)> = self
            .chats
            .lock()
            .unwrap()
            .values_mut()
            .filter(|e| e.chat.dirty)
            .map(|e| {
                e.chat.dirty = false;
                let sid = e
                    .session
                    .session_id
                    .as_ref()
                    .map(|s| s.0.clone())
                    .or_else(|| e.session.saved_session.clone());
                (e.chat.to_saved(sid), e.chat.save_failing())
            })
            .collect();
        for (s, failing) in todo {
            match self.store.save(&s) {
                Err(e) => {
                    // Tried again with the next change. The error names no content.
                    (self.say)(
                        "chats.save_failed",
                        json!({"chat": s.key, "error": e.to_string()}),
                    );
                    self.with_chat(&s.key, |c| {
                        c.chat.not_saved(&e.to_string());
                        c.chat.dirty = true;
                    });
                }
                // Its notice is done with; that change is the next save's.
                Ok(()) if failing => {
                    self.with_chat(&s.key, |c| c.chat.saved_again());
                }
                Ok(()) => {}
            }
        }
    }

    /// Tells the hub its server (for [`Hub::clients`]).
    pub fn set_server(&self, server: faustian_hub_wire::Server) {
        let _ = self.server.set(server);
    }

    /// Says the hub runs with no screen (`--headless`): before it serves.
    pub fn set_headless(&self, on: bool) {
        self.headless.store(on, Ordering::Relaxed);
    }

    /// Clients connected now.
    pub fn clients(&self) -> usize {
        self.server.get().map_or(0, |s| s.conns().len())
    }

    /// `hub.status`'s `windows` (v2's field, which v2's CLI reads to tell whether Faustian runs):
    /// one row per app connection (role `ui`) open now, in the order they came. `id` is the
    /// connection's `welcome.client` (`c<n>`), `label` its `hello.client.name`, `chats` the chats
    /// it shows: every chat, as v3's chats are the hub's and each window lists them all.
    /// `proven` marks the proven window (plan/19-pencere-kaniti-tr.md), the one the owner's
    /// work goes to.
    pub fn windows(&self) -> Vec<Value> {
        let Some(server) = self.server.get() else {
            return Vec::new();
        };
        let chats = self.chat_count();
        let mut ui: Vec<Conn> = server
            .conns()
            .into_iter()
            .filter(|c| c.role() == Role::Ui)
            .collect();
        ui.sort_by_key(Conn::id);
        ui.iter()
            .map(|c| {
                json!({
                    "id": c.label(),
                    "label": c.name(),
                    "chats": chats,
                    "proven": c.proven_ui(),
                })
            })
            .collect()
    }

    /// Chats that exist.
    pub fn chat_count(&self) -> usize {
        self.chats.lock().unwrap().len()
    }

    /// Chats whose agent is at work: starting, in a turn, or with messages waiting. A hub with
    /// no client and none of these may exit (its idle chats and their agents end with it: they
    /// are not kept across a restart yet).
    /// Terminals whose program still runs ([`crate::term::Terms::running`]).
    pub fn terminals_running(&self) -> usize {
        self.terms.running()
    }

    pub fn working_count(&self) -> usize {
        self.chats
            .lock()
            .unwrap()
            .values()
            .filter(|e| {
                let s = &e.session;
                e.chat.state != "failed" && (s.busy || e.chat.state == "starting" || has_waiting(s))
            })
            .count()
    }

    /// Ends every agent process (the hub is stopping): stdin is closed, and what has not ended
    /// a second later is killed with what it started.
    pub async fn stop_agents(&self) {
        let agents: Vec<Arc<Agent>> = self
            .chats
            .lock()
            .unwrap()
            .values_mut()
            .filter_map(|e| e.session.agent.take())
            .collect();
        let mut ending = tokio::task::JoinSet::new();
        for a in agents {
            ending.spawn(async move { a.shutdown_with(Duration::from_secs(1)).await });
        }
        while ending.join_next().await.is_some() {}
    }

    /// Ends every terminal (the hub is stopping): a hang-up, at most a second, then a kill of
    /// what is left of their process groups ([`crate::term::Terms::close_all`]).
    pub async fn close_terminals(&self) {
        self.terms.close_all_async(Duration::from_secs(1)).await;
    }

    fn find<'a>(chats: &'a mut BTreeMap<String, Entry>, name: &str) -> Option<&'a mut Entry> {
        Self::chat_of(chats, name).ok()
    }

    /// The chat `name` names, as v2's hub found it (`findChat`): its key, else its whole
    /// nickname, else its nickname's last word (as `@Name:` lines have it), the nicknames in any
    /// case and the name trimmed. A name more than one chat answers to is AMBIGUOUS, naming each;
    /// when some of them are open, only those count. None: NOT_FOUND, `no chat "<name>"`.
    fn chat_of<'a>(
        chats: &'a mut BTreeMap<String, Entry>,
        name: &str,
    ) -> Result<&'a mut Entry, HubError> {
        let text = name.trim();
        if chats.contains_key(text) {
            return Ok(chats.get_mut(text).expect("checked"));
        }
        let low = text.to_lowercase();
        let named = |e: &&Entry, whole: bool| {
            let n = &e.chat.nickname;
            let word = if whole {
                Some(n.as_str())
            } else {
                n.split_whitespace().last()
            };
            word.is_some_and(|w| w.to_lowercase() == low)
        };
        let mut hits: Vec<&Entry> = chats.values().filter(|e| named(e, true)).collect();
        if hits.is_empty() {
            hits = chats.values().filter(|e| named(e, false)).collect();
        }
        if hits.len() > 1 && hits.iter().any(|e| !e.chat.closed) {
            hits.retain(|e| !e.chat.closed);
        }
        let key = match hits.as_slice() {
            [] => {
                return Err(HubError::new(
                    ErrorCode::NotFound,
                    format!("no chat named {text}"),
                ));
            }
            [e] => e.chat.key.clone(),
            many => {
                let list: Vec<String> = many
                    .iter()
                    .map(|e| format!("{} ({})", e.chat.nickname, e.chat.key))
                    .collect();
                return Err(HubError::new(
                    ErrorCode::Ambiguous,
                    format!("{text} names {} chats: {}", many.len(), list.join(", ")),
                ));
            }
        };
        Ok(chats.get_mut(&key).expect("found above"))
    }

    fn with_chat<T>(&self, key: &str, f: impl FnOnce(&mut Entry) -> T) -> Option<T> {
        let r = self.chats.lock().unwrap().get_mut(key).map(f);
        self.poke();
        r
    }

    /// Something may have changed: the daemon publishes the chat list and saves soon after
    /// ([`crate::daemon`]). Each call to the hub, each connection that ends and each change of a
    /// chat by its agent or a task of the hub's says so; with none, the daemon sleeps.
    pub fn poke(&self) {
        self.changed.notify_one();
    }

    /// Until something may have changed ([`Hub::poke`]).
    pub async fn changed(&self) {
        self.changed.notified().await;
    }

    /// The daemon woke (counted, for a test that an idle hub sleeps).
    pub fn woke(&self) {
        self.wakes.fetch_add(1, Ordering::Relaxed);
    }

    /// Whether the chat list may change with no call or change saying so: an agent at work (its
    /// turn goes on), or a chat handed over (it closes some time after its new one starts).
    pub fn busy(&self) -> bool {
        self.working_count() > 0
            || self
                .chats
                .lock()
                .unwrap()
                .values()
                .any(|e| e.session.handover.is_some())
    }

    /// Whether a chat waits for a set-up step to be done ([`Hub::setup_seen`] looks at it).
    pub fn any_setup_waiting(&self) -> bool {
        self.chats.lock().unwrap().values().any(|e| {
            e.chat.not_started == Some("setup_needed")
                && !e.chat.closed
                && e.session.agent.is_none()
                && !e.session.queue.is_empty()
        })
    }

    fn agent_start(self: &Arc<Self>, args: &Map<String, Value>) -> Result<Value, HubError> {
        let s = |k: &str| args.get(k).and_then(Value::as_str);
        let account = s("account").ok_or_else(|| {
            refused(
                ErrorCode::BadArgs,
                Notice::new("account_missing", json!({}), "agent.start needs account"),
            )
        })?;
        let folder = s("folder").unwrap_or("");
        let start_with = ["model", "effort", "mode"]
            .into_iter()
            .filter_map(|k| s(k).filter(|v| !v.is_empty()).map(|v| (k, v.to_string())))
            .collect();
        let worktree = args.get("worktree").and_then(Value::as_bool) == Some(true);
        let team = args.get("team").and_then(Value::as_bool) == Some(true);
        if let Some(prompt) = s("prompt") {
            self.fits_draft(prompt)?;
        }
        // Checked before anything is made; kept in the chat's folder once it is known.
        let attachments = crate::attach::check(args.get("attachments"), self.drop_max())
            .map_err(attach_refused)?;
        let (key, nickname, made) = self.new_chat(
            account,
            folder,
            worktree,
            s("nickname"),
            s("prompt"),
            attachments,
            start_with,
            |c| c.team = team,
        )?;
        let mut r = json!({"chat": key, "nickname": nickname, "state": "starting"});
        if let Some(m) = made {
            r["folder"] = json!(m.folder.to_string_lossy());
            r["branch"] = json!(m.branch);
        }
        Ok(r)
    }

    /// `item.start` ([`crate::projects::start`]), the app's only: the item checked, its worktree
    /// and branch made, its agent started there with its prompt as a new chat, then its files
    /// written; a step that fails takes back the ones before it.
    fn item_start(
        self: &Arc<Self>,
        conn: &Conn,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        use crate::projects::{git, start};
        // For now the app's only: an agent does not start one (nor say where to look).
        if conn.role() != Role::Ui {
            return Err(refused(
                ErrorCode::Refused,
                Notice::new(
                    "item_start_ui_only",
                    json!({}),
                    "Only the Faustian app starts an item's agent.",
                ),
            ));
        }
        let home = places::home();
        let all = tokio::task::block_in_place(|| {
            crate::projects::Projects::discover(home.as_deref(), &crate::projects::folders_of(args))
        });
        let accounts = self.accounts();
        let tool_of = |account: &str| {
            accounts
                .iter()
                .find(|r| r["id"] == account)
                .and_then(|r| r["tool"].as_str())
                .filter(|t| !t.is_empty())
                .unwrap_or("claude")
                .to_string()
        };
        // The account as a chat's start asks it, before anything is made: its name, the
        // `claude` command and what the adapter needs, then its sign-in.
        let account_ok = |account: &str| self.item_account_ok(account);
        // 1. Checked, nothing made. 2. Its worktree and branch, then its chat. 3. Its files.
        // A step that fails takes back the ones before it.
        let plan = tokio::task::block_in_place(|| start::check(&all, args, &accounts, account_ok))?;
        let made = tokio::task::block_in_place(|| start::worktree(&plan))?;
        let undo = || {
            if let Some(w) = &made {
                tokio::task::block_in_place(|| git::undo(plan.home(), w));
            }
        };
        let started = start::started(&plan, made.as_ref(), self.item_limits().context);
        let (chat, nickname, _) = match self.new_chat_with(
            &started.account,
            &started.cwd.to_string_lossy(),
            false,
            None,
            Some(&started.prompt),
            Some(&started.label),
            Default::default(),
            // The item's own model, effort and mode ([`start::run`]).
            plan.start_with.clone(),
            None,
            |_| {},
        ) {
            Ok(c) => c,
            Err(e) => {
                undo();
                return Err(e);
            }
        };
        let tool = tool_of(&started.account);
        let written = tokio::task::block_in_place(|| {
            start::write(&plan, &started, made.as_ref(), &chat, &nickname, &tool)
        });
        if let Err(e) = written {
            let _ = self.forget_chat(json!({"chat": chat}).as_object().expect("an object"));
            undo();
            return Err(e);
        }
        self.bind_item_chat(&chat, plan.bound());
        Ok(started.answer(&chat, &nickname))
    }

    /// `item.set` ([`crate::projects::settings`]), the app's only for now: an agent does not set
    /// its own item's model or account. Checked against the accounts as `item.start` checks
    /// them, then written; read again after, so its own write counts once.
    fn item_set(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        if conn.role() != Role::Ui {
            return Err(refused(
                ErrorCode::Refused,
                Notice::new(
                    "item_set_ui_only",
                    json!({}),
                    "Only the Faustian app sets an item's agent settings, for now.",
                ),
            ));
        }
        let home = places::home();
        let accounts = self.accounts();
        tokio::task::block_in_place(|| {
            crate::projects::settings::call(home.as_deref(), args, &self.projects_seq, &accounts)
        })
    }

    /// `plan.start` and `review.start` ([`crate::projects::roles`]), the app's only: the item
    /// checked and its planner's or reviewer's first message made, the chat started in the
    /// project's folder (a reviewer's in the item's worktree when it is there), then written in
    /// the item's runtime entry and log; a chat whose writes fail is forgotten.
    fn helper_start(
        self: &Arc<Self>,
        conn: &Conn,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        use crate::projects::roles;
        if conn.role() != Role::Ui {
            let (code, who) = if op == "plan.start" {
                ("plan_start_ui_only", "planner")
            } else {
                ("review_start_ui_only", "reviewer")
            };
            return Err(refused(
                ErrorCode::Refused,
                Notice::new(
                    code,
                    json!({}),
                    format!("Only the Faustian app starts an item's {who}."),
                ),
            ));
        }
        let home = places::home();
        let all = tokio::task::block_in_place(|| {
            crate::projects::Projects::discover(home.as_deref(), &crate::projects::folders_of(args))
        });
        let account_ok = |account: &str| self.item_account_ok(account);
        let context = self.item_limits().context;
        let accounts = self.accounts();
        let asked = tokio::task::block_in_place(|| {
            roles::check(&all, op, args, &accounts, account_ok, context)
        })?;
        let (chat, nickname, _) = self.new_chat_with(
            &asked.account,
            &asked.cwd.to_string_lossy(),
            false,
            None,
            Some(&asked.prompt),
            Some(&asked.label),
            Default::default(),
            // A reviewer's own model ([`roles::check`]).
            asked.start_with.clone(),
            None,
            |_| {},
        )?;
        if let Err(e) = tokio::task::block_in_place(|| roles::write(&asked, &chat, &nickname)) {
            let _ = self.forget_chat(json!({"chat": chat}).as_object().expect("an object"));
            return Err(e);
        }
        self.bind_item_chat(&chat, asked.bound());
        Ok(asked.answer(&chat, &nickname))
    }

    /// Whether an item's agent may start with `account`, as a chat's start asks it, before
    /// anything is made: its name, the `claude` command and what the adapter needs, then its
    /// sign-in.
    fn item_account_ok(&self, account: &str) -> Result<(), HubError> {
        agent::check_account(account).map_err(|why| {
            refused(
                ErrorCode::BadArgs,
                Notice::new("account_invalid", json!({"account": account}), why),
            )
        })?;
        self.claude_account(account)?;
        let signed_in = self.may_start_as(account);
        match setup_needed(&self.root, signed_in)
            .or_else(|| sign_in_needed(&self.root, account, signed_in))
        {
            Some(why) => Err(refused(ErrorCode::Refused, why)),
            None => Ok(()),
        }
    }

    /// `item.continue` ([`crate::projects::start::last_worker`]), the app's only: the item's
    /// last worker chat, to open. The hub's chat that worked on it when it has it (opened again
    /// when closed), else a new chat in the item's worktree taking its session up (one v2
    /// started, or one forgotten); its row names the new chat from then on.
    fn item_continue(
        self: &Arc<Self>,
        conn: &Conn,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        use crate::projects::start;
        if conn.role() != Role::Ui {
            return Err(refused(
                ErrorCode::Refused,
                Notice::new(
                    "item_continue_ui_only",
                    json!({}),
                    "Only the Faustian app continues an item's agent.",
                ),
            ));
        }
        let home = places::home();
        let all = tokio::task::block_in_place(|| {
            crate::projects::Projects::discover(home.as_deref(), &crate::projects::folders_of(args))
        });
        let last = tokio::task::block_in_place(|| start::last_worker(&all, args))?;
        let (chat, nickname, resumed) = self.item_chat(&last)?;
        // Its chat is open now (its row's `live`, [`Hub::items_live`]): a page reads it again.
        self.events
            .lock()
            .unwrap()
            .projects(&last.project, vec![last.item.clone()]);
        Ok(last.answer(&chat, &nickname, resumed))
    }

    /// The item's last worker chat ([`crate::projects::start::last_worker`]) as the hub can give
    /// it now: its key, nickname and how it was taken up. The hub's chat as it is, opened again
    /// when closed ("open", "reopened"); else a new chat taking up its session in its worktree,
    /// with its name when free ("new"; the runtime row then names it).
    fn item_chat(
        self: &Arc<Self>,
        last: &crate::projects::start::Last,
    ) -> Result<(String, String, &'static str), HubError> {
        use crate::projects::start;
        // The hub's chat, as it is: opened again when closed.
        if let Some(key) = &last.chat {
            let found = {
                let mut chats = self.chats.lock().unwrap();
                Self::find(&mut chats, key).map(|e| (e.chat.nickname.clone(), e.chat.closed))
            };
            if let Some((nickname, closed)) = found {
                if closed {
                    self.resume_chat(json!({"chat": key}).as_object().expect("an object"))?;
                }
                self.bind_item_chat(key, last.bound.clone());
                let resumed = if closed { "reopened" } else { "open" };
                return Ok((key.clone(), nickname, resumed));
            }
        }
        if last.session_id.is_empty() {
            return Err(refused(
                ErrorCode::NotFound,
                Notice::new(
                    "item_chat_gone",
                    json!({}),
                    "the item's chat is gone and has no session to take up; start it again",
                ),
            ));
        }
        if last.account.is_empty() {
            let mut e = HubError::new(ErrorCode::BadArgs, "which account? give account");
            e.detail = json!({"code": "account_missing", "args": {}})
                .as_object()
                .cloned();
            return Err(e);
        }
        self.item_account_ok(&last.account)?;
        // Its name again, when no other chat has it.
        let nickname = Some(last.nickname.as_str())
            .filter(|n| !n.is_empty() && !Self::name_taken(&self.chats.lock().unwrap(), n, None));
        let (chat, nickname, _) = self.new_chat_with(
            &last.account,
            &last.cwd.to_string_lossy(),
            false,
            nickname,
            None,
            None,
            Default::default(),
            Vec::new(),
            Some(last.session_id.clone()),
            |_| {},
        )?;
        if let Err(e) = tokio::task::block_in_place(|| start::rebind(last, &chat)) {
            let _ = self.forget_chat(json!({"chat": chat}).as_object().expect("an object"));
            return Err(e);
        }
        self.bind_item_chat(&chat, last.bound.clone());
        Ok((chat, nickname, "new"))
    }

    /// A reopened item's comment goes to its last worker chat, as v2's `deliver` does
    /// (`item.reopen`, and `item.setStatus` to reopened): the chat taken up as [`Hub::item_chat`]
    /// takes it, and the comment sent there as the user's message. The answer says where
    /// (`sent: {chat, resumed}`), or `sent: null` when the item has no worker chat. The status is
    /// written already: a comment that could not be sent says why (`notSent: {message, detail}`).
    fn tell_reopened(
        self: &Arc<Self>,
        op: &str,
        args: &Map<String, Value>,
        answer: Value,
    ) -> Value {
        use crate::projects::{edit, frontmatter};
        let reopened =
            op == "item.reopen" || args.get("status").and_then(Value::as_str) == Some("reopened");
        if !reopened {
            return answer;
        }
        // The comment as v2 logs it: item.reopen's trimmed and at most 8000, setStatus's 10000.
        let comment = if op == "item.reopen" {
            frontmatter::js_trim(&edit::text(args.get("comment"), 8000)).to_string()
        } else {
            edit::text(args.get("comment"), 10000)
        };
        self.tell_worker(args, &comment, review_label, answer)
    }

    /// A reviewer's verdict reopened item `item` of `project` (its `ITEM: verdict:` line, v2's
    /// `review.submit` deliver): `comment` goes to the item's last worker chat as
    /// [`Hub::tell_reopened`] sends it. `folders`: where the hub looks for the project.
    pub(super) fn tell_reviewed(
        self: &Arc<Self>,
        project: &str,
        item: &str,
        comment: &str,
        folders: &[String],
    ) {
        let mut args = Map::new();
        args.insert("project".into(), json!(project));
        args.insert("item".into(), json!(item));
        args.insert("folders".into(), json!(folders));
        self.tell_worker(&args, comment, review_label, json!({}));
    }

    /// v2's `item.answer` delivered: the answer goes to the item's last worker chat, as
    /// [`Hub::tell_reopened`] sends a comment, labelled `▣ <the item's title>`; none when the
    /// answer is empty (v2 delivers none).
    fn tell_answered(self: &Arc<Self>, args: &Map<String, Value>, answer: Value) -> Value {
        let text = crate::projects::edit::text(args.get("answer"), 10000);
        self.tell_worker(args, &text, |last| format!("▣ {}", last.title), answer)
    }

    /// `text` sent to the last worker chat of the item `args` names, as the user's message
    /// labelled as `label` says: the chat taken up as [`Hub::item_chat`] takes it. `answer`
    /// says where (`sent: {chat, resumed}`), or `sent: null` when the item has no worker chat,
    /// or why it could not be sent (`notSent: {message, detail}`).
    fn tell_worker(
        self: &Arc<Self>,
        args: &Map<String, Value>,
        text: &str,
        label: impl Fn(&crate::projects::start::Last) -> String,
        mut answer: Value,
    ) -> Value {
        use crate::projects::start;
        let home = places::home();
        let all = tokio::task::block_in_place(|| {
            crate::projects::Projects::discover(home.as_deref(), &crate::projects::folders_of(args))
        });
        let code_of = |e: &HubError| {
            e.detail
                .as_ref()
                .and_then(|d| d.get("code"))
                .and_then(Value::as_str)
                .map(String::from)
        };
        let sent = match tokio::task::block_in_place(|| start::last_worker(&all, args)) {
            // No worker chat: no one to tell (v2 delivers nothing).
            Err(e) if code_of(&e).as_deref() == Some("item_no_chat") => Ok(Value::Null),
            Err(e) => Err(e),
            Ok(last) => self.item_chat(&last).and_then(|(chat, _, resumed)| {
                self.chat_send_as(
                    json!({"chat": chat, "text": text})
                        .as_object()
                        .expect("an object"),
                    Some(&label(&last)),
                )?;
                Ok(json!({"chat": chat, "resumed": resumed}))
            }),
        };
        if let Some(o) = answer.as_object_mut() {
            match sent {
                Ok(s) => {
                    o.insert("sent".into(), s);
                }
                Err(e) => {
                    o.insert("sent".into(), Value::Null);
                    o.insert(
                        "notSent".into(),
                        json!({"message": e.message, "detail": e.detail}),
                    );
                }
            }
        }
        answer
    }

    /// An accepted item's last worker chat says so, as v2's `deliver` of a notice does: a line
    /// `accepted: <title>` (`item_accepted {title}`) in that chat when the hub has it open, said
    /// to no agent. A chat closed, gone or never started gets nothing, as in v2.
    fn tell_accepted(&self, args: &Map<String, Value>, answer: Value) -> Value {
        use crate::projects::start;
        let title = answer["title"].as_str().unwrap_or_default().to_string();
        let home = places::home();
        let last = tokio::task::block_in_place(|| {
            let all = crate::projects::Projects::discover(
                home.as_deref(),
                &crate::projects::folders_of(args),
            );
            start::last_worker(&all, args)
        });
        if let Ok(start::Last {
            chat: Some(key), ..
        }) = last
        {
            let told = {
                let mut chats = self.chats.lock().unwrap();
                Self::find(&mut chats, &key)
                    .filter(|e| !e.chat.closed)
                    .map(|e| {
                        e.chat.notice(&Notice::new(
                            "item_accepted",
                            json!({"title": title}),
                            format!("accepted: {title}"),
                        ))
                    })
                    .is_some()
            };
            if told {
                self.poke();
            }
        }
        answer
    }

    /// The projects' limits as the limit registry has them now ([`crate::limits::projects`]):
    /// read each time one is used, so a `limits.set` applies at once.
    pub(crate) fn item_limits(&self) -> crate::projects::Limits {
        crate::limits::projects(&*self.limits.lock().unwrap())
    }

    /// Whose rules `conn`'s calls meet ([`crate::tree::rules`]): by its process, the proven
    /// window the user's, none while `agents.treeCheck` is off.
    fn rules<'c>(&self, conn: &'c Conn) -> crate::tree::Rules<'c> {
        let check = crate::limits::tree_check(&*self.limits.lock().unwrap());
        crate::tree::rules(
            conn.origin(),
            conn.role() == Role::Ui && conn.proven_ui(),
            check,
        )
    }

    /// The agent's rules on the hub's own socket (o29j8t): a connection whose process is an
    /// agent's, or could not be told, only reads ([`crate::tree::agent_may_here`]), and makes a
    /// project as its chat's `create_project` makes one (the user's switch, the folder rules);
    /// anything else is refused, `agent_tree {op, chat}` or `origin_unknown {op}`. `None`: the
    /// call goes on.
    fn agent_gate(
        &self,
        rules: crate::tree::Rules,
        op: &str,
        args: &Map<String, Value>,
    ) -> Option<Result<Value, HubError>> {
        use crate::tree::Gate;
        match crate::tree::gate(rules, op, args) {
            Gate::Pass | Gate::Window => None,
            Gate::OwnWay(chat) => Some(match self.team_create_project(chat, args) {
                Ok(team_ops::Answer::Now(v)) => Ok(v),
                Ok(_) => Err(HubError::new(ErrorCode::Failed, "no answer")),
                Err(n) => Err(refused(ErrorCode::Refused, n)),
            }),
            Gate::Refuse => Some(Err(refused(ErrorCode::Refused, tree_refusal(op, rules)))),
        }
    }

    /// One of the projects' ops ([`crate::projects::call`]), read and written off the hub's
    /// threads.
    fn projects_op(
        &self,
        conn: &Conn,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        // The user's terminal makes a project as the user (v2's workitems-agents: "the terminal
        // still creates a project anywhere, as the user"); only once whose it is is known
        // (o29j8t): an agent's goes its own way ([`Hub::agent_gate`]).
        let terminal_makes = op == "project.create"
            && conn.role() != Role::Ui
            && self.rules(conn) == crate::tree::Rules::User;
        tokio::task::block_in_place(|| {
            let ui = conn.role() == Role::Ui;
            let mut r = crate::projects::call_seen(
                op,
                args,
                places::home().as_deref(),
                ui || terminal_makes,
                &self.projects_seq,
                self.item_limits(),
            );
            if let (Ok(snap), "project.snapshot") = (&mut r, op) {
                self.items_live(snap);
            }
            // The projects the page shows are the ones watched: the app's folders, and the
            // home's again each time it lists them (one added there meanwhile).
            if ui && r.is_ok() {
                self.projects_follow(
                    (op == "project.list" || args.contains_key("folders"))
                        .then(|| crate::projects::folders_of(args)),
                );
            }
            // A project deleted or taken off the list: its files' watch sees no project to name,
            // so the hub says it, with no items (read it all: it is gone).
            if let (true, Ok(gone)) = (matches!(op, "project.delete" | "project.forget"), &r)
                && let Some(id) = gone["id"].as_str()
            {
                self.events.lock().unwrap().projects(id, Vec::new());
            }
            r
        })
    }

    /// v2's `live` of the items' chat rows in a snapshot (its window's `liveState`, which its
    /// Projects view reads with `closed` to say "sohbet kapandı"): the state of the hub's chat a
    /// row names while that chat is open, else null. The projects' files do not know it.
    ///
    /// An item with a chat that has not ended waiting on a permission needs the user, as v2's
    /// `needsYou` says (its question alone, in the files, [`crate::projects::Project`]): its
    /// `needsYou` is set, and each item above it counts one more in its progress' `needYou`.
    fn items_live(&self, snap: &mut Value) {
        let chats = self.chats.lock().unwrap();
        let mut asking = Vec::new();
        let items = snap.get_mut("items").and_then(Value::as_array_mut);
        for it in items.into_iter().flatten() {
            let rows = it
                .get_mut("runtime")
                .and_then(|r| r.get_mut("chats"))
                .and_then(Value::as_array_mut);
            let mut waits = false;
            for row in rows.into_iter().flatten().filter_map(Value::as_object_mut) {
                let open = row
                    .get("chat")
                    .and_then(Value::as_str)
                    .and_then(|k| chats.get(k))
                    .filter(|e| !e.chat.closed);
                let ended = row.get("ended").is_some_and(|v| !v.is_null());
                waits |= !ended && open.is_some_and(|e| waits_on_you(&e.chat));
                let live = open.map_or(Value::Null, |e| json!(e.chat.state.as_str()));
                row.insert("live".into(), live);
            }
            if waits && it["needsYou"] != true {
                it["needsYou"] = json!(true);
                asking.extend(it["id"].as_str().map(String::from));
            }
        }
        drop(chats);
        let Some(items) = snap.get_mut("items").and_then(Value::as_array_mut) else {
            return;
        };
        let parent: HashMap<String, String> = items
            .iter()
            .filter_map(|i| Some((i["id"].as_str()?.into(), i["parent"].as_str()?.into())))
            .collect();
        for id in asking {
            // Its parents, up to the root (at most as many as there are items: no loop).
            let mut up = parent.get(&id);
            let mut hops = 0;
            while let Some(p) = up.filter(|_| hops < items.len()) {
                if let Some(it) = items.iter_mut().find(|i| i["id"] == p.as_str())
                    && let Some(n) = it["progress"]["needYou"].as_u64()
                {
                    it["progress"]["needYou"] = json!(n + 1);
                }
                up = parent.get(p);
                hops += 1;
            }
        }
    }

    /// Chat `chat` works on the item `b` keeps: its session id goes in its runtime row once
    /// known, here when the agent opened its session already, else when it does
    /// ([`Hub::session_opened`], which reads this after the chat has its id).
    /// Chat `chat` works on an item of the project `b` is in: the reach rules' `project`.
    fn set_work_project(&self, chat: &str, b: &crate::projects::start::Bound) {
        let folder = b.folder().to_string_lossy().into_owned();
        self.with_chat(chat, |e| e.session.work_project = Some(folder));
    }

    fn bind_item_chat(&self, chat: &str, b: crate::projects::start::Bound) {
        self.item_chats
            .lock()
            .unwrap()
            .insert(chat.to_string(), b.clone());
        self.set_work_project(chat, &b);
        self.seen_at_bind(chat, &b);
        let known = self
            .with_chat(chat, |e| e.session.session_id.as_ref().map(|s| s.0.clone()))
            .flatten();
        if let Some(sid) = known {
            let _ = tokio::task::block_in_place(|| {
                crate::projects::start::session_known(&b, chat, &sid)
            });
        }
    }

    /// A new chat with its agent starting in the background (ACP `initialize`, `session/new`),
    /// then `prompt` sent: its key and nickname, and the worktree made for it when `worktree`
    /// asks for one ([`crate::worktree`]; the agent works there). `start_with`: settings set
    /// before the prompt goes. `prepare` sees the chat before anyone else.
    #[allow(clippy::too_many_arguments)]
    fn new_chat(
        self: &Arc<Self>,
        account: &str,
        folder: &str,
        worktree: bool,
        nickname: Option<&str>,
        prompt: Option<&str>,
        attachments: crate::attach::Asked,
        start_with: Vec<(&'static str, String)>,
        prepare: impl FnOnce(&mut Chat),
    ) -> Result<(String, String, Option<crate::worktree::Made>), HubError> {
        self.new_chat_with(
            account,
            folder,
            worktree,
            nickname,
            prompt,
            None,
            attachments,
            start_with,
            None,
            prepare,
        )
    }

    /// [`Hub::new_chat`], its agent taking up the session `resume` (ACP `session/load`) when
    /// one is given, as a chat loaded from disk does; `prompt` Faustian's own when `label` says
    /// so (an item's, as v2's window labels it).
    #[allow(clippy::too_many_arguments)]
    fn new_chat_with(
        self: &Arc<Self>,
        account: &str,
        folder: &str,
        worktree: bool,
        nickname: Option<&str>,
        prompt: Option<&str>,
        label: Option<&str>,
        attachments: crate::attach::Asked,
        start_with: Vec<(&'static str, String)>,
        resume: Option<String>,
        prepare: impl FnOnce(&mut Chat),
    ) -> Result<(String, String, Option<crate::worktree::Made>), HubError> {
        agent::check_account(account).map_err(|why| {
            refused(
                ErrorCode::BadArgs,
                Notice::new("account_invalid", json!({"account": account}), why),
            )
        })?;
        self.claude_account(account)?;
        // Before anything is made: a folder picked wrong leaves nothing behind.
        check_folder(Path::new(folder)).map_err(|n| refused(ErrorCode::BadArgs, n))?;
        // The account's agents at work, counted again only once this start's chat is in the
        // list (the gate is held until then).
        let _gate = self.within_parallel(account)?;
        // Made before the answer, so an accounts.list right after it lists the account
        // (claude_command makes it too, for a session opened later).
        let dir = agent::account_dir(&self.root, account);
        faustian_hub_life::paths::ensure_private_dir(&dir).map_err(|e| {
            refused(
                ErrorCode::Failed,
                Notice::new(
                    "account_folder_failed",
                    json!({"account": account, "error": e.to_string()}),
                    format!("account folder {}: {e}", dir.display()),
                ),
            )
        })?;
        let nickname = nickname_arg(nickname)?;
        if let Some(n) = nickname
            && Self::name_taken(&self.chats.lock().unwrap(), n, None)
        {
            return Err(nickname_taken(n));
        }
        // What the account's card says its new chats start on (Ayarlar' "Hesap başına
        // varsayılan model"), where the start asked for none.
        let mut start_with = start_with;
        for (k, v) in
            crate::accounts::start_defaults(&crate::accounts::entries(&self.root), account)
        {
            if !start_with.iter().any(|(had, _)| *had == k) {
                start_with.push((k, v));
            }
        }
        let n = self.next_chat.fetch_add(1, Ordering::Relaxed) + 1;
        // Last of the checks, as it is the one that makes something: git's work can take a
        // while, so off the runtime's turn.
        let made = if worktree {
            let m = tokio::task::block_in_place(|| {
                crate::worktree::make(Path::new(folder), &self.root, n)
            })
            .map_err(|n| {
                let code = if n.code == "worktree_no_repo" {
                    ErrorCode::BadArgs
                } else {
                    ErrorCode::Failed
                };
                refused(code, n)
            })?;
            Some(m)
        } else {
            None
        };
        let folder = made
            .as_ref()
            .map_or_else(|| folder.to_string(), |m| m.folder.to_string_lossy().into());
        // What comes with the first message, copied into the chat's folder (v2's saveDropped).
        let (attachments, notes) = attachments
            .keep_noting(Path::new(&folder))
            .map_err(attach_refused)?;
        let key = format!("hub:{n}");
        let nickname = nickname.map_or_else(|| format!("{} {n}", self.chat_word), str::to_string);
        let mut chat = Chat::new(
            key.clone(),
            nickname.clone(),
            account.into(),
            folder.clone(),
            self.epoch,
        );
        chat.saver = Some(self.save_wanted.clone());
        prepare(&mut chat);
        let mut queue = VecDeque::new();
        // The first message is the chat's first user item (its title), as one sent later is.
        if let Some(p) = prompt.filter(|p| !p.is_empty()) {
            match label {
                Some(l) => add_labelled(&mut chat, p, l, &attachments),
                None => {
                    chat.add_with("user", p, &attachments);
                }
            }
            queue.push_back(Waiting::new(p, true).with(attachments).labelled(label));
        }
        // A HEIC picture that went as it came ([`crate::attach::heic`]).
        for n in &notes {
            chat.notice(n);
        }
        chat.queued = queue.iter().map(|w| w.text.clone()).collect();
        chat.queued_attachments = queue.iter().map(|w| w.attachments.clone()).collect();
        let real_folder = Some(team_ops::real_folder(&folder));
        self.chats.lock().unwrap().insert(
            key.clone(),
            Entry {
                chat,
                session: Session {
                    start_with,
                    real_folder,
                    saved_session: resume,
                    ..Session::new(queue)
                },
            },
        );
        // On disk at once (once it is in the list): a hub that dies right after keeps it.
        self.save_wanted.notify_one();
        let me = self.clone();
        let (account, k) = (account.to_string(), key.clone());
        tokio::spawn(async move { me.open_session(k, account, folder).await });
        Ok((key, nickname, made))
    }

    /// `chat.handover`: the chat's work goes on with another account (v2's handover "with the
    /// transcript": no use of the chat's own account, so it works when that one is at its
    /// limit). A new chat in the same folder starts from the transcript; the two link to each
    /// other (meta `handedFrom` and `handedTo`, saved) and each says so in a notice.
    fn handover_chat(self: &Arc<Self>, args: &Map<String, Value>) -> Result<Value, HubError> {
        let s = |k: &str| args.get(k).and_then(Value::as_str);
        let account = s("account").ok_or_else(|| bad("chat.handover needs account"))?;
        let summary = match s("way") {
            None | Some("transcript") => false,
            Some("summary") => true,
            Some(w) => {
                return Err(bad(format!(
                    "chat.handover's way is transcript or summary, not {w:?}"
                )));
            }
        };
        let (old_key, old_account, folder, from, first) = {
            let mut chats = self.chats.lock().unwrap();
            let e = Self::find_named(&mut chats, "chat.handover", args)?;
            if e.chat.account == account {
                return Err(bad(format!(
                    "the chat already works with account {account:?}"
                )));
            }
            let transcript = e.chat.transcript();
            if transcript.is_empty() {
                return Err(bad("the chat has nothing to hand over yet"));
            }
            let busy = at_work_state(e) || !e.session.queue.is_empty();
            if summary && busy {
                return Err(refused(
                    ErrorCode::BadArgs,
                    Notice::new(
                        "handover_busy",
                        json!({}),
                        "The chat is at work: hand it over with a summary once its turn has \
                         ended, or with the transcript now.",
                    ),
                ));
            }
            let from = json!({
                "chat": e.chat.key,
                "name": e.chat.nickname.chars().take(40).collect::<String>(),
                "title": e.chat.title().unwrap_or_default(),
                "account": e.chat.account,
                // Its copies, which the transcript names: the new chat's to remove with it.
                "kept": e.chat.kept_copies(),
            });
            // Who writes the summary: the chat's own agent, unless its account is at its
            // limit or its agent did not start; then the new chat, from the transcript.
            let first = match (summary, e.chat.outcome()) {
                (false, _) => First::Now(handover_prompt(Way::Transcript, &transcript)),
                (true, "limit") => {
                    First::Now(handover_prompt(Way::SummaryByNext("limit"), &transcript))
                }
                (true, _) if e.chat.state == "failed" => {
                    First::Now(handover_prompt(Way::SummaryByNext("failed"), &transcript))
                }
                (true, _) => First::Asked,
            };
            (
                e.chat.key.clone(),
                e.chat.account.clone(),
                e.chat.folder.clone(),
                from,
                first,
            )
        };
        let (prompt, way) = match &first {
            First::Now((prompt, way)) => (Some(prompt.as_str()), Some(way.clone())),
            First::Asked => (None, None),
        };
        let notice = format!(
            "Taken over from {} ({old_account}): {}",
            from["name"].as_str().unwrap_or(""),
            from["title"]
                .as_str()
                .filter(|t| !t.is_empty())
                .unwrap_or("—"),
        );
        let old_name = from["name"].as_str().unwrap_or("").to_string();
        let (key, nickname, _) = self.new_chat(
            account,
            &folder,
            false,
            s("nickname"),
            prompt,
            Default::default(),
            Vec::new(),
            |c| {
                c.notice(&Notice::new(
                    "handed_from",
                    json!({"name": from["name"], "account": old_account, "title": from["title"]}),
                    notice,
                ));
                if let Some(way) = &way {
                    c.notice(&way_notice(way, &old_name));
                }
                c.handed_from = Some(from);
            },
        )?;
        let asked = matches!(first, First::Asked);
        self.with_chat(&old_key, |e| {
            e.chat.close_open();
            // A balance card asking the way on: answered, another account (v2's balanceOther).
            e.chat.balance_handed_over();
            e.chat.notice(&Notice::new(
                "handed_to",
                json!({"account": account, "name": nickname}),
                format!(
                    "Handed over to {account} ({nickname}). This chat closes once {nickname} is \
                     at work; it stays in the history."
                ),
            ));
            // The request is no message of the user's (its label says so): it does not keep
            // the chat open.
            let summary = asked.then(|| {
                let at = e.chat.items.len();
                let mut item = Map::new();
                item.insert("kind".into(), json!("user"));
                item.insert("text".into(), json!(SUMMARY_REQUEST));
                item.insert("label".into(), json!("Handover"));
                e.chat.add_item(item);
                e.session
                    .queue
                    .push_back(Waiting::new(SUMMARY_REQUEST, true));
                if e.session.agent.is_none() && e.chat.state == "idle" {
                    self.start_again(e);
                }
                at
            });
            e.session.handover = Some(Handover {
                next: key.clone(),
                seen: e.chat.items.len(),
                ready_since: None,
                summary,
            });
            e.chat
                .set_handed_to(json!({"chat": key, "name": nickname, "account": account}));
        });
        if asked {
            self.next_turn(&old_key);
        }
        Ok(json!({"chat": key, "nickname": nickname, "state": "starting", "from": old_key}))
    }

    /// The summary the old chat's agent was asked for ([`Handover::summary`]), once its turn has
    /// ended: the new chat's first message, with a notice saying which way the handover took.
    fn deliver_summaries(self: &Arc<Self>) {
        let mut sends = Vec::new();
        {
            let mut chats = self.chats.lock().unwrap();
            let keys: Vec<String> = chats
                .iter()
                .filter(|(_, e)| {
                    e.session
                        .handover
                        .as_ref()
                        .is_some_and(|h| h.summary.is_some())
                })
                .map(|(k, _)| k.clone())
                .collect();
            for k in keys {
                let e = chats.get_mut(&k).expect("listed above");
                let at = e
                    .session
                    .handover
                    .as_ref()
                    .and_then(|h| h.summary)
                    .unwrap_or(0);
                let waiting = at_work_state(e) || e.session.busy || !e.session.queue.is_empty();
                if waiting {
                    continue;
                }
                let reply: Vec<&str> = e.chat.items[at..]
                    .iter()
                    .filter(|i| i["kind"] == "agent")
                    .filter_map(|i| i["text"].as_str())
                    .collect();
                let reply = reply.join("\n\n");
                let way = match (e.chat.outcome(), reply.trim().is_empty()) {
                    ("done", false) => Way::Summary,
                    ("limit", _) => Way::SummaryByNext("limit"),
                    _ => Way::SummaryByNext("failed"),
                };
                let body = match way {
                    Way::Summary => reply,
                    _ => e.chat.transcript(),
                };
                let name = e.chat.nickname.chars().take(40).collect::<String>();
                let h = e.session.handover.as_mut().expect("listed above");
                h.summary = None;
                h.seen = e.chat.items.len();
                sends.push((h.next.clone(), handover_prompt(way, &body), name));
            }
        }
        for (next, (prompt, way), name) in sends {
            self.with_chat(&next, |e| e.chat.notice(&way_notice(&way, &name)));
            let mut args = Map::new();
            args.insert("chat".into(), json!(next));
            args.insert("text".into(), json!(prompt));
            let _ = self.chat_send(&args);
        }
    }

    /// Starts the chat's agent now (it has none), taking up its saved session when it can.
    fn start_again(self: &Arc<Self>, e: &mut Entry) {
        if let Some(sid) = e.session.session_id.take() {
            e.session.saved_session = Some(sid.0);
        }
        e.chat.set_state("starting");
        let me = self.clone();
        let (k, account, folder) = (
            e.chat.key.clone(),
            e.chat.account.clone(),
            e.chat.folder.clone(),
        );
        tokio::spawn(async move { me.open_session(k, account, folder).await });
    }

    /// `chat.restart`: a failed chat's agent starts again now and takes up its session, as v2's
    /// "Start again" (no message needed); what was left of the old agent ends first.
    fn restart_chat(self: &Arc<Self>, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.restart needs chat"))?;
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        if e.chat.state != "failed" || e.chat.closed {
            let why = if e.chat.closed {
                "closed (chat.resume opens it)".to_string()
            } else {
                e.chat.state.clone()
            };
            return Err(bad(format!(
                "only a failed chat is started again; this one is {why}"
            )));
        }
        if let Some(old) = e.session.agent.take() {
            tokio::spawn(async move { old.shutdown_with(Duration::from_secs(1)).await });
        }
        e.session.busy = false;
        self.start_again(e);
        Ok(json!({"chat": e.chat.key, "state": e.chat.state}))
    }

    /// A chat's MCP servers for the session it opens now (98k3ly, v2's `forSession`): those
    /// [`chat_servers`] picks for its account and folder, with Faustian's own as
    /// [`Hub::team_servers`] makes it (a new token) in its place, kept as the chat's
    /// `mcp_given`. The hub's log says their names, and those left out for a missing command:
    /// never a value of theirs.
    async fn session_servers(
        &self,
        key: &str,
        account: &str,
        folder: &str,
        agent: &faustian_agent::Agent,
    ) -> Vec<Value> {
        use crate::mcp::servers::{Caps, Pick};
        let can = &agent.init_result()["agentCapabilities"]["mcpCapabilities"];
        let caps = Caps {
            http: team_ops::takes_http(agent),
            sse: can["sse"] == true,
        };
        let (root, a, f) = (self.root.clone(), account.to_string(), folder.to_string());
        let chosen = self
            .with_chat(key, |e| e.chat.mcp.clone())
            .unwrap_or_default();
        let picked_with = chosen.clone();
        let given = tokio::task::spawn_blocking(move || chat_servers(&root, &a, &f, caps, &chosen))
            .await
            .unwrap_or_default();
        let mut list = Vec::new();
        let mut own = false;
        for p in &given.picks {
            match p {
                Pick::Builtin => {
                    own = true;
                    list.extend(self.team_servers(key, caps.http));
                }
                Pick::Server { entry, .. } => list.push(entry.clone()),
            }
        }
        if !own {
            // Turned off, or not for this account: no token of an earlier session stays good.
            self.with_chat(key, |e| e.session.team_token = None);
        }
        crate::errln!("{}", given_line(key, &given));
        self.with_chat(key, |e| {
            let s = &mut e.session;
            s.mcp_given = list.clone();
            s.mcp_chosen = Some(picked_with);
            s.mcp_caps = Some(caps);
            s.mcp_failed.clear();
            s.mcp_auth.clear();
        });
        list
    }

    async fn open_session(self: Arc<Self>, key: String, account: String, folder: String) {
        // A chat.close meanwhile ends this start (and nothing of it reaches the chat).
        let closes = self.with_chat(&key, |e| e.session.closes);
        let fail = |me: &Arc<Self>, why: Notice| {
            me.with_chat(&key, |e| {
                if Some(e.session.closes) != closes {
                    return;
                }
                let why = waiting_said(why, !e.session.queue.is_empty());
                e.chat.close_open();
                e.chat.start_notice(&why);
                e.chat.fail_start(why.code);
                me.team_not_started(e, &why);
            });
        };
        // What is missing, one step at a time and each with its own command: the `claude`
        // command (the sign-in runs it), what the adapter needs, then the sign-in.
        let signed_in = self.may_start_as(&account);
        if let Some(why) = setup_needed(&self.root, signed_in)
            .or_else(|| sign_in_needed(&self.root, &account, signed_in))
        {
            return fail(&self, why);
        }
        // Installed and signed in: what said otherwise is done with.
        self.with_chat(&key, |e| {
            if Some(e.session.closes) == closes {
                e.chat.steps_done();
            }
        });
        let opts = ClaudeOpts {
            data_root: self.root.clone(),
            account_dir: Some(agent::account_dir(&self.root, &account)),
            cwd: PathBuf::from(&folder),
            ..ClaudeOpts::default()
        };
        let mut spec = match agent::claude_spec(&opts) {
            Ok(spec) => spec,
            Err(e) => {
                let error = e.to_string();
                let text = then_again(&error);
                return fail(
                    &self,
                    Notice::new("start_failed", json!({"error": error}), text),
                );
            }
        };
        if let Some(f) = &spec.adapter_fallback {
            (self.say)(
                "adapter.fallback",
                json!({"chat": key, "entry": f.entry.display().to_string()}),
            );
        }
        self.with_chat(&key, |e| {
            if let Some(v) = &spec.version {
                e.chat.notice(&Notice::new(
                    "adapter_version",
                    json!({
                        "found": v.found,
                        "tried": agent::ADAPTER_VERSION,
                        "install": agent::install_hint(&self.root),
                    }),
                    format!(
                        "{} If something does not work, install that one: {}",
                        v.text(),
                        agent::install_hint(&self.root)
                    ),
                ));
            }
            if let Some(f) = &spec.adapter_fallback {
                e.chat.notice(&Notice::new(
                    "adapter_from_v2",
                    json!({"path": f.dir.display().to_string(), "command": f.install}),
                    f.text(),
                ));
            }
            for n in &spec.notes {
                e.chat
                    .notice(&Notice::new("agent_note", json!({"note": n}), n.clone()));
            }
        });
        let limit = start_limit();
        // `during`: starting, loading (its earlier session) or opening (a session).
        let too_slow = |during: &str, what: &str| {
            let seconds = limit.as_secs_f64().ceil();
            Notice::new(
                "agent_too_slow",
                json!({"seconds": seconds, "during": during, "install": agent::install_hint(&self.root)}),
                format!(
                    "The agent did not answer within {seconds} s while {what}. {}",
                    reinstall_hint(&self.root)
                ),
            )
        };
        // Every permission question waits for `permission.answer`. A start that takes too long
        // is dropped, and its process with it.
        // Its place in the hub's tree, its cgroup made first (o29j8t).
        let slot = self.tree.slot(Some(key.as_str()));
        spec.cgroup = slot.procs.clone();
        #[cfg(windows)]
        {
            spec.job = slot.job.clone();
        }
        let (agent, mut events) =
            match tokio::time::timeout(limit, Agent::start(spec, PermissionPolicy::Ask)).await {
                Ok(Ok(started)) => started,
                Ok(Err(e)) => {
                    return fail(
                        &self,
                        Notice::new(
                            "agent_did_not_start",
                            {
                                let mut args = did_not_start_kind(&e);
                                args.insert("error".into(), json!(e.to_string()));
                                args.insert(
                                    "install".into(),
                                    json!(agent::install_hint(&self.root)),
                                );
                                Value::Object(args)
                            },
                            format!(
                                "The agent did not start: {e}. {}",
                                reinstall_hint(&self.root)
                            ),
                        ),
                    );
                }
                Err(_) => return fail(&self, too_slow("starting", "starting")),
            };
        let agent = Arc::new(agent);
        self.tree.started(slot, &agent);
        let kept = self.with_chat(&key, |e| {
            let open = Some(e.session.closes) == closes;
            if open {
                e.session.agent = Some(agent.clone());
                // A new process: its sessions' costs start again.
                e.session.cost = None;
            }
            open
        });
        if kept != Some(true) {
            // Closed while it started.
            agent.shutdown_with(Duration::from_secs(1)).await;
            return;
        }
        // The agent's events, one at a time in its order: a turn's text before its end. Once
        // the chat is closed (another agent or none), what this one still says is dropped.
        let weak = self.me.clone();
        let k = key.clone();
        let mine = Arc::downgrade(&agent);
        tokio::spawn(async move {
            while let Some(ev) = events.recv().await {
                let Some(me) = weak.upgrade() else { break };
                let Some(a) = mine.upgrade() else { break };
                if me.is_current(&k, &a) {
                    me.on_agent(&k, ev);
                }
            }
            // Its process ended (or the hub let it go): the terminal its commands showed in ends
            // with it (m8yolw), unless the chat's next agent shows in it already.
            if let Some(me) = weak.upgrade() {
                let next = me.with_chat(&k, |e| {
                    e.session
                        .agent
                        .as_ref()
                        .is_some_and(|a| !std::ptr::eq(Arc::as_ptr(a), mine.as_ptr()))
                });
                if next != Some(true) {
                    me.terms.agent_ended(&k);
                }
            }
        });
        // Its MCP servers: Faustian's own, with a token for this session, and the others found
        // for its account and folder.
        let servers = self.session_servers(&key, &account, &folder, &agent).await;
        // A chat loaded from disk (or closed): take its agent session up again if it can.
        let saved = self
            .with_chat(&key, |e| e.session.saved_session.clone())
            .flatten();
        if let Some(old) = saved {
            let old = SessionId(old);
            let why = if agent.can_load_session() {
                let loaded = tokio::time::timeout(
                    limit,
                    agent.load_session_with(&old, Path::new(&folder), &servers),
                )
                .await;
                if !self.is_current(&key, &agent) {
                    return;
                }
                let Ok(loaded) = loaded else {
                    self.with_chat(&key, |e| e.session.agent = None);
                    fail(&self, too_slow("loading", "taking up its session"));
                    agent.shutdown_with(Duration::from_secs(1)).await;
                    return;
                };
                match loaded {
                    Ok(()) => return self.session_opened(&key, &agent, old).await,
                    Err(e) => (
                        e.to_string(),
                        format!("the agent could not take up its earlier session ({e})"),
                    ),
                }
            } else {
                (
                    String::new(),
                    "this agent cannot take up its earlier session".to_string(),
                )
            };
            let (error, why) = why;
            self.with_chat(&key, |e| {
                e.chat.notice(&Notice::new(
                    "session_not_resumed",
                    json!({"error": error}),
                    format!("{why}; it starts a new one, without the conversation above."),
                ));
            });
        }
        let opened = tokio::time::timeout(
            limit,
            agent.new_session(
                Path::new(&folder),
                &SessionOpts {
                    mcp_servers: servers,
                    ..SessionOpts::default()
                },
            ),
        )
        .await;
        if !self.is_current(&key, &agent) {
            return;
        }
        let why = match opened {
            Ok(Ok(sid)) => Ok(sid),
            // Tried as the folder could not say (`may_start_as`): the adapter says the account
            // is not signed in.
            Ok(Err(e)) if e.is_auth_required() => {
                // Its "not signed in" is kept now: the adapter's `_auth/status_update` that said
                // it too comes on the events, maybe after the next message, whose start it must
                // hold back.
                self.auth_refused(&account);
                Err(sign_in_refused(&self.root, &account, &e.to_string()))
            }
            Ok(Err(e)) => Err(Notice::new(
                "session_failed",
                json!({
                    "error": e.to_string(),
                    "command": agent::sign_in_command(&agent::account_dir(&self.root, &account)),
                    "then": agent::sign_in_then(&agent::account_dir(&self.root, &account)).unwrap_or_default(),
                }),
                format!(
                    "The agent could not open a session: {e}. {}",
                    session_hint(&self.root, &account)
                ),
            )),
            Err(_) => Err(too_slow("opening", "opening a session")),
        };
        let sid = match why {
            Ok(sid) => sid,
            Err(why) => {
                // The process (and the Claude Code under it) must not outlive the failed chat.
                self.with_chat(&key, |e| e.session.agent = None);
                fail(&self, why);
                agent.shutdown_with(Duration::from_secs(1)).await;
                return;
            }
        };
        self.session_opened(&key, &agent, sid).await;
    }

    /// The agent's session is open: the chat takes its settings, set back first from a mode
    /// that acts without asking (the hub never starts a chat in one; an agent that cannot be set
    /// back is stopped), and its waiting message goes.
    async fn session_opened(self: &Arc<Self>, key: &str, agent: &Arc<Agent>, sid: SessionId) {
        let rows = options::parse(&agent.config_options(&sid));
        let mut notice = None;
        if let Some((id, value, from, to)) = options::safe_start(&rows) {
            let set =
                tokio::time::timeout(start_limit(), agent.set_config_option(&sid, &id, &value))
                    .await;
            if !self.is_current(key, agent) {
                return;
            }
            let still = match &set {
                Ok(Ok(now)) => options::safe_start(&options::parse(now)).is_some(),
                _ => true,
            };
            if still {
                let why = match set {
                    Ok(Err(e)) => format!(" ({e})"),
                    _ => String::new(),
                };
                self.with_chat(key, |e| e.session.agent = None);
                let error = why
                    .trim_start_matches(" (")
                    .trim_end_matches(')')
                    .to_string();
                self.with_chat(key, |e| {
                    e.chat.close_open();
                    e.chat.notice(&Notice::new(
                        "auto_mode_stuck",
                        json!({"from": from, "to": to, "error": error}),
                        format!(
                            "The agent started in {from}, which acts without asking, and could \
                             not be set to {to}{why}; it was stopped. Send your message again to \
                             start it anew."
                        ),
                    ));
                    e.chat.fail_start("auto_mode_stuck");
                });
                agent.shutdown_with(Duration::from_secs(1)).await;
                return;
            }
            notice = Some(Notice::new(
                "auto_mode_set_back",
                json!({"from": from, "to": to}),
                format!(
                    "The agent started in {from}, which acts without asking; the chat is set to \
                     {to}. Choose another mode in the chat's settings."
                ),
            ));
        }
        // The settings agent.start asked for; one the agent does not offer is said, not set.
        let mut notes: Vec<Notice> = notice.into_iter().collect();
        let picks = self
            .with_chat(key, |e| std::mem::take(&mut e.session.start_with))
            .unwrap_or_default();
        for (kind, value) in picks {
            let rows = options::parse(&agent.config_options(&sid));
            let (id, value) = match start_setting(&rows, kind, &value) {
                Ok(Some(set)) => set,
                Ok(None) => continue,
                Err(why) => {
                    notes.push(why);
                    continue;
                }
            };
            let set =
                tokio::time::timeout(start_limit(), agent.set_config_option(&sid, &id, &value))
                    .await;
            if !self.is_current(key, agent) {
                return;
            }
            match set {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => notes.push(Notice::new(
                    "setting_failed",
                    json!({"kind": kind, "value": value, "error": e.to_string()}),
                    format!("The {kind} could not be set to {value:?}: {e}."),
                )),
                Err(_) => notes.push(Notice::new(
                    "setting_failed",
                    json!({"kind": kind, "value": value, "error": ""}),
                    format!(
                        "The {kind} could not be set to {value:?}: the agent did not answer in time."
                    ),
                )),
            }
        }
        // A chat whose agent stopped (asleep, closed, or a hub that started again): its settings
        // again, said nowhere (v2's restoreOptions); one the agent refuses stays the agent's. A
        // mode that acts without asking only as the user chose it, confirming, in this hub.
        let wanted = self
            .with_chat(key, |e| std::mem::take(&mut e.chat.kept_settings))
            .unwrap_or_default();
        for crate::chats::Kept {
            id,
            value,
            automatic,
        } in wanted
        {
            let rows = options::parse(&agent.config_options(&sid));
            let Some(now) = rows.iter().find(|o| o["id"] == id.as_str()) else {
                continue;
            };
            let offered = now["choices"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|c| c["value"] == value.as_str());
            if now["current"] == value.as_str()
                || !offered
                || (options::is_automatic(now, &value) && !automatic)
            {
                continue;
            }
            let _ = tokio::time::timeout(start_limit(), agent.set_config_option(&sid, &id, &value))
                .await;
            if !self.is_current(key, agent) {
                return;
            }
        }
        let rows = options::parse(&agent.config_options(&sid));
        self.with_chat(key, |e| {
            for n in &notes {
                e.chat.notice(n);
            }
            e.chat.set_options(rows);
            e.chat.set_can_steer(agent.can_steer());
            e.session.session_id = Some(sid.clone());
            e.session.saved_session = None;
            e.chat.set_state("idle");
        });
        // A choice of its MCP servers made while it started: now, if nothing else waits.
        self.mcp_due(key);
        // An item's chat: its runtime row gets the session id (v2 takes the chat up by it).
        // After the chat has it: one bound meanwhile writes it itself ([`Hub::bind_item_chat`]).
        let bound = self.item_chats.lock().unwrap().get(key).cloned();
        if let Some(b) = bound {
            let _ = tokio::task::block_in_place(|| {
                crate::projects::start::session_known(&b, key, &sid.0)
            });
        }
        self.next_turn(key);
    }

    /// `chat.setOption`, as v2's: a chat's model, reasoning effort or mode for its next turns,
    /// each a choice its agent offers, by its key or nickname; never a mode that acts without
    /// asking (that is `chat.option` with `confirmed`). The same rules as the team's
    /// `set_chat_option` ([`team_ops::option_asks`], `set_options`); answered once the agent has
    /// them.
    fn chat_set_option(self: &Arc<Self>, conn: &Conn, id: u64, args: &Map<String, Value>) {
        let go = (|| {
            // Automatic approval is no option here: it is `chat.autoApprove`, the app's alone.
            let auto = args.contains_key("autoApprove")
                || args.get("option").and_then(Value::as_str) == Some("autoApprove");
            if auto {
                proven_window(conn, "chat.setOption")?;
                return Err(bad(
                    "chat.setOption: automatic approval is chat.autoApprove's, not an option",
                ));
            }
            let why =
                faustian_proto::check_args("chat.setOption", Some(&Value::Object(args.clone())));
            if !why.is_empty() {
                return Err(bad(why));
            }
            let given = team_ops::option_asks(args).map_err(notice_error)?;
            let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
            let (key, agent, sid, rows) = {
                let mut chats = self.chats.lock().unwrap();
                let e = Self::chat_of(&mut chats, name)?;
                team_ops::running(e).map_err(notice_error)?
            };
            self.set_options(key, agent, sid, rows, given)
                .map_err(notice_error)
        })();
        match go {
            Err(e) => conn.reply(id, Err(e)),
            Ok(later) => {
                let conn = conn.clone();
                tokio::spawn(async move { conn.reply(id, later.await.map_err(notice_error)) });
            }
        }
    }

    /// `chat.option`: sets one of the chat's settings on its agent (answered once the agent
    /// has). A mode that acts without asking needs `confirmed` ("yes" or its value).
    fn set_option(self: &Arc<Self>, conn: &Conn, id: u64, args: &Map<String, Value>) {
        let go = (|| {
            let name = args
                .get("chat")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("chat.option needs chat"))?;
            let option = args
                .get("option")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("chat.option needs option"))?;
            let value = args
                .get("value")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("chat.option needs value"))?;
            let mut chats = self.chats.lock().unwrap();
            let e = Self::chat_of(&mut chats, name)?;
            let row = e
                .chat
                .options
                .iter()
                .find(|o| o["id"] == option)
                .ok_or_else(|| {
                    HubError::new(
                        ErrorCode::NotFound,
                        format!(
                            "the chat has no setting {option:?} (its agent may not be running)"
                        ),
                    )
                })?;
            let choice = row["choices"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| c["value"] == value)
                .ok_or_else(|| bad(format!("{value:?} is not a choice of {option:?}")))?;
            if options::is_automatic(row, value) {
                let confirmed = args.get("confirmed").and_then(Value::as_str);
                if !matches!(confirmed, Some(c) if c == "yes" || c == value) {
                    let label = choice["name"].as_str().unwrap_or(value);
                    return Err(HubError::new(
                        ErrorCode::NeedsConfirm,
                        format!(
                            "{label} lets the agent act without asking; send confirmed: \"yes\" \
                             to choose it"
                        ),
                    ));
                }
            }
            let (Some(agent), Some(sid)) = (e.session.agent.clone(), e.session.session_id.clone())
            else {
                return Err(HubError::new(
                    ErrorCode::Failed,
                    "the chat's agent is not running",
                ));
            };
            Ok((
                e.chat.key.clone(),
                agent,
                sid,
                option.to_string(),
                value.to_string(),
            ))
        })();
        let (key, agent, sid, option, value) = match go {
            Ok(go) => go,
            Err(e) => return conn.reply(id, Err(e)),
        };
        let me = self.arc();
        let conn = conn.clone();
        tokio::spawn(async move {
            let set = tokio::time::timeout(
                start_limit(),
                agent.set_config_option(&sid, &option, &value),
            )
            .await;
            let r = match set {
                Ok(Ok(now)) => {
                    let rows = options::parse(&now);
                    if me.is_current(&key, &agent) {
                        me.with_chat(&key, |e| e.chat.set_options(rows.clone()));
                    }
                    Ok(json!({"chat": key, "options": rows}))
                }
                Ok(Err(e)) => Err(HubError::new(
                    ErrorCode::Failed,
                    format!("the agent did not take it: {e}"),
                )),
                Err(_) => Err(HubError::new(
                    ErrorCode::Failed,
                    "the agent did not answer in time",
                )),
            };
            conn.reply(id, r);
        });
    }

    /// `chat.balanceFree {chat, item}`: "Continue on a free model" on a balance card (v2's
    /// `continueFree`). The card's free model is set on the agent; when it takes it, the card
    /// says `free`, a notice says which model, and the message the turn failed on goes again.
    /// When it does not, the card asks again and a notice says so.
    fn balance_free(self: &Arc<Self>, conn: &Conn, id: u64, args: &Map<String, Value>) {
        let go = (|| {
            let name = args
                .get("chat")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("chat.balanceFree needs chat"))?;
            let item = args
                .get("item")
                .and_then(Value::as_str)
                .ok_or_else(|| bad("chat.balanceFree needs item"))?;
            let mut chats = self.chats.lock().unwrap();
            let e = Self::chat_of(&mut chats, name)?;
            let n = e
                .chat
                .items
                .iter()
                .position(|i| i["id"] == item && i["kind"] == "balance")
                .ok_or_else(|| {
                    HubError::new(ErrorCode::NotFound, format!("no balance card {item:?}"))
                })?;
            let card = &e.chat.items[n];
            if card["state"] != "ask" {
                return Err(HubError::new(
                    ErrorCode::Conflict,
                    format!("the balance card is answered already ({})", card["state"]),
                ));
            }
            let free = card["free"].clone();
            let (Some(option), Some(value)) = (free["id"].as_str(), free["value"].as_str()) else {
                return Err(HubError::new(
                    ErrorCode::Refused,
                    "the agent offers no free model here",
                ));
            };
            let (Some(agent), Some(sid)) = (e.session.agent.clone(), e.session.session_id.clone())
            else {
                return Err(HubError::new(
                    ErrorCode::Failed,
                    "the chat's agent is not running",
                ));
            };
            e.chat.update_item(n, |i| {
                i.insert("state".into(), json!("switching"));
            });
            Ok((
                e.chat.key.clone(),
                n,
                agent,
                sid,
                option.to_string(),
                value.to_string(),
                free["name"].as_str().unwrap_or(value).to_string(),
                e.chat.items[n]["retry"].as_str().unwrap_or("").to_string(),
            ))
        })();
        let (key, n, agent, sid, option, value, label, retry) = match go {
            Ok(go) => go,
            Err(e) => return conn.reply(id, Err(e)),
        };
        let me = self.arc();
        let conn = conn.clone();
        tokio::spawn(async move {
            let set = tokio::time::timeout(
                start_limit(),
                agent.set_config_option(&sid, &option, &value),
            )
            .await;
            let rows = match set {
                Ok(Ok(now)) => Some(options::parse(&now)),
                _ => None,
            };
            let taken = rows.as_ref().is_some_and(|rows| {
                rows.iter()
                    .any(|o| o["id"] == option.as_str() && o["current"] == value.as_str())
            });
            let current = me.is_current(&key, &agent);
            me.with_chat(&key, |e| {
                if let Some(rows) = rows.filter(|_| current) {
                    e.chat.set_options(rows);
                }
                e.chat.update_item(n, |i| {
                    i.insert("state".into(), json!(if taken { "free" } else { "ask" }));
                });
                e.chat.notice(&if taken {
                    Notice::new(
                        "balance_free_on",
                        json!({"model": value, "name": label}),
                        format!("The free model {label} is on."),
                    )
                } else {
                    Notice::new(
                        "balance_free_refused",
                        json!({"model": value}),
                        "The agent did not take the free model; pick another account.",
                    )
                });
            });
            if taken && !retry.is_empty() {
                let mut again = Map::new();
                again.insert("chat".into(), json!(key));
                again.insert("text".into(), json!(retry));
                let _ = me.chat_send(&again);
            }
            conn.reply(id, Ok(json!({"chat": key, "free": taken})));
        });
    }

    /// Whether `agent` is still the chat's (not closed since).
    fn is_current(&self, key: &str, agent: &Arc<Agent>) -> bool {
        self.with_chat(key, |e| {
            e.session
                .agent
                .as_ref()
                .is_some_and(|a| Arc::ptr_eq(a, agent))
        }) == Some(true)
    }

    /// `chat.forget`: the file goes first (a chat that cannot be deleted stays as it was).
    fn forget_chat(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.forget needs chat"))?;
        let _saving = self.saving.lock().unwrap();
        let mut chats = self.chats.lock().unwrap();
        let key = Self::chat_of(&mut chats, name).map(|e| e.chat.key.clone())?;
        if let Some(n) = crate::store::number_of(&key) {
            self.store
                .remove(n)
                .map_err(|e| HubError::new(ErrorCode::Failed, format!("the chat's file: {e}")))?;
        }
        self.cancel_cards(&mut chats, &key);
        self.forget_pairs(&key);
        let mut e = chats.remove(&key).expect("found above");
        self.team_cut(&mut chats, &key, true);
        team_ops::starter_closed(&mut chats, &key, true);
        cancel_perms(&mut e);
        let agent = e.session.agent.take();
        if !e.chat.closed {
            // A closed chat left the open list already.
            let mut events = self.events.lock().unwrap();
            events.gone(&key);
            events.list(Self::summaries(&chats));
        }
        // What the hub copied for it goes with it, but not one another chat still names.
        let own = e.chat.kept_copies();
        let left_over = crate::attach::left_over(
            &self.root,
            Path::new(&e.chat.folder),
            own.iter(),
            |p| e.chat.mentions(p),
            |p| chats.values().any(|o| o.chat.mentions(p)),
        );
        drop(chats);
        for p in left_over {
            let _ = std::fs::remove_file(p);
        }
        if let Some(a) = agent {
            tokio::spawn(async move { a.shutdown_with(Duration::from_secs(1)).await });
        }
        Ok(json!({"chat": key}))
    }

    /// `chat.unqueue`: the waiting message at `index` (the meta's `queued`, oldest first) is taken
    /// back, not sent; the chat keeps no item of it. With `text`, only if that message is still
    /// the one there (it may have been sent meanwhile); its text (for the message box) and the
    /// messages waiting after it.
    fn unqueue(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let mut chats = self.chats.lock().unwrap();
        let e = Self::find_named(&mut chats, "chat.unqueue", args)?;
        let (_, taken) = take_waiting(e, "chat.unqueue", args)?;
        let answer = json!({"chat": e.chat.key, "text": taken.text, "queued": e.chat.queued});
        // Another agent's message taken back: who sent it hears so.
        if let Some(msg) = taken.from.as_ref().and_then(|f| f.msg) {
            let key = e.chat.key.clone();
            self.team_drop(msg, team_ops::taken_back(&key));
        }
        Ok(answer)
    }

    /// The chat `args` names (its `chat`), or why not.
    fn find_named<'a>(
        chats: &'a mut BTreeMap<String, Entry>,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<&'a mut Entry, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad(format!("{op} needs chat")))?;
        Self::chat_of(chats, name)
    }

    /// `chat.steer`: the waiting message at `index` goes into the running turn instead of
    /// waiting for its end (ACP `_session/steering`, when the agent can); its user item comes
    /// once the agent took it. When the agent does not take it in (the turn ended meanwhile), it
    /// waits again in its place: `outcome` says which.
    fn steer_queued(self: &Arc<Self>, conn: &Conn, id: u64, args: &Map<String, Value>) {
        // A held message (it waited when the hub ended or the chat was closed): the user sends
        // it now. With no turn running it goes at once (its agent starts if it is asleep); with
        // one running that the agent cannot take it into, it goes after that turn.
        let held = (|| -> Option<Result<(String, &'static str), HubError>> {
            let mut chats = self.chats.lock().unwrap();
            let e = match Self::find_named(&mut chats, "chat.steer", args) {
                Ok(e) => e,
                Err(err) => return Some(Err(err)),
            };
            let index = args.get("index").and_then(Value::as_u64)? as usize;
            if !e.session.queue.get(index)?.held {
                return None;
            }
            let running =
                e.session.busy && matches!(e.chat.state.as_str(), "running" | "permission");
            let can = e.session.agent.as_ref().is_some_and(|a| a.can_steer());
            if running && can {
                return None;
            }
            let (_, mut w) = match take_waiting(e, "chat.steer", args) {
                Ok(t) => t,
                Err(err) => return Some(Err(err)),
            };
            w.held = false;
            let at = e.session.queue.iter().take_while(|w| w.held).count();
            e.session.queue.insert(at, w);
            set_waiting(e);
            let back = self.reopen(e);
            if e.session.agent.is_none() && matches!(e.chat.state.as_str(), "idle" | "failed") {
                self.start_again(e);
            }
            let key = e.chat.key.clone();
            if back {
                team_ops::starter_closed(&mut chats, &key, false);
            }
            Some(Ok((key, if running { "queued" } else { "sent" })))
        })();
        match held {
            Some(Err(e)) => return conn.reply(id, Err(e)),
            Some(Ok((key, outcome))) => {
                self.next_turn(&key);
                let queued = self
                    .with_chat(&key, |e| e.chat.queued.clone())
                    .unwrap_or_default();
                return conn.reply(
                    id,
                    Ok(json!({"chat": key, "outcome": outcome, "queued": queued})),
                );
            }
            None => {}
        }
        let go = (|| {
            let mut chats = self.chats.lock().unwrap();
            let e = Self::find_named(&mut chats, "chat.steer", args)?;
            let agent = e.session.agent.clone();
            let sid = e.session.session_id.clone();
            let (Some(agent), Some(sid), true) = (
                agent,
                sid,
                e.session.busy && matches!(e.chat.state.as_str(), "running" | "permission"),
            ) else {
                return Err(bad("no turn is running to take the message in"));
            };
            if !agent.can_steer() {
                return Err(HubError::new(
                    ErrorCode::Refused,
                    "the chat's agent cannot take a message into a running turn",
                ));
            }
            let (index, waiting) = take_waiting(e, "chat.steer", args)?;
            if !waiting.steerable() {
                e.session.queue.insert(index, waiting);
                set_waiting(e);
                return Err(HubError::new(
                    ErrorCode::Refused,
                    "a message with attachments, or another agent's, goes as its own turn, not into the running one",
                ));
            }
            Ok((e.chat.key.clone(), agent, sid, index, waiting))
        })();
        let (key, agent, sid, index, waiting) = match go {
            Ok(go) => go,
            Err(e) => return conn.reply(id, Err(e)),
        };
        let me = self.arc();
        let conn = conn.clone();
        tokio::spawn(async move {
            let taken = me.steer_in(&key, &agent, &sid, index, waiting).await;
            let queued = me
                .with_chat(&key, |e| e.chat.queued.clone())
                .unwrap_or_default();
            let outcome = if taken { "injected" } else { "queued" };
            conn.reply(
                id,
                Ok(json!({"chat": key, "outcome": outcome, "queued": queued})),
            );
        });
    }

    /// A waiting message into the running turn (`_session/steering`): taken, its user item
    /// follows what the agent said so far and comes before what it says after taking it (the
    /// agent's answer is an event in its order, [`AgentEvent::Steered`]); not (the agent would
    /// not, or the turn ended meanwhile), it waits at `index` again as before, and goes when the
    /// turn is over. An answer that never comes (the agent took too long, or ended) leaves the
    /// message waiting too: it is never lost.
    async fn steer_in(
        self: &Arc<Self>,
        key: &str,
        agent: &Arc<Agent>,
        sid: &SessionId,
        index: usize,
        waiting: Waiting,
    ) -> bool {
        let tag = self.next_steer.fetch_add(1, Ordering::Relaxed);
        let text = waiting.text.clone();
        let asked = self
            .with_chat(key, |e| {
                e.session.steering.insert(tag, (waiting, index));
            })
            .is_some();
        if !asked {
            return false;
        }
        let steered = tokio::time::timeout(start_limit(), agent.steer(sid, &text, tag)).await;
        let taken = matches!(steered, Ok(Ok(true)));
        // Still there: no answer came as an event. Taken out and shown (or put back) while the
        // chat is held once, so the agent's next words cannot come between: the event of the
        // answer, handled meanwhile, finds nothing to show (meta.rs:542 on Linux CI).
        let put_back_one = self
            .with_chat(key, |e| {
                let (waiting, index) = e.session.steering.remove(&tag)?;
                if taken {
                    show_joining(e, &waiting);
                    Some(false)
                } else {
                    put_back(e, waiting, index);
                    Some(true)
                }
            })
            .flatten()
            == Some(true);
        if put_back_one {
            self.next_turn(key);
        }
        taken
    }

    /// `chat.flag`: a mark set or cleared; the list says so at once.
    fn flag_chat(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.flag needs chat"))?;
        let flag = args
            .get("flag")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.flag needs flag"))?;
        let on = args
            .get("on")
            .and_then(Value::as_bool)
            .ok_or_else(|| bad("chat.flag needs on"))?;
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        let mark = match flag {
            "starred" => &mut e.chat.starred,
            "important" => &mut e.chat.important,
            other => return Err(bad(format!("no flag {other:?}: starred or important"))),
        };
        if *mark != on {
            *mark = on;
            e.chat.dirty = true;
        }
        let key = e.chat.key.clone();
        self.events.lock().unwrap().list(Self::summaries(&chats));
        Ok(json!({"chat": key, "flag": flag, "on": on}))
    }

    /// `chat.rename`.
    fn rename_chat(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let s = |k: &str| args.get(k).and_then(Value::as_str);
        let name = s("chat").ok_or_else(|| bad("chat.rename needs chat"))?;
        let nickname = nickname_arg(s("nickname"))?
            .ok_or_else(|| bad("chat.rename needs a nickname that is not empty"))?;
        let mut chats = self.chats.lock().unwrap();
        let key = Self::chat_of(&mut chats, name).map(|e| e.chat.key.clone())?;
        if Self::name_taken(&chats, nickname, Some(&key)) {
            return Err(nickname_taken(nickname));
        }
        let e = chats.get_mut(&key).expect("found above");
        e.chat.rename(nickname);
        Ok(json!({"chat": key, "nickname": nickname}))
    }

    /// Whether a chat other than `except` has `name` as its nickname or key.
    fn name_taken(chats: &BTreeMap<String, Entry>, name: &str, except: Option<&str>) -> bool {
        chats.values().any(|e| {
            Some(e.chat.key.as_str()) != except && (e.chat.key == name || e.chat.nickname == name)
        })
    }

    /// `chat.close`: the agent ends, the chat stays asleep with its session for the next start.
    fn close_chat(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.close needs chat"))?;
        let stop = args.get("stop").and_then(Value::as_bool) == Some(true);
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        if e.chat.closed {
            return Ok(json!({"chat": e.chat.key, "closed": true}));
        }
        let at_work = e.session.busy || has_waiting(&e.session) || at_work_state(e);
        if at_work && !stop {
            return Err(HubError::new(
                ErrorCode::NeedsConfirm,
                "the chat is at work; close it with stop: true to end its turn",
            ));
        }
        let key = e.chat.key.clone();
        self.team_cut(&mut chats, &key, true);
        self.cancel_cards(&mut chats, &key);
        let e = chats.get_mut(&key).expect("found above");
        cancel_perms(e);
        let agent = e.session.agent.take();
        let s = &mut e.session;
        // Its token goes with its agent: the next session gets a new one.
        s.team_token = None;
        s.closes += 1;
        s.busy = false;
        // What still waits is kept, held: it was the user's, and goes when they say.
        for w in s.queue.iter_mut() {
            w.held = true;
        }
        set_waiting(e);
        let s = &mut e.session;
        if let Some(sid) = s.session_id.take() {
            s.saved_session = Some(sid.0);
        }
        e.chat.close_open();
        end_tools(e);
        end_subagents(e);
        // Its settings come back when it is opened again.
        e.chat.keep_settings();
        e.chat.options.clear();
        e.chat.commands.clear();
        e.chat.can_steer = false;
        e.chat.set_state("idle");
        e.chat.fall_asleep();
        e.chat.closed = true;
        e.chat.keep();
        let key = e.chat.key.clone();
        team_ops::starter_closed(&mut chats, &key, true);
        {
            let mut events = self.events.lock().unwrap();
            events.gone(&key);
            events.list(Self::summaries(&chats));
        }
        drop(chats);
        if let Some(a) = agent {
            tokio::spawn(async move { a.shutdown_with(Duration::from_secs(1)).await });
        }
        Ok(json!({"chat": key, "closed": true}))
    }

    /// Sends the next waiting message when the agent is ready and not busy. The turn's end
    /// comes as an event ([`AgentEvent::TurnEnded`] or `TurnFailed`), which sends the next one.
    fn next_turn(self: &Arc<Self>, key: &str) {
        let go = self.with_chat(key, |e| {
            let s = &mut e.session;
            if s.busy || s.session_id.is_none() || s.agent.is_none() {
                return None;
            }
            let at = s.queue.iter().position(|w| !w.held)?;
            let next = s.queue.remove(at)?;
            set_waiting(e);
            let s = &mut e.session;
            s.busy = true;
            s.turn_no += 1;
            s.cost_before = s.cost.as_ref().map(|c| c.0);
            // A new turn: its plan is a new item.
            s.plan = None;
            e.chat.close_open();
            s.turn_hops = next.hops;
            // The user wrote to it: its same-work guards start again (v2's `userWrote`).
            if next.from.is_none() && next.label.is_none() {
                s.same_sent.clear();
                s.same_starts.clear();
            }
            s.turn_msg = next.from.as_ref().and_then(|f| f.msg);
            let agent = s.agent.clone()?;
            let text = team_ops::prompt_text(&next);
            let blocks = crate::attach::blocks(&text, &next.attachments, agent.takes_images());
            let go = (agent, s.session_id.clone()?, blocks);
            show_waiting(e, &next);
            e.chat.set_state("running");
            Some(go)
        });
        let Some(Some((agent, sid, blocks))) = go else {
            return;
        };
        // An answer or an error both come as the turn's last event; an agent that exits
        // meanwhile ends with `Exited`.
        tokio::spawn(async move {
            let _ = agent.prompt_blocks(&sid, blocks).await;
        });
    }

    fn on_agent(self: &Arc<Self>, key: &str, ev: AgentEvent) {
        if let AgentEvent::Auth { kind, label } = ev {
            return self.auth_seen(key, kind, label);
        }
        // A finished turn, to write in the token log once the chat is let go.
        let mut spent: Option<crate::usage::Turn> = None;
        // Something new said of the account's rate limit: accounts.changed, once the chat is let
        // go (its row reads every chat).
        let rate_new = std::cell::Cell::new(false);
        // A message the agent did not take into its turn waits again: the turn may be over.
        let put_back_one = std::cell::Cell::new(false);
        // The ended turn's reply, read while the chat is still held: once it is let go, a
        // message waiting may start the next turn, and its user item would hide this reply.
        let ended = std::cell::RefCell::new(None);
        // What its commands printed, for the chat's agent terminal once the chat is let go
        // (m8yolw), with the chat's name.
        let shown: std::cell::RefCell<(String, Vec<crate::term::AgentPiece>)> = Default::default();
        let turn_over = self
            .with_chat(key, |e| {
                // The agent also sends its subagents' own sessions' updates: their tool calls go in
                // the subagent's item, their text, plan, usage, settings and commands are not the
                // chat's (v2's rule).
                let main = e.session.session_id.clone();
                let from_sub =
                    |s: &SessionId| !s.0.is_empty() && main.as_ref().is_some_and(|m| m != s);
                sleeper::self_turn(&mut e.session, &ev);
                let over = match ev {
                    AgentEvent::Other { update, .. }
                        if update["sessionUpdate"] == "subagent_update" =>
                    {
                        if let Some(sub) = update["sessionId"].as_str() {
                            let n = subagent_item(e, sub);
                            e.chat
                                .update_item(n, |item| subagents::merge(item, &update));
                            count_subagents(e);
                        }
                        false
                    }
                    // The task the agent handed a subagent, or the report it sent back.
                    AgentEvent::Other { update, .. }
                        if update["sessionUpdate"] == "session_message" =>
                    {
                        let text = subagents::message_text(&update);
                        let to = update["recipientSessionId"].as_str();
                        if to.is_some() && to == main.as_ref().map(|m| m.0.as_str()) {
                            if let Some(from) = update["senderSessionId"].as_str() {
                                let n = subagent_item(e, from);
                                e.chat.update_item(n, |item| {
                                    item.insert("report".into(), json!(text));
                                });
                            }
                        } else if let Some(to) = to {
                            let n = subagent_item(e, to);
                            e.chat.update_item(n, |item| {
                                item.insert("prompt".into(), json!(text));
                            });
                            if let Some(m) = update["messageId"].as_str() {
                                e.session.task_ids.insert(m.to_string(), to.to_string());
                            }
                        }
                        false
                    }
                    // A message steered into the turn: taken, its user item now, before what the
                    // agent says after it; not, it waits again.
                    AgentEvent::Steered { tag, injected, .. } => {
                        if let Some((waiting, index)) = e.session.steering.remove(&tag) {
                            if injected {
                                show_joining(e, &waiting);
                            } else {
                                put_back(e, waiting, index);
                                put_back_one.set(true);
                            }
                        }
                        false
                    }
                    AgentEvent::Text { ref session, .. }
                    | AgentEvent::Thought { ref session, .. }
                    | AgentEvent::Other { ref session, .. }
                        if from_sub(session) =>
                    {
                        false
                    }
                    // A sign-in page's address the agent says in its own words goes masked,
                    // held back until it is whole.
                    AgentEvent::Text { text, .. } => {
                        e.chat.stream_masked("agent", &text);
                        if let Some(n) = e.chat.open_agent {
                            e.chat.hide_sign_ins(n);
                        }
                        false
                    }
                    AgentEvent::Thought { text, .. } => {
                        e.chat.stream_masked("thought", &text);
                        if let Some(n) = e.chat.open_thought {
                            e.chat.hide_sign_ins(n);
                        }
                        false
                    }
                    // A tool call is one item, changed in place by its updates.
                    AgentEvent::ToolCall {
                        session,
                        id,
                        update,
                        ..
                    }
                    | AgentEvent::ToolCallUpdate {
                        session,
                        id,
                        update,
                        ..
                    } => {
                        // Claude Code's stand-in sign-in tool of an MCP server: its page's
                        // address is kept in memory only and masked wherever it shows; the
                        // card that offers it comes after the tool's item.
                        let name =
                            mcp_signin::tool_name(&update)
                                .map(str::to_string)
                                .or_else(|| {
                                    let n = *e.session.tools.get(&id)?;
                                    e.chat.items.get(n)?["name"].as_str().map(str::to_string)
                                });
                        let mut urls = e.chat.sign_in_urls();
                        let given =
                            name.as_deref()
                                .and_then(mcp_signin::auth_server)
                                .and_then(|server| {
                                    let url =
                                        mcp_signin::first_url(&mcp_signin::output_text(&update))?;
                                    Some((server.to_string(), url))
                                });
                        let mut update = update;
                        if let Some((_, url)) = &given {
                            urls.push(url.clone());
                        }
                        if !urls.is_empty() {
                            mcp_signin::hide_in_update(&mut update, &urls);
                        }
                        let given = given.filter(|_| update["status"] != "failed");
                        if let Some(piece) = agent_piece(e, &id, &update) {
                            let mut shown = shown.borrow_mut();
                            shown.0 = e.chat.nickname.clone();
                            shown.1.push(piece);
                        }
                        if let Some(n) = name
                            .as_deref()
                            .filter(|n| mcp_signin::auth_server(n).is_none())
                        {
                            e.chat.sign_in_used(n);
                        }
                        let sub = from_sub(&session).then_some(session.0.as_str());
                        if let Some(owner) = tool_owner(&e.session, &id, &update, sub) {
                            let n = subagent_item(e, &owner);
                            e.session.nested.insert(id.clone(), owner);
                            e.chat
                                .update_item(n, |item| subagents::merge_tool(item, &id, &update));
                            if let Some((server, url)) = given {
                                e.chat.sign_in_card(&server, &url, ("toolId", &id), None);
                            }
                            return false;
                        }
                        sleeper::scheduled_call(&mut e.session, &id, &update);
                        match e.session.tools.get(&id) {
                            Some(&n) => e.chat.update_item(n, |item| tools::merge(item, &update)),
                            None => {
                                e.chat.close_open();
                                let mut item = tools::fresh(&id);
                                tools::merge(&mut item, &update);
                                let (n, _) = e.chat.add_item(item);
                                e.session.tools.insert(id.clone(), n);
                            }
                        }
                        if let Some((server, url)) = given {
                            e.chat.sign_in_card(&server, &url, ("toolId", &id), None);
                        }
                        false
                    }
                    // A page the agent hands over (ACP's URL elicitation: an MCP server's
                    // sign-in): the same card as the stand-in tool's, which answers it.
                    AgentEvent::Elicitation {
                        id,
                        url,
                        message,
                        elicitation_id,
                        ..
                    } => {
                        e.chat.close_open();
                        let server = mcp_signin::asked_server(&message).to_string();
                        let by = ("elicitationId", elicitation_id.as_str());
                        if !e.chat.sign_in_card(&server, &url, by, Some(id.0))
                            && let Some(agent) = &e.session.agent
                        {
                            agent.answer_elicitation(id, "decline");
                        }
                        false
                    }
                    AgentEvent::ElicitationDone { elicitation_id } => {
                        e.chat.sign_in_finished(&elicitation_id);
                        false
                    }
                    AgentEvent::Permission {
                        id,
                        title,
                        options,
                        answered: None,
                        tool_call,
                        ..
                    } => {
                        e.chat.close_open();
                        let title = if title.is_empty() {
                            "an action".into()
                        } else {
                            title
                        };
                        let options: Vec<Value> = options
                            .iter()
                            .map(|o| json!({"id": o.id, "name": o.name, "kind": o.kind}))
                            .collect();
                        let mut item = Map::new();
                        item.insert("kind".into(), json!("permission"));
                        item.insert("title".into(), json!(title));
                        item.insert("detail".into(), json!(tool_detail(&tool_call)));
                        if let Some(k) = tool_call["kind"].as_str().filter(|k| !k.is_empty()) {
                            item.insert(
                                "toolKind".into(),
                                json!(k.chars().take(20).collect::<String>()),
                            );
                        }
                        item.insert("options".into(), Value::Array(options));
                        item.insert("state".into(), json!("open"));
                        let (n, item_id) = e.chat.add_item(item);
                        e.session.perms.insert(item_id.clone(), (id, n));
                        // Approved by itself while the user has it on; else the user is asked.
                        if !(e.chat.auto_approve && auto_allow(e, &item_id)) {
                            e.chat.set_state("permission");
                        }
                        false
                    }
                    AgentEvent::TurnEnded { stop, usage, .. } => {
                        cancel_perms(e);
                        e.chat.close_open();
                        let s = &mut e.session;
                        let cost = s.cost.as_ref().and_then(|(now, currency)| {
                            let before = s.cost_before.take().unwrap_or(0.0);
                            (*now > before).then(|| (now - before, currency.clone()))
                        });
                        spent = Some(crate::usage::Turn {
                            account: e.chat.account.clone(),
                            chat: key.to_string(),
                            stop: stop.as_str().to_string(),
                            tokens: crate::usage::tokens(&usage),
                            cost,
                        });
                        // Claude says the usage limit as an ordinary answer.
                        match stop {
                            StopReason::EndTurn | StopReason::Refusal => {
                                let reply = e.chat.last_reply();
                                if limit::is_limit_reply(&reply) {
                                    e.chat.set_stop(
                                        "limit",
                                        limit::resets_at(&reply, Timestamp::now()),
                                    );
                                } else {
                                    e.chat.set_stop("done", None);
                                }
                            }
                            _ => e.chat.set_stop("interrupted", None),
                        }
                        if !matches!(stop, StopReason::EndTurn | StopReason::Cancelled) {
                            let reason = stop.as_str().to_string();
                            let why = match reason.as_str() {
                                "" => "the turn ended with no reason given".to_string(),
                                r => format!("the turn ended: {r}"),
                            };
                            let n = Notice::new("turn_ended", json!({"reason": reason}), why);
                            let said = e.chat.last_reply();
                            e.chat.notice(&at_the_limit(&e.chat, n, &said));
                        }
                        let mut reply = e.chat.last_reply();
                        if matches!(stop, StopReason::Cancelled) {
                            reply.push_str("\n(stopped by the user)");
                        }
                        team_ops::answer_out(e, reply);
                        end_turn(e)
                    }
                    AgentEvent::TurnFailed {
                        error,
                        data,
                        sign_in,
                        ..
                    } => {
                        cancel_perms(e);
                        e.chat.close_open();
                        rate_new.set(stopped_by(e, &error, &data));
                        end_tools(e);
                        if sign_in {
                            // The account's sign-in ended (expired, or signed out): how to sign
                            // in again, not the agent's bare "Authentication required".
                            e.chat
                                .notice(&sign_in_again(&self.root, &e.chat.account, &error));
                        } else if limit::is_balance_error(&error) {
                            // Out of balance or credit: a card with the way on (v2's), the free
                            // model the agent itself lists, if any, not yet in use.
                            let free = options::free_model(&e.chat.options)
                                .filter(|f| f["current"] != true);
                            e.chat.balance_card(&error, free);
                        } else {
                            let n = Notice::new(
                                "turn_failed",
                                json!({"error": error}),
                                format!("the turn failed: {error}"),
                            );
                            e.chat.notice(&at_the_limit(&e.chat, n, &error));
                        }
                        team_ops::answer_out(e, format!("(the turn failed: {error})"));
                        end_turn(e)
                    }
                    // Ended by the hub (it is stopping, or the session never opened): nothing to say.
                    AgentEvent::Exited { .. } if e.session.agent.is_none() => false,
                    AgentEvent::Exited { code, stderr_tail } => {
                        if e.session.busy || limit::is_limit_error(&stderr_tail) {
                            rate_new.set(stopped_by(e, &stderr_tail, &Value::Null));
                        }
                        if e.session.busy {
                            team_ops::answer_out(e, "(its agent stopped during the turn)".into());
                        }
                        cancel_perms(e);
                        e.chat.sign_ins_expired();
                        e.session.agent = None;
                        e.session.busy = false;
                        e.chat.close_open();
                        end_tools(e);
                        end_subagents(e);
                        let tail = stderr_tail.trim();
                        let why = match code {
                            Some(c) => format!("the agent process exited (code {c})"),
                            None => "the agent process exited".to_string(),
                        };
                        let text = if tail.is_empty() {
                            format!("{why}. Send your message again to start it anew.")
                        } else {
                            format!("{why}: {tail}. Send your message again to start it anew.")
                        };
                        e.chat.notice(&Notice::new(
                            "agent_exited",
                            json!({"code": code, "error": tail}),
                            text,
                        ));
                        // An agent that quit for want of balance: the same card, with another
                        // account only (an agent that has exited takes no model).
                        if limit::is_balance_error(tail) {
                            e.chat.balance_card(tail, None);
                        }
                        e.chat.set_options(Vec::new());
                        e.chat.set_commands(Vec::new());
                        e.chat.set_can_steer(false);
                        e.chat.set_state("failed");
                        false
                    }
                    AgentEvent::Other { update, .. }
                        if update["sessionUpdate"] == "usage_update" =>
                    {
                        if let (Some(used), Some(size)) =
                            (update["used"].as_u64(), update["size"].as_u64())
                        {
                            e.chat
                                .set_usage(used, size, update["_meta"]["_claude/model"].as_str());
                        }
                        if let Some(amount) =
                            update["cost"]["amount"].as_f64().filter(|a| a.is_finite())
                        {
                            let currency = update["cost"]["currency"].as_str().unwrap_or("USD");
                            e.session.cost = Some((amount, currency.to_string()));
                        }
                        // What Claude Code says of the account's rate limit rides along.
                        if let Some(rl) = limit::rate_limit(
                            &update["_meta"]["_claude/rateLimit"],
                            Timestamp::now(),
                        ) {
                            rate_new.set(said_rate(e, rl));
                        }
                        false
                    }
                    // A compaction is one item, changed in place by its updates.
                    AgentEvent::Other { update, .. }
                        if update["sessionUpdate"] == "compaction_update" =>
                    {
                        if let Some(id) = update["compactionId"].as_str() {
                            match e.session.compactions.get(id) {
                                Some(&n) => {
                                    e.chat.update_item(n, |i| compaction::merge(i, &update))
                                }
                                None => {
                                    e.chat.close_open();
                                    let mut item = compaction::fresh(id);
                                    compaction::merge(&mut item, &update);
                                    let (n, _) = e.chat.add_item(item);
                                    e.session.compactions.insert(id.to_string(), n);
                                }
                            }
                        }
                        false
                    }
                    AgentEvent::Other { update, .. }
                        if update["sessionUpdate"] == "available_commands_update" =>
                    {
                        e.chat.set_commands(commands(&update));
                        false
                    }
                    AgentEvent::Other { update, .. } if update["sessionUpdate"] == "plan" => {
                        let entries = plan_entries(&update);
                        match e.session.plan {
                            Some(n) => e.chat.update_item(n, |item| {
                                item.insert("entries".into(), entries);
                            }),
                            None => {
                                e.chat.close_open();
                                let mut item = Map::new();
                                item.insert("kind".into(), json!("plan"));
                                item.insert("entries".into(), entries);
                                let (n, _) = e.chat.add_item(item);
                                e.session.plan = Some(n);
                            }
                        }
                        false
                    }
                    // The title the adapter gave the session (its own, not a subagent's): said
                    // beside the chat's name, which stays.
                    AgentEvent::Other { session, update }
                        if update["sessionUpdate"] == "session_info_update"
                            && !from_sub(&session) =>
                    {
                        if let Some(t) = update["title"].as_str() {
                            e.chat.set_agent_title(t);
                        }
                        false
                    }
                    // What the adapter tells the user (it sends these as notices, not as
                    // the agent's words, since the hub says it takes them).
                    AgentEvent::Other { update, .. } if update["sessionUpdate"] == "notice" => {
                        // MCP servers that did not start go in the chat's one MCP line.
                        if let Some((names, auth)) = Notice::mcp_servers(&update) {
                            e.chat.close_open();
                            e.chat.mcp_line(&names, auth);
                            let seen = if auth {
                                &mut e.session.mcp_auth
                            } else {
                                &mut e.session.mcp_failed
                            };
                            for n in names {
                                if !seen.contains(&n) {
                                    seen.push(n);
                                }
                            }
                        } else if let Some(n) = Notice::from_agent(&update) {
                            e.chat.close_open();
                            e.chat.notice(&n);
                        }
                        false
                    }
                    AgentEvent::Other { update, .. }
                        if update["sessionUpdate"] == "config_option_update"
                            || update["sessionUpdate"] == "current_mode_update" =>
                    {
                        // The agent keeps what it sent (unless a subagent's tool call sent it),
                        // and the mode Claude Code went to by itself.
                        if let (Some(a), Some(sid)) = (&e.session.agent, &e.session.session_id) {
                            e.chat.set_options(options::parse(&a.config_options(sid)));
                        }
                        false
                    }
                    _ => false,
                };
                if over {
                    *ended.borrow_mut() = Some(e.chat.turn_reply());
                }
                over
            })
            .unwrap_or(false);
        let (nickname, pieces) = shown.into_inner();
        self.terms.agent_show(key, &nickname, &pieces);
        if rate_new.get() {
            self.quota_heard(key);
            self.rate_heard();
        }
        // An agent awake: the round that puts idle chats to sleep runs.
        self.sleeper_kick();
        if let Some(turn) = spent
            && let Err(e) = crate::usage::record(&self.root, &turn, &jiff::Zoned::now())
        {
            // The chat goes on; the error names no content.
            (self.say)("usage.record_failed", json!({"error": e.to_string()}));
        }
        // The turn's answer to a team message goes back.
        if let Some(Some(out)) = self.with_chat(key, |e| e.session.reply_out.take()) {
            self.team_answer(key, out);
        }
        if turn_over {
            self.item_lines(key, ended.take());
            self.next_turn(key);
            self.finished_turn(key);
            // A choice of its MCP servers made during the turn: now, if nothing else waits.
            self.mcp_due(key);
        } else if put_back_one.get() {
            self.next_turn(key);
        }
    }

    fn chat_send(self: &Arc<Self>, args: &Map<String, Value>) -> Result<Value, HubError> {
        if let Some(text) = args.get("text").and_then(Value::as_str) {
            self.fits_draft(text)?;
        }
        self.chat_send_as(args, None)
    }

    /// `chat.signin`: the user's answer on an MCP sign-in card ([`crate::mcp_signin`]). "Giriş
    /// yap" gives the window the page's address to open (the only place it goes) and the card
    /// waits for the sign-in; "Geç" skips it.
    fn answer_sign_in(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        // The proven window's only: the address goes to the window that opens it, nowhere
        // else.
        proven_window(conn, "chat.signin")?;
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.signin needs chat"))?;
        let item = args
            .get("item")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.signin needs item"))?;
        let accept = args.get("accept").and_then(Value::as_bool).unwrap_or(false);
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        let crate::chats::Answered { state, url, asked } = match e.chat.sign_in_answer(item, accept)
        {
            None => {
                return Err(HubError::new(
                    ErrorCode::NotFound,
                    format!("no sign-in card {item:?}"),
                ));
            }
            Some(Err(state)) => {
                return Err(HubError::new(
                    ErrorCode::Conflict,
                    format!("the sign-in card is answered already ({state})"),
                ));
            }
            Some(Ok(answer)) => answer,
        };
        // The agent that asked for it hears the choice.
        if let (Some(asked), Some(agent)) = (asked, &e.session.agent) {
            let action = if state == "waiting" {
                "accept"
            } else {
                "decline"
            };
            agent.answer_elicitation(faustian_agent::ElicitationId(asked), action);
        }
        let mut done = json!({"chat": e.chat.key, "state": state});
        if let Some(url) = url {
            done["url"] = json!(url);
        }
        Ok(done)
    }

    /// `chat.mcpRefresh`: the composer's ↻, as v2's `mcpRefresh` sends it. The agent reconnects
    /// its MCP servers by its own command (a server that gained tools shows them from the next
    /// message on), a message of Faustian's own: it says so ("MCP Yenileme") and waits for a
    /// running turn, never joining it.
    fn mcp_refresh(self: &Arc<Self>, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.mcpRefresh needs chat"))?;
        let account = Self::chat_of(&mut self.chats.lock().unwrap(), name)?
            .chat
            .account
            .clone();
        let tool = agent::list_accounts(&self.root)
            .iter()
            .find(|r| r["id"] == account.as_str())
            .and_then(|r| r["tool"].as_str().map(str::to_string))
            .unwrap_or_else(|| agent::CLAUDE.id.to_string());
        let text = mcp_refresh_text(&tool).ok_or_else(|| {
            HubError::new(
                ErrorCode::Refused,
                format!("the chat's agent ({tool}) has no command to reconnect its MCP servers"),
            )
        })?;
        let label = mcp_refresh_label(std::env::var(LANG_ENV).ok().as_deref());
        let sent = self.chat_send_as(
            json!({"chat": name, "text": text, "queue": true})
                .as_object()
                .expect("an object"),
            Some(label),
        )?;
        let mut sent = sent;
        sent["text"] = json!(text);
        Ok(sent)
    }

    /// `chat.send`, the message Faustian's own when `label` says so (v2's
    /// `session.send(text, {label})`): a review sent back to an item's agent.
    fn chat_send_as(
        self: &Arc<Self>,
        args: &Map<String, Value>,
        label: Option<&str>,
    ) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.send needs chat"))?;
        let text = args
            .get("text")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.send needs text"))?;
        // Before the attachments are taken: a name that finds no chat (or several) takes none.
        let folder = Self::chat_of(&mut self.chats.lock().unwrap(), name)?
            .chat
            .folder
            .clone();
        // (A HEIC picture that went as it came is said in the chat once the message is in.)
        let (attachments, mut notes) =
            crate::attach::check(args.get("attachments"), self.drop_max())
                .and_then(|a| a.keep_noting(Path::new(&folder)))
                .map_err(attach_refused)?;
        let (key, joins) = {
            let mut chats = self.chats.lock().unwrap();
            let e = Self::chat_of(&mut chats, name)?;
            // A message to a closed chat opens it again.
            let back = self.reopen(e);
            // What its agent is writing is not cut: the message's user item comes when it goes
            // ([`Hub::next_turn`]) or joins the turn ([`Hub::steer_in`]), each ending it then, as
            // v2's `send` queues a message without touching the transcript.
            // A chat whose agent did not start says "send your message again", while what was
            // sent still waits (it reached no agent): the same message again is that one, and
            // the start sends it once. (Its new copies of the same files are not kept twice.)
            let again = e.chat.not_started.is_some()
                && e.session.agent.is_none()
                && e.session
                    .queue
                    .iter()
                    .any(|w| w.is_again(text, &attachments));
            let waiting = Waiting::new(text, false).with(attachments).labelled(label);
            // The user's own message joins the running turn when its agent can take it in (v2's
            // `send`), unless the caller asked it to wait (`queue`); one with attachments or a
            // label is a turn of its own.
            let running =
                e.session.busy && matches!(e.chat.state.as_str(), "running" | "permission");
            let join = args.get("queue").and_then(Value::as_bool) != Some(true)
                && label.is_none()
                && waiting.steerable()
                && running;
            let into = match (&e.session.agent, &e.session.session_id) {
                (Some(a), Some(sid)) if join && a.can_steer() => Some((a.clone(), sid.clone())),
                _ => None,
            };
            let joins = !again && into.is_some();
            if again {
                crate::attach::drop_kept(Path::new(&folder), &waiting.attachments);
                notes.clear();
            } else if let Some((agent, sid)) = into {
                // It waits nowhere while the agent is asked; not taken, it goes after the turn.
                let (me, key, at) = (self.arc(), e.chat.key.clone(), e.session.queue.len());
                tokio::spawn(async move {
                    me.steer_in(&key, &agent, &sid, at, waiting).await;
                });
            } else {
                // Its user item once it goes ([`Hub::next_turn`]): taken back before, it leaves
                // none.
                e.session.queue.push_back(waiting);
            }
            // A chat loaded from disk, closed or failed has no agent: one starts now, and takes
            // up the saved session when it can (a failed chat tries again so).
            if e.session.agent.is_none() && matches!(e.chat.state.as_str(), "idle" | "failed") {
                self.start_again(e);
            }
            let key = e.chat.key.clone();
            if back {
                team_ops::starter_closed(&mut chats, &key, false);
            }
            (key, joins)
        };
        let queued = !joins
            && self
                .with_chat(&key, |e| e.session.busy || e.session.session_id.is_none())
                .unwrap_or(false);
        self.next_turn(&key);
        // What still waits, once the chat's state says why (starting, or a turn running): a
        // message sent at once never shows as waiting.
        self.with_chat(&key, |e| {
            for n in &notes {
                e.chat.close_open();
                e.chat.notice(n);
            }
            set_waiting(e);
        });
        Ok(json!({"chat": key, "status": "sent", "queued": queued}))
    }

    fn subscribe(&self, conn: &Conn, id: u64, args: &Map<String, Value>) {
        let Some(name) = args.get("chat").and_then(Value::as_str) else {
            return conn.reply(id, Err(bad("chat.subscribe needs chat")));
        };
        let tail = args
            .get("tail")
            .and_then(Value::as_u64)
            .map_or(TAIL, |t| t.min(200) as usize);
        let since = args
            .get("since")
            .and_then(|s| Some((s.get("epoch")?.as_u64()?, s.get("seq")?.as_u64()?)));
        // Items carry nothing that `full` would add yet, so the form asked for is only echoed.
        let form = match args.get("form").and_then(Value::as_str) {
            Some("full") => "full",
            _ => "light",
        };
        let mut chats = self.chats.lock().unwrap();
        self.test_chat(&mut chats, name);
        let e = match Self::chat_of(&mut chats, name) {
            Ok(e) => e,
            Err(err) => return conn.reply(id, Err(err)),
        };
        let sub = format!("s{}", self.next_sub.fetch_add(1, Ordering::Relaxed) + 1);
        let replay = since.and_then(|(ep, n)| e.chat.since(ep, n));
        let mut page = e
            .chat
            .page(tail, Some(&sub), since.is_some() && replay.is_none());
        page["form"] = json!(form);
        // The page goes in the chat lane, then what is replayed, then live deltas: one order.
        conn.reply_in(Lane::Chat, id, Ok(page));
        for (n, d) in replay.unwrap_or_default() {
            let _ = conn.send_in(Lane::Chat, &delta(&sub, n, &d));
        }
        e.chat.subs.push(Sub {
            conn: conn.clone(),
            id: sub,
        });
    }

    /// `chat.read`, as v2's: a page of a chat in short text, newest last (its user and agent
    /// texts and its tool calls' titles), by its key or nickname; the arguments are checked
    /// against the table in v2's words. The user's own clients reach every chat.
    fn chat_read(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let why = faustian_proto::check_args("chat.read", Some(&Value::Object(args.clone())));
        if !why.is_empty() {
            return Err(bad(why));
        }
        let name = args.get("chat").and_then(Value::as_str).unwrap_or("");
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        Ok(team_ops::page(e, args, true))
    }

    fn page(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.page needs chat"))?;
        let n = |k: &str| args.get(k).and_then(Value::as_u64);
        let limit = n("limit").map_or(100, |l| l.clamp(1, 200) as usize);
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        Ok(e.chat.page_at(n("before"), n("after"), n("around"), limit))
    }

    /// `chat.stop`: cancels the running turn (ACP `session/cancel`). The turn ends when the agent
    /// answers the prompt; then the next waiting message goes, as v2 sends it (the person who
    /// wrote "stop, do this instead" and stopped does not lose it).
    fn stop_turn(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.stop needs chat"))?;
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        // ACP: a cancelled turn's open permission questions are answered "cancelled".
        cancel_perms(e);
        if e.session.busy
            && let (Some(agent), Some(sid)) = (&e.session.agent, &e.session.session_id)
        {
            agent.cancel(sid);
            // An agent that never answers the stop would keep the chat busy for good.
            let (key, turn) = (e.chat.key.clone(), e.session.turn_no);
            let me = self.me.clone();
            tokio::spawn(async move {
                tokio::time::sleep(STOP_GRACE).await;
                if let Some(me) = me.upgrade() {
                    me.give_up_turn(&key, turn);
                }
            });
        }
        let answer = json!({"chat": e.chat.key, "state": e.chat.state});
        // The user's "stop" cuts its chain of team messages.
        let key = e.chat.key.clone();
        self.team_cut(&mut chats, &key, false);
        Ok(answer)
    }

    /// A stopped turn its agent did not end within [`STOP_GRACE`] (it is still turn `turn`):
    /// the hub lets it go, as v2 does. Its tool calls still open fail, a notice says so
    /// (`stop_forced`), the chat is idle and its next waiting message goes. The agent runs on;
    /// what its turn's answer says when it comes late ends no turn ([`Agent::let_turn_go`]).
    fn give_up_turn(self: &Arc<Self>, key: &str, turn: u64) {
        let gave_up = self.with_chat(key, |e| {
            if !e.session.busy || e.session.turn_no != turn {
                return None;
            }
            if let (Some(agent), Some(sid)) = (&e.session.agent, &e.session.session_id) {
                agent.let_turn_go(sid);
            }
            cancel_perms(e);
            e.chat.close_open();
            end_tools(e);
            e.chat.set_stop("interrupted", None);
            e.chat.notice(&Notice::new(
                "stop_forced",
                json!({}),
                "The agent did not answer the stop; the chat is free again.",
            ));
            let mut reply = e.chat.last_reply();
            reply.push_str("\n(stopped by the user)");
            team_ops::answer_out(e, reply);
            end_turn(e);
            Some(e.chat.turn_reply())
        });
        let Some(Some(ended)) = gave_up else {
            return;
        };
        (self.say)("chat.stop_forced", json!({"chat": key}));
        if let Some(Some(out)) = self.with_chat(key, |e| e.session.reply_out.take()) {
            self.team_answer(key, out);
        }
        self.item_lines(key, Some(ended));
        self.next_turn(key);
    }

    /// `permission.answer`: the user's choice for an open permission question.
    /// A card asking whether an agent may reach the chat ([`team_ops::ask`]), make more work
    /// items ([`team_ops::more`]) or change a limit ([`team_ops::limit`]), is answered there: by
    /// the app's own connection only.
    fn answer_permission(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        let s = |k: &str| {
            args.get(k)
                .and_then(Value::as_str)
                .ok_or_else(|| bad(format!("permission.answer needs {k}")))
        };
        let (name, item, option) = (s("chat")?, s("item")?, s("option")?);
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        if !e.session.perms.contains_key(item) {
            // The team's cards (more work items, a limit, a reach) are the owner's, in the
            // proven window, whatever the answer: a reach's "never" is kept as a setting.
            proven_window(conn, "permission.answer")?;
            if self.is_more_card(item) {
                return self.answer_more(e, item, option);
            }
            if self.is_limit_card(item) {
                return self.answer_limit(e, item, option);
            }
            return self.answer_reach(e, item, option);
        }
        let &(_, n) = e.session.perms.get(item).ok_or_else(|| {
            HubError::new(
                ErrorCode::NotFound,
                format!("no open permission question {item:?} in chat {name:?}"),
            )
        })?;
        let kind = e.chat.items[n]["options"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|o| o["id"] == option)
            .and_then(|o| o["kind"].as_str())
            .ok_or_else(|| bad(format!("question {item:?} has no option {option:?}")))?
            .to_string();
        // An allow is the owner's, in the proven window; a reject lets the agent do nothing
        // more, so whoever could answer before still may (`faustiand ask` rejects by itself).
        if kind.starts_with("allow") {
            proven_window(conn, "permission.answer")?;
        }
        // "Allow always" would change what the agent may do from now on: not in this preview.
        if !matches!(
            kind.as_str(),
            "allow_once" | "reject_once" | "reject_always"
        ) {
            return Err(bad(format!(
                "option {option:?} is {kind:?}; answer with an \"allow once\" or \"reject\" option"
            )));
        }
        decide_permission(e, item, option, &kind, "you");
        Ok(json!({"chat": e.chat.key, "decision": kind, "decidedBy": "you"}))
    }

    /// `chat.autoApprove`: the user turns a chat's automatic approval on or off. Only the proven
    /// window may ([`proven_window`]), and on only when confirmed (`confirmed: "yes"`): an
    /// agent, the CLI, a `ui` that is not proven or another client is refused
    /// `proven_window_only`, for any chat. On, the
    /// questions open in it and each one that comes are answered "allow once" by the hub, each
    /// staying as a card decided by `auto`; off, the next ones are asked again. Each change is a
    /// notice in the chat (`auto_approve_on`, `auto_approve_off`).
    fn set_auto_approve(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        proven_window(conn, "chat.autoApprove")?;
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.autoApprove needs chat"))?;
        let on = args
            .get("on")
            .and_then(Value::as_bool)
            .ok_or_else(|| bad("chat.autoApprove needs on (true or false)"))?;
        if on && args.get("confirmed").and_then(Value::as_str) != Some("yes") {
            return Err(HubError::new(
                ErrorCode::NeedsConfirm,
                "approving every permission question by itself lets the agent act without \
                 asking; send confirmed: \"yes\" to turn it on",
            ));
        }
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        if e.chat.set_auto_approve(on) {
            let (code, text) = if on {
                (
                    "auto_approve_on",
                    "Permission requests in this chat are now approved automatically (allow \
                     once).",
                )
            } else {
                (
                    "auto_approve_off",
                    "Permission requests in this chat are asked again.",
                )
            };
            e.chat.notice(&Notice::new(code, json!({}), text));
            if on {
                let mut open: Vec<(usize, String)> = e
                    .session
                    .perms
                    .iter()
                    .map(|(item, &(_, n))| (n, item.clone()))
                    .collect();
                open.sort();
                for (_, item) in open {
                    auto_allow(e, &item);
                }
            }
        }
        Ok(json!({"chat": e.chat.key, "on": on}))
    }

    fn unsubscribe(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        let sub = args
            .get("sub")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.unsubscribe needs sub"))?;
        for e in self.chats.lock().unwrap().values_mut() {
            e.chat
                .subs
                .retain(|s| !(s.id == sub && s.conn.id() == conn.id()));
        }
        Ok(json!({"sub": sub}))
    }
}

/// v2's label of a review's comment sent to an item's agent: `Review → <the chat's nickname>`.
fn review_label(last: &crate::projects::start::Last) -> String {
    let nickname = if last.nickname.is_empty() {
        "agent"
    } else {
        &last.nickname
    };
    format!("Review → {nickname}")
}

/// `whoami` on the hub's own socket: who is calling and what it may do, as v2 said it. Only
/// processes of the same user reach this socket, and it checks no grant but `ui` (the app's
/// own), so the app has every grant of the table and the user's terminal (`cli`, `client`) every
/// one but `ui`; v2 called such a caller `terminal`.
fn whoami(conn: &Conn, checked: bool) -> Value {
    let ui = conn.role() == Role::Ui;
    let role = match conn.role() {
        Role::Cli | Role::Client => json!("terminal"),
        other => json!(other),
    };
    let grants: std::collections::BTreeSet<&str> = faustian_proto::OPS
        .iter()
        .map(|o| o.grant)
        .filter(|g| ui || *g != "ui")
        .collect();
    // Where its process is (o29j8t), and whether that decides its rules (`agents.treeCheck`):
    // an agent's, or one not told, only reads here ([`Hub::agent_gate`]).
    let origin = conn.origin();
    json!({"role": role, "client": conn.label(), "name": conn.name(), "grants": grants,
        "origin": origin.map(|o| o.as_str()), "agentOf": origin.and_then(|o| o.chat()),
        "checked": checked})
}

/// Pokes the hub when dropped: at the end of a call, whichever way it ends ([`Hub::poke`]).
struct PokeAfter<'a>(&'a Hub);

impl Drop for PokeAfter<'_> {
    fn drop(&mut self) {
        self.0.poke();
    }
}

impl Handler for Hub {
    fn call(&self, conn: &Conn, call: Call) {
        let _poke = PokeAfter(self);
        // `self` is behind the server's Arc; the session tasks need an Arc of their own.
        let me = self.arc();
        // An outside client's token (CLI-1.13): that client's team ops, and nothing more.
        if let Some(token) = conn.token() {
            return me.client_link_call(conn, call, token);
        }
        let args = call.args.unwrap_or_default();
        if self.test_ops {
            self.conns
                .lock()
                .unwrap()
                .entry(conn.label())
                .or_insert_with(|| conn.clone());
        }
        // Whose process it is decides first (o29j8t, plan/13 decision 3).
        let rules = self.rules(conn);
        if let Some(r) = self.agent_gate(rules, &call.op, &args) {
            conn.reply(call.id, r);
            return;
        }
        // What only the owner allows: the proven window does it, the user's terminal asks the
        // owner on a card ([`owner`]), and anyone else is refused.
        if owner::card_op(&call.op) && !(conn.role() == Role::Ui && conn.proven_ui()) {
            if conn.role() == Role::Cli && rules == crate::tree::Rules::User {
                return me.terminal_asks(conn, call.id, &call.op, args);
            }
            return conn.reply(
                call.id,
                Err(refused(ErrorCode::Refused, proven_window_only(&call.op))),
            );
        }
        let r = match call.op.as_str() {
            "whoami" => Ok(whoami(conn, rules != crate::tree::Rules::Unchecked)),
            "limits.list" => self.limits_list(&args),
            "limits.set" => self.limits_set(conn, &args, false),
            "limits.reset" => self.limits_set(conn, &args, true),
            "limits.history" => self.limits_history(&args),
            "limits.undo" => self.limits_undo(conn, &args),
            "hub.status" => Ok(json!({
                "protocol": faustian_proto::PROTOCOL,
                "version": env!("CARGO_PKG_VERSION"),
                "pid": std::process::id(),
                "state": "ready",
                "epoch": self.epoch,
                "chats": self.chat_count(),
                "clients": self.clients(),
                // v2's: the app's connections. `phone` is null: v3 has no phone access yet
                // (v2's CLI reads it as off).
                "windows": self.windows(),
                "phone": null,
                // With no window, the CLI takes the hub as running only when this is true.
                "headless": self.headless.load(Ordering::Relaxed),
                "working": self.working_count(),
                // The port of the HTTP MCP endpoint the hub gives agents now (null: none yet,
                // or it is starting again; an agent that starts meanwhile gets its own stdio).
                "mcpPort": self.mcp_port.get().and_then(|p| *p.borrow()),
            })),
            "hub.stop" => {
                let if_idle = args.get("ifIdle").and_then(Value::as_bool) == Some(true);
                // The caller is one of the clients.
                let others = self.clients().saturating_sub(1);
                let working = self.working_count();
                let terminals = self.terminals_running();
                if if_idle && (others > 0 || working > 0 || terminals > 0) {
                    let mut r = json!({"stopping": false, "clients": others, "working": working});
                    // Said only when one runs: a shell open in the drawer keeps the hub.
                    if terminals > 0 {
                        r["terminals"] = json!(terminals);
                    }
                    Ok(r)
                } else {
                    let _ = self.stop.send(true);
                    // Answered once the hub takes no new connection: a client that comes after
                    // the answer finds no hub and starts the next one, instead of reaching this
                    // one as it goes (and losing it at once).
                    let mut listening = self.listening.subscribe();
                    let (conn, id) = (conn.clone(), call.id);
                    tokio::spawn(async move {
                        let closed = listening.wait_for(|on| !*on);
                        let _ = tokio::time::timeout(Duration::from_secs(2), closed).await;
                        conn.reply(id, Ok(json!({"stopping": true})));
                        let _ = tokio::time::timeout(Duration::from_secs(2), conn.sent()).await;
                        me.stop_answered.send_replace(true);
                    });
                    return;
                }
            }
            "agent.start" => me.agent_start(&args),
            "chat.send" => me.chat_send(&args),
            "chat.subscribe" => return self.subscribe(conn, call.id, &args),
            "chat.unsubscribe" => self.unsubscribe(conn, &args),
            "chat.page" => self.page(&args),
            "chat.read" => self.chat_read(&args),
            "chat.stop" => self.stop_turn(&args),
            "chat.close" => self.close_chat(&args),
            "chat.resume" => self.resume_chat(&args),
            "chats.history" => Ok(self.history(&args)),
            "chats.search" => self.search(&args),
            "places.list" => Ok(self.places(&args)),
            "item.start" => me.item_start(conn, &args),
            "item.set" => me.item_set(conn, &args),
            "item.continue" => me.item_continue(conn, &args),
            op @ ("plan.start" | "review.start") => me.helper_start(conn, op, &args),
            // An item's decisions are the owner's: the proven window's only (vcr45a).
            op if owner_decision(op, &args)
                && let Err(e) = proven_window(conn, op) =>
            {
                Err(e)
            }
            // A reopened item's comment goes to its agent too.
            op @ ("item.reopen" | "item.setStatus") => self
                .projects_op(conn, op, &args)
                .map(|answer| me.tell_reopened(op, &args, answer)),
            "item.accept" => self
                .projects_op(conn, "item.accept", &args)
                .map(|answer| me.tell_accepted(&args, answer)),
            // Only the user answers ([`crate::mcp::user_only`]): the app, or the user's terminal
            // (v2's `user` caller), not an agent's own MCP connection nor a runner.
            op if !matches!(conn.role(), Role::Ui | Role::Cli | Role::Client)
                && let Some((code, why)) = crate::mcp::user_only(op) =>
            {
                let mut e = HubError::new(ErrorCode::Refused, why);
                e.detail = json!({"code": code, "args": {"op": op}})
                    .as_object()
                    .cloned();
                Err(e)
            }
            // The answer to an item's question goes to its agent; the proven window gives it.
            "item.answer" => proven_window(conn, "item.answer")
                .and_then(|()| self.projects_op(conn, "item.answer", &args))
                .map(|answer| me.tell_answered(&args, answer)),
            // Committing is the owner's: the proven window's, never the CLI's.
            "project.commit" => proven_window(conn, "project.commit")
                .and_then(|()| self.projects_op(conn, "project.commit", &args)),
            op if crate::projects::OPS.contains(&op) => self.projects_op(conn, op, &args),
            "chat.rename" => self.rename_chat(&args),
            "chat.flag" => self.flag_chat(&args),
            "chat.unqueue" => self.unqueue(&args),
            "chat.restart" => me.restart_chat(&args),
            "chat.handover" => me.handover_chat(&args),
            "chat.option" => return me.set_option(conn, call.id, &args),
            "chat.balanceFree" => return me.balance_free(conn, call.id, &args),
            "chat.setOption" => return me.chat_set_option(conn, call.id, &args),
            "chat.steer" => return me.steer_queued(conn, call.id, &args),
            "chat.mcpRefresh" => me.mcp_refresh(&args),
            "chat.mcp" => return self.chat_mcp(conn, call.id, &args),
            op if owner::card_op(op) => me.card_do(op, &args),
            "chat.signin" => self.answer_sign_in(conn, &args),
            "chat.forget" => self.forget_chat(&args),
            "chat.team" => self.set_team(&args),
            "team.stop" => self.team_stop(&args),
            "permission.answer" => self.answer_permission(conn, &args),
            "chat.autoApprove" => self.set_auto_approve(conn, &args),
            "usage.history" => Ok(tokio::task::block_in_place(|| {
                crate::usage::history(
                    &self.root,
                    args.get("days").and_then(Value::as_i64),
                    &jiff::Zoned::now(),
                )
            })),
            "accounts.add" => me.add_account(&args),
            "accounts.update" => me.update_account(&args),
            "accounts.signIn" => me.sign_in_account(conn, &args),
            "docker.shell" => me.docker_shell(conn, &args),
            "docker.containers" => return Self::docker_containers(conn, call.id, &args),
            "accounts.remove" => me.remove_account(&args),
            "accounts.list" => {
                // Asked again ("check again", say): a chat waiting for what is installed now
                // starts at once, not at the daemon's next look.
                let needs = agent::setup(&self.root);
                me.setup_seen_with(&needs);
                // The app looks at the accounts: an unused one's key is renewed meanwhile.
                if conn.role() == Role::Ui {
                    me.renew_unused();
                }
                Ok(json!({
                    "accounts": self.accounts(),
                    "setup": needs.iter().map(agent::Need::to_json).collect::<Vec<_>>(),
                }))
            }
            "test.emit" if self.test_ops => self.test_emit(&args),
            "test.limit" if self.test_ops => self.test_limit(&args),
            "test.renewals" if self.test_ops => {
                let all = self.renewals.lock().unwrap();
                let rows: Map<String, Value> =
                    all.iter().map(|(id, r)| (id.clone(), r.seen())).collect();
                Ok(json!({"accounts": rows}))
            }
            "test.origin" if self.test_ops => {
                let pid = args.get("pid").and_then(Value::as_u64).map(|p| p as u32);
                let origin = self.tree.origin(pid);
                Ok(json!({
                    "origin": origin.as_ref().map(|o| o.as_str()),
                    "agentOf": origin.as_ref().and_then(|o| o.chat()),
                }))
            }
            "test.wakes" if self.test_ops => {
                Ok(json!({"wakes": self.wakes.load(Ordering::Relaxed)}))
            }
            "test.drop" if self.test_ops => return self.test_drop(conn, call.id, &args),
            "test.sleepRound" if self.test_ops => {
                let (me, conn, id) = (self.arc(), conn.clone(), call.id);
                tokio::spawn(async move {
                    let blind = args.get("noTree").and_then(Value::as_bool) == Some(true);
                    let seen = me.sleep_round(blind).await;
                    conn.reply(id, Ok(json!({"chats": seen})));
                });
                return;
            }
            "chats.list" => Ok(Value::Array(Self::summaries(&self.chats.lock().unwrap()))),
            "reach.get" => Ok(self.reach_seen()),
            "reach.set" => self.set_reach(conn, &args),
            "reach.unlink" => self.unlink_reach(conn, &args),
            "events.subscribe" => return self.subscribe_events(conn, call.id, &args),
            "events.unsubscribe" => self.unsubscribe_events(conn, &args),
            op if op.starts_with("mcpClients.") => self.mcp_clients(conn, op, &args),
            "mcpServers.list" => return self.mcp_servers_list(conn, call.id, &args),
            "owner.cards" => proven_window(conn, &call.op).map(|()| self.owner_cards()),
            "owner.answer" => proven_window(conn, &call.op).and_then(|()| self.owner_answer(&args)),
            // The hub's terminals are the proven window's only (plan/19 §3, 3d).
            op if op.starts_with("term.") => match proven_window(conn, op) {
                Ok(()) => return self.terms.call(conn, call.id, op, &args),
                Err(e) => Err(e),
            },
            // Not answered yet, but already the proven window's only: the gate is there before
            // the op is (plan/19 §3, 3d).
            op @ ("editor.claim" | "editor.release") => proven_window(conn, op).and_then(|()| {
                Err(HubError::new(
                    ErrorCode::UnknownOp,
                    format!("unknown operation: {op}"),
                ))
            }),
            other => Err(HubError::new(
                ErrorCode::UnknownOp,
                format!("unknown operation: {other}"),
            )),
        };
        conn.reply(call.id, r);
    }

    /// Said in the hub's log as v2 says it: `client connected` with the connection's label, the
    /// name its hello gave (cut at 80 characters) and its role; never a token, a cookie or a path.
    fn opened(&self, conn: &Conn) {
        let name: String = conn.name().chars().take(80).collect();
        // Whose it is, by its process (o29j8t): said before its first call.
        if let Some(origin) = self.tree.origin(conn.peer_pid()) {
            conn.set_origin(origin);
        }
        (self.say)(
            "client connected",
            json!({"client": conn.label(), "name": name, "role": conn.role(),
                "origin": conn.origin().map(|o| o.as_str())}),
        );
        if let Some(token) = conn.token() {
            self.arc().client_link_opened(conn, token);
        }
        self.owner_opened(conn);
    }

    fn closed(&self, conn: &Conn) {
        let _poke = PokeAfter(self);
        if self.test_ops {
            self.conns.lock().unwrap().remove(&conn.label());
        }
        for e in self.chats.lock().unwrap().values_mut() {
            e.chat.subs.retain(|s| s.conn.id() != conn.id());
        }
        self.events.lock().unwrap().closed(conn);
        self.terms.closed(conn);
        self.owner_closed(conn);
    }

    /// The proven window's place is free (ehv13x): windows hear it (`ui.free`), and one let in
    /// unproven while it was taken comes again, once.
    fn seat_freed(&self) {
        self.events.lock().unwrap().ui_free();
    }
}

impl Hub {
    /// `reach.get`: the user's reach setting ([`crate::reach`]).
    fn reach_now(&self) -> Value {
        let r = self.reach.lock().unwrap();
        let always: Vec<[&str; 2]> = r
            .saved
            .always
            .iter()
            .map(|(a, b)| [a.as_str(), b.as_str()])
            .collect();
        json!({"reach": r.saved.reach.word(), "always": always, "mayStart": r.saved.may_start,
            "mayCreateProjects": r.saved.may_create_projects})
    }

    /// `reach.get`: [`Hub::reach_now`] and the chats in its pairs (`chats: [{chat, nickname,
    /// closed}]`, each once, those the hub has), so the settings name a closed chat too. The
    /// chats lock first, then the reach lock (its order).
    fn reach_seen(&self) -> Value {
        let chats = self.chats.lock().unwrap();
        let mut now = self.reach_now();
        let keys: BTreeSet<&str> = now["always"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let seen: Vec<Value> = keys
            .into_iter()
            .filter_map(|key| chats.get(key))
            .map(|e| json!({"chat": e.chat.key, "nickname": e.chat.nickname, "closed": e.chat.closed}))
            .collect();
        now["chats"] = Value::Array(seen);
        now
    }

    /// `reach.changed`: `reach.get`'s reach and always now. Takes the reach lock and lets it go before
    /// the events lock (the two are never held together).
    fn reach_changed(&self) {
        if let Value::Object(now) = self.reach_now() {
            self.events.lock().unwrap().reach(now);
        }
    }

    /// `mcpClients.list | add | update | remove`: the MCP clients outside Faustian
    /// ([`crate::mcp::clients`]). `list` only reads, and never has a token or its hash: the
    /// proven window's and the user's terminal's (a `cli` connection whose process is the user's,
    /// or any `cli` with `agents.treeCheck` off), plan/19 §3c. `add`, `update` and `remove` are
    /// the proven window's, or the owner's on a card the terminal opens ([`owner::CARD_OPS`]);
    /// anyone else is refused `proven_window_only`.
    fn mcp_clients(
        &self,
        conn: &Conn,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        let terminal = conn.role() == Role::Cli
            && matches!(
                self.rules(conn),
                crate::tree::Rules::User | crate::tree::Rules::Unchecked
            );
        if !(op == "mcpClients.list" && terminal) {
            proven_window(conn, op)?;
        }
        self.mcp_clients_now(op, args)
    }

    /// `mcpClients.*` done as asked: the caller's gate, or the owner allowed it on a card. The
    /// log has a client's id, name and grants, never its token; the token is in `add`'s answer
    /// only, to the connection that asked.
    pub(crate) fn mcp_clients_now(
        &self,
        op: &str,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("");
        let c = &self.clients;
        let done = match op {
            "mcpClients.list" => Ok(c.list()),
            "mcpClients.add" => c
                .add(
                    text("name"),
                    args.get("grants").and_then(Value::as_object),
                    crate::mcp::clients::now_ms(),
                )
                .inspect(|r| {
                    (self.say)(
                        "mcp.client.added",
                        json!({"client": r["id"], "name": r["name"]}),
                    );
                })
                .map(|mut r| {
                    // What the client runs, for the settings the user pastes (v2 showed them).
                    let (command, args) = crate::mcp::launcher::run_of(&self.root);
                    r["command"] = json!(command);
                    r["args"] = json!(args);
                    r
                }),
            "mcpClients.update" => {
                let empty = Map::new();
                c.update(
                    text("client"),
                    args.get("grants")
                        .and_then(Value::as_object)
                        .unwrap_or(&empty),
                )
                .inspect(|r| {
                    (self.say)(
                        "mcp.client.changed",
                        json!({"client": r["id"], "grants": r["grants"]}),
                    );
                })
            }
            "mcpClients.remove" => c.remove(text("client")).inspect(|_| {
                (self.say)("mcp.client.removed", json!({"client": text("client")}));
            }),
            other => {
                return Err(HubError::new(
                    ErrorCode::UnknownOp,
                    format!("unknown operation: {other}"),
                ));
            }
        };
        done.map_err(bad)
    }

    /// `mcpServers.set | add | edit | remove`: a server's choices (on or off, its accounts), a
    /// server added in Faustian, one of those changed in place or taken away (v2's `choose`,
    /// `add`, `remove`; `edit` is 98k3ly's). Done as asked: the proven window's call, or one the
    /// owner allowed on an owner card ([`owner`]); the gate is the caller's. Written to the root's
    /// `mcp.json`, v2's format, for the user only and whole or not at all; while the root has
    /// none, v2's is read and never written (R1). Then `mcpServers.changed {key}`. The answer, the
    /// event and the log have the server's key, never a setting of it. A chat's servers change at
    /// its next session.
    fn mcp_servers_now(&self, op: &str, args: &Map<String, Value>) -> Result<Value, HubError> {
        use crate::mcp::servers;
        // One change at a time: each reads the file the one before wrote.
        static WRITES: Mutex<()> = Mutex::new(());
        let _one = WRITES.lock().unwrap_or_else(|e| e.into_inner());
        let mut data = self.mcp_servers_file()?;
        let (key, what) = match op {
            "mcpServers.set" => {
                let key = mcp_key_arg(args)?;
                let enabled = args.get("enabled").and_then(Value::as_bool);
                let only_chats = args.get("onlyChats").and_then(Value::as_bool);
                // `sourceAccounts`: back to its source's; else the ones picked, when said.
                let accounts = if args.get("sourceAccounts") == Some(&Value::Bool(true)) {
                    Some(None)
                } else {
                    args.get("accounts").and_then(Value::as_array).map(|a| {
                        Some(
                            a.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect(),
                        )
                    })
                };
                if enabled.is_none() && accounts.is_none() && only_chats.is_none() {
                    return Err(mcp_nothing_set());
                }
                servers::choose(&mut data, &key, enabled, accounts, only_chats);
                (key, "changed")
            }
            "mcpServers.add" => {
                let server = servers::added(args).map_err(mcp_unfit)?;
                (servers::add(&mut data, server), "added")
            }
            "mcpServers.edit" => {
                let key = mcp_own_key_arg(args)?;
                let server = servers::edited(&data, &key, args).map_err(mcp_unchanged)?;
                (servers::add(&mut data, server), "edited")
            }
            "mcpServers.remove" => {
                let key = mcp_own_key_arg(args)?;
                if !servers::remove(&mut data, &key) {
                    return Ok(json!({"key": key}));
                }
                (key, "removed")
            }
            other => {
                return Err(HubError::new(
                    ErrorCode::UnknownOp,
                    format!("unknown operation: {other}"),
                ));
            }
        };
        crate::private_file::write_private(
            &self.root.join(servers::FILE),
            &servers::file_text(&data),
        )
        .map_err(|e| {
            refused(
                ErrorCode::Refused,
                Notice::new(
                    "mcp_file_unwritable",
                    json!({"error": e.to_string()}),
                    format!("The MCP settings could not be saved: {e}"),
                ),
            )
        })?;
        crate::errln!("faustiand: mcp server {what}: {key}");
        self.events.lock().unwrap().mcp_servers(&key);
        Ok(json!({"key": key}))
    }

    /// The MCP servers' file as a write starts from it ([`crate::mcp::servers::for_write`]); one
    /// that cannot be read as settings is left as it is (`mcp_file_unreadable {file}`).
    fn mcp_servers_file(&self) -> Result<Value, HubError> {
        use crate::mcp::servers;
        let home = servers_home(places::home().as_deref(), &self.root);
        let at = servers::Places {
            home: home.as_deref(),
            root: &self.root,
        };
        servers::for_write(&at, &servers::read_file).map_err(|file| {
            refused(
                ErrorCode::Refused,
                Notice::new(
                    "mcp_file_unreadable",
                    json!({"file": file.to_string_lossy()}),
                    format!(
                        "{} cannot be read as MCP settings, so it is left as it is; mend or move it first.",
                        file.display()
                    ),
                ),
            )
        })
    }

    /// `mcpServers.list`: the MCP servers the agents may be given ([`crate::mcp::servers`]),
    /// for the open chats' folders and those asked for, each as [`crate::mcp::servers::row`]
    /// says it (never a key's value). The files are read off the hub's own threads.
    fn mcp_servers_list(&self, conn: &Conn, id: u64, args: &Map<String, Value>) {
        let view = self.mcp_servers_view(args);
        let conn = conn.clone();
        tokio::spawn(async move {
            let answer = view
                .await
                .map_err(|e| HubError::new(ErrorCode::Internal, e.to_string()));
            conn.reply(id, answer);
        });
    }

    /// [`Hub::mcp_servers_list`]'s answer, read off the hub's threads (an outside MCP client's
    /// `list_mcp_servers` too).
    pub(super) fn mcp_servers_view(
        &self,
        args: &Map<String, Value>,
    ) -> tokio::task::JoinHandle<Value> {
        let mut folders: Vec<String> = self
            .chats
            .lock()
            .unwrap()
            .values()
            .filter(|e| !e.chat.closed && !e.chat.folder.is_empty())
            .map(|e| e.chat.folder.clone())
            .collect();
        folders.extend(
            args.get("folders")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|f| Path::new(f).is_absolute())
                .map(str::to_string),
        );
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || json!({"servers": mcp_servers_rows(&root, &folders)}))
    }

    /// `reach.set {reach?, mayStart?, mayCreateProjects?}`: the user's only. Refused
    /// (`proven_window_only`) to any connection but the proven window: an agent, the CLI, an MCP
    /// client or a window that did not start the hub never changes whom agents may reach, nor
    /// lets agents start agents or make projects.
    fn set_reach(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        proven_window(conn, "reach.set")?;
        let reach = match args.get("reach") {
            None => None,
            Some(w) => {
                let word = w.as_str().unwrap_or("");
                Some(crate::reach::Reach::from_word(word).ok_or_else(|| {
                    refused(
                        ErrorCode::BadArgs,
                        Notice::new(
                            "reach_unknown",
                            json!({"reach": word}),
                            format!("{word:?} is not a reach setting: ask, linked or all."),
                        ),
                    )
                })?)
            }
        };
        let may_start = match args.get("mayStart") {
            None => None,
            Some(m) => Some(
                m.as_bool()
                    .ok_or_else(|| bad("reach.set's mayStart is true or false"))?,
            ),
        };
        let may_create = match args.get("mayCreateProjects") {
            None => None,
            Some(m) => Some(
                m.as_bool()
                    .ok_or_else(|| bad("reach.set's mayCreateProjects is true or false"))?,
            ),
        };
        if reach.is_none() && may_start.is_none() && may_create.is_none() {
            return Err(bad("reach.set needs reach, mayStart or mayCreateProjects"));
        }
        // One write at a time; the file gets the pairs the user allowed for good as they are.
        let _saving = team_ops::ask::SAVING
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut saved = self.reach.lock().unwrap().saved.clone();
        saved.reach = reach.unwrap_or(saved.reach);
        saved.may_start = may_start.unwrap_or(saved.may_start);
        saved.may_create_projects = may_create.unwrap_or(saved.may_create_projects);
        crate::reach_file::save(&self.root, &saved).map_err(reach_save_error)?;
        {
            let mut now = self.reach.lock().unwrap();
            now.saved.reach = saved.reach;
            now.saved.may_start = saved.may_start;
            now.saved.may_create_projects = saved.may_create_projects;
        }
        let mut said = Map::new();
        if let Some(r) = reach {
            said.insert("reach".into(), json!(r.word()));
        }
        if let Some(m) = may_start {
            said.insert("mayStart".into(), json!(m));
        }
        if let Some(m) = may_create {
            said.insert("mayCreateProjects".into(), json!(m));
        }
        (self.say)("reach.set", Value::Object(said));
        self.reach_changed();
        Ok(self.reach_now())
    }

    /// `reach.unlink {chats: [a, b]}`: the user's only, as `reach.set`. The pair the user let
    /// reach each other for good is taken away; one that is not there is no change.
    fn unlink_reach(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        proven_window(conn, "reach.unlink")?;
        let keys: Vec<&str> = args
            .get("chats")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let [a, b] = keys[..] else {
            return Err(bad("reach.unlink needs chats: the pair's two chats' keys"));
        };
        if a == b {
            return Err(bad("reach.unlink needs two different chats"));
        }
        let pair = crate::reach_file::pair(a, b);
        let _saving = team_ops::ask::SAVING
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut saved = self.reach.lock().unwrap().saved.clone();
        if !saved.always.remove(&pair) {
            return Ok(self.reach_now());
        }
        crate::reach_file::save(&self.root, &saved).map_err(reach_save_error)?;
        self.reach.lock().unwrap().saved.always.remove(&pair);
        (self.say)("reach.unlink", json!({"chats": [pair.0, pair.1]}));
        self.reach_changed();
        Ok(self.reach_now())
    }

    /// The open chats' rows (closed ones are in the history).
    fn summaries(chats: &BTreeMap<String, Entry>) -> Vec<Value> {
        chats
            .values()
            .filter(|e| !e.chat.closed)
            .map(|e| e.chat.summary())
            .collect()
    }

    /// `accounts.list`'s rows: the account folders ([`agent::list_accounts`]), each with how many
    /// of its chats are at work (`running`: starting, in a turn or asking) and the model and
    /// effort choices a new agent of it can start on (`models`, `levels` as `{value, name}`;
    /// `model`, `level`: the ones its agents were on), from the settings its agents offered last,
    /// else another account's (all are Claude Code; v2's new agent dialog does the same). An
    /// account whose last turn to end stopped at its usage limit has `limit: true` and the
    /// `resetsAt` its agent said, until that time passes or a later turn ends otherwise (no
    /// usage read from Anthropic: that needs the account's token). `rateLimit`: what its agents
    /// last said of its rate limit ([`limit::rate_limit`]), since the hub started; `allowed`
    /// again once the reset it said has passed ([`limit::rate_limit_as_of`]); `usage`: the same
    /// as v2's usage bars list it ([`limit::usage_windows`]), only once a use was said;
    /// `quotaWarn`: the window past the highest share of `accounts.quotaWarn` it passed
    /// ([`limit::quota_warning`]), none while no use was said.
    fn accounts(&self) -> Vec<Value> {
        let entries = crate::accounts::entries(&self.root);
        let mut rows = self.account_folders(&entries);
        // A root with no account yet has the default one, not signed in, so the first screen
        // and the new agent dialog say how to sign in. Its folder is made (private, as
        // agent.start makes it) before the sign-in command names it.
        if rows.is_empty() {
            let dir = agent::account_dir(&self.root, DEFAULT_ACCOUNT);
            if faustian_hub_life::paths::ensure_private_dir(&dir).is_ok() {
                rows = self.account_folders(&entries);
            }
        }
        // A tool with one sign-in for the computer has a card and no folder.
        rows.extend(crate::accounts::single_rows(&self.root, &entries));
        // Faustian 2's cards name them (its accounts.json, read as it is).
        crate::accounts::dress(&mut rows, &entries);
        // What its agents (Claude Code's) said it is signed in as goes over what its folder says.
        for row in &mut rows {
            if row["tool"] != agent::CLAUDE.id {
                continue;
            }
            let id = row["id"].as_str().unwrap_or("").to_string();
            let Some(said) = self.auth_said(&id) else {
                continue;
            };
            let dir = agent::account_dir(&self.root, &id);
            row["signedIn"] = json!(said.signed_in());
            row["auth"] = json!({"kind": said.kind, "label": said.label});
            if said.signed_in() {
                row.as_object_mut().map(|r| r.remove("signIn"));
            } else if row.get("signIn").is_none() {
                let mut how = json!({"command": agent::sign_in_command(&dir)});
                if let Some(then) = agent::sign_in_then(&dir) {
                    how["then"] = json!(then);
                }
                row["signIn"] = how;
            }
        }
        let chats = self.chats.lock().unwrap();
        let latest = |account: Option<&str>| {
            chats
                .values()
                .filter(|e| !e.chat.seen_options.is_empty())
                .filter(|e| account.is_none_or(|a| e.chat.account == a))
                .max_by_key(|e| e.chat.last_activity)
                .map(|e| e.chat.seen_options.clone())
        };
        let any = latest(None).unwrap_or_default();
        let now = self.now_ms();
        let shares = self.quota_shares();
        for row in &mut rows {
            let id = row["id"].as_str().unwrap_or("").to_string();
            let running = chats
                .values()
                .filter(|e| e.chat.account == id && !e.chat.closed)
                .filter(|e| at_work_state(e))
                .count();
            let seen = latest(Some(&id)).unwrap_or_else(|| any.clone());
            let model = seen.iter().find(|o| is_model_option(o));
            let level = seen
                .iter()
                .find(|o| !is_model_option(o) && is_level_option(o));
            let choices = |o: Option<&Value>, most: usize| -> Value {
                let list: Vec<Value> = o
                    .and_then(|o| o["choices"].as_array())
                    .into_iter()
                    .flatten()
                    .take(most)
                    .map(|c| json!({"value": c["value"], "name": c["name"]}))
                    .collect();
                Value::Array(list)
            };
            let current = |o: Option<&Value>| o.map_or(json!(""), |o| o["current"].clone());
            row["running"] = json!(running);
            row["models"] = choices(model, 30);
            row["model"] = current(model);
            row["levels"] = choices(level, 10);
            row["level"] = current(level);
            // At its usage limit: the account's last turn to end stopped there, and the limit
            // has not opened again since (as far as the agent said when).
            let last_turn = chats
                .values()
                .filter(|e| e.chat.account == id && e.chat.stop.is_some())
                .max_by_key(|e| e.chat.last_activity);
            if let Some(e) = last_turn
                && e.chat.stop == Some("limit")
                && e.chat.resets_at.is_none_or(|at| at > now)
            {
                row["limit"] = json!(true);
                if let Some(at) = e.chat.resets_at {
                    row["resetsAt"] = json!(at);
                }
            }
            // What its agents last said of its rate limit (none read from the service).
            if let Some(rl) = chats
                .values()
                .filter(|e| e.chat.account == id)
                .filter_map(|e| e.chat.rate_limit.as_ref())
                .max_by_key(|rl| rl["seenAt"].as_i64().unwrap_or(0))
            {
                let rl = limit::rate_limit_as_of(rl, now);
                // As v2's usage bars list it; not given while no use was said (unknown).
                let usage = limit::usage_windows(&rl);
                if let Some(w) = limit::quota_warning(&usage, &shares) {
                    row["quotaWarn"] = w;
                }
                if !usage.is_empty() {
                    row["usage"] = json!(usage);
                }
                row["rateLimit"] = rl;
            }
        }
        rows
    }

    /// `accounts.add {label, tool?}`: an account of one of v2's seven tools (Claude Code when none
    /// is named), as v2's "Hesap ekle" makes one (its card in accounts.json, then its folder, or
    /// Antigravity's one card, [`crate::accounts::add`]); the answer is its `accounts.list` row,
    /// which says how to sign in with the tool's own command, and `accounts.changed` says it too.
    /// A tool Faustian does not know is BAD_ARGS.
    fn add_account(self: &Arc<Self>, args: &Map<String, Value>) -> Result<Value, HubError> {
        let label = args
            .get("label")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("accounts.add needs label"))?;
        let tool = match args.get("tool") {
            None | Some(Value::Null) => &agent::CLAUDE,
            Some(t) => t.as_str().and_then(agent::tool).ok_or_else(|| {
                bad(format!(
                    "accounts.add: unknown tool {t}; one of {}",
                    agent::TOOLS.map(|t| t.id).join(", ")
                ))
            })?,
        };
        let home = crate::places::home();
        let added = crate::accounts::add(&self.root, tool, label, home.as_deref());
        let id = added.map_err(|e| match e {
            crate::accounts::AddError::NoName => {
                bad("accounts.add needs a label that is not empty")
            }
            crate::accounts::AddError::Taken(id) => refused(
                ErrorCode::Conflict,
                Notice::new(
                    "account_exists",
                    json!({"id": id}),
                    format!("there is an account {id:?} already"),
                ),
            ),
            crate::accounts::AddError::Unreadable => refused(
                ErrorCode::Refused,
                Notice::new(
                    "accounts_file_unreadable",
                    json!({"file": crate::accounts::FILE}),
                    "accounts.json is there but is not a list of accounts; it is not written over",
                ),
            ),
            crate::accounts::AddError::Io(e) => HubError::new(
                ErrorCode::Internal,
                format!("the account could not be written: {e}"),
            ),
        })?;
        let row = self
            .accounts()
            .into_iter()
            .find(|r| r["id"] == id.as_str())
            .unwrap_or_else(|| json!({"id": id}));
        self.accounts_looked(true);
        Ok(json!({"account": row}))
    }

    /// `accounts.update {id, label?, color?, group?, defaultModel?}`: an account's card changed as
    /// v2's accounts page changes it ([`crate::accounts::update`]); the answer is its
    /// `accounts.list` row, and `accounts.changed` says it when it changed.
    fn update_account(self: &Arc<Self>, args: &Map<String, Value>) -> Result<Value, HubError> {
        let id = args
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("accounts.update needs id"))?;
        let said = |k: &str| args.get(k).and_then(Value::as_str);
        let change = crate::accounts::Change {
            label: said("label"),
            color: said("color"),
            group: said("group"),
            default_model: said("defaultModel"),
        };
        if [
            change.label,
            change.color,
            change.group,
            change.default_model,
        ]
        .iter()
        .all(Option::is_none)
        {
            return Err(bad(
                "accounts.update needs label, color, group or defaultModel",
            ));
        }
        let changed = crate::accounts::update(&self.root, id, &change).map_err(|e| match e {
            crate::accounts::UpdateError::BadId => bad(format!(
                "accounts.update: {id:?} is not an account (a plain folder name in accounts)"
            )),
            crate::accounts::UpdateError::NotFound => {
                HubError::new(ErrorCode::NotFound, format!("no account {id:?}"))
            }
            crate::accounts::UpdateError::NoName => {
                bad("accounts.update needs a label that is not empty")
            }
            crate::accounts::UpdateError::BadColour => {
                bad("accounts.update: color is # and six hex digits")
            }
            crate::accounts::UpdateError::Unreadable => refused(
                ErrorCode::Refused,
                Notice::new(
                    "accounts_file_unreadable",
                    json!({"file": crate::accounts::FILE}),
                    "accounts.json is there but is not a list of accounts; it is not written over",
                ),
            ),
            crate::accounts::UpdateError::Io(e) => HubError::new(
                ErrorCode::Internal,
                format!("the account could not be written: {e}"),
            ),
        })?;
        if changed {
            self.accounts_looked(true);
        }
        let row = self
            .accounts()
            .into_iter()
            .find(|r| r["id"] == id)
            .unwrap_or_else(|| json!({"id": id}));
        Ok(json!({"account": row}))
    }

    /// `accounts.signIn {id, cols, rows}`: the account card's "Giriş yap" (plan/05-deep §6.3).
    /// Claude Code with the account's folder (`CLAUDE_CONFIG_DIR`) in a terminal of the hub
    /// (purpose `signin`), which the app shows in the card; the folder's watch sees the sign-in
    /// and `accounts.changed` says it. When its program ends with code 0 by itself the account
    /// is read again at once, and a Claude account's agent asked who it is signed in as
    /// ([`Hub::signed_in_in_terminal`]): the folder may not show the sign-in. Only the proven window opens one
    /// (`proven_window_only`). An account's sign-in terminal still running is given again.
    fn sign_in_account(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        proven_window(conn, "accounts.signIn")?;
        let id = args
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("accounts.signIn needs id"))?;
        if agent::check_account(id).is_err() || id.starts_with('.') {
            return Err(bad(format!(
                "accounts.signIn: {id:?} is not an account (a plain folder name in accounts)"
            )));
        }
        let size = crate::term::size_arg(args)?;
        let entries = crate::accounts::entries(&self.root);
        let tool = crate::accounts::tool_of(&entries, id);
        let dir = agent::account_dir(&self.root, id);
        // A tool with one sign-in for the computer has its card and no folder.
        let known = if tool.single() {
            entries
                .iter()
                .any(|e| e["id"].as_str() == Some(id) && e["tool"].as_str() == Some(tool.id))
        } else {
            dir.is_dir()
        };
        if !known {
            return Err(HubError::new(
                ErrorCode::NotFound,
                format!("no account {id:?}"),
            ));
        }
        let Some(found) = agent::which(tool.program) else {
            if tool.id != agent::CLAUDE.id {
                let mut args = json!({"tool": tool.id, "name": tool.name, "program": tool.program});
                // A tool that runs on another one's program (DeepSeek on OpenCode's) names that.
                if let Some(on) = agent::TOOLS
                    .iter()
                    .find(|t| t.id == tool.program && t.id != tool.id)
                {
                    args["via"] = json!(on.name);
                }
                return Err(refused(
                    ErrorCode::Refused,
                    Notice::new(
                        "sign_in_no_program",
                        args,
                        format!(
                            "{} is not installed: no {} program",
                            tool.name, tool.program
                        ),
                    ),
                ));
            }
            let command = agent::claude_install_command();
            return Err(refused(
                ErrorCode::Refused,
                Notice::new(
                    "sign_in_no_claude",
                    json!({"command": command}),
                    format!("Claude Code is not installed; install it with: {command}"),
                ),
            ));
        };
        let found = found.to_string_lossy().into_owned();
        let login = tool.login.iter().map(|a| a.to_string());
        // A .cmd (npm's) runs through cmd.exe; a program on its own.
        let (program, list) = if cfg!(windows) && found.to_ascii_lowercase().ends_with(".cmd") {
            let list = ["/c".to_string(), found].into_iter().chain(login).collect();
            ("cmd.exe".to_string(), list)
        } else {
            (found, login.collect())
        };
        let env = sign_in_env(tool, &dir, &|k| std::env::var_os(k), crate::places::home());
        let label = self
            .accounts()
            .into_iter()
            .find(|r| r["id"] == id)
            .and_then(|r| r["label"].as_str().map(str::to_string))
            .unwrap_or_else(|| id.to_string());
        // What to type is read from the folder before the program starts: Claude Code writes its
        // .claude.json as it opens, which would make a fresh folder look used (and say /login).
        let then = agent::sign_in_then(&dir).filter(|_| tool.id == agent::CLAUDE.id);
        let mut answer = self
            .terms
            .open_sign_in(id, program, list, env, size, label)?;
        if let Some(then) = then {
            answer["then"] = json!(then);
        }
        Ok(answer)
    }

    /// `docker.containers {project?, all?}` (xxn13c): the containers, as the engine's own `ps`
    /// says them ([`crate::docker::containers`]), read off the hub's threads: `{containers:
    /// [{id, name, image, state, status, health?, exitCode?, ports, project?, service?}]}`.
    /// Only reads. No engine: `docker_not_found`; one that failed (not running, say):
    /// `docker_failed {error}`.
    fn docker_containers(conn: &Conn, id: u64, args: &Map<String, Value>) {
        let all = args.get("all").and_then(Value::as_bool).unwrap_or(true);
        let project = args
            .get("project")
            .and_then(Value::as_str)
            .map(str::to_string);
        let conn = conn.clone();
        tokio::spawn(async move {
            let answer = match crate::docker::containers(all, project.as_deref()).await {
                Ok(list) => Ok(json!({"containers": list})),
                Err(crate::docker::PsError::NoEngine) => Err(docker_not_found()),
                Err(crate::docker::PsError::Failed(error)) => Err(refused(
                    ErrorCode::Refused,
                    Notice::new(
                        "docker_failed",
                        json!({"error": error}),
                        format!("the containers could not be read: {error}"),
                    ),
                )),
            };
            conn.reply(id, answer);
        });
    }

    /// `docker.shell {container, user?, cols, rows}` (HUB-34, xxn13c): a shell in a running
    /// container in a terminal of the hub ([`crate::term::Terms::open_docker`]), with docker, or
    /// podman where there is no docker (v2's `docker/service.js` `terminalCommand`). Only the
    /// proven window opens one (`proven_window_only`); a container or user that is not a plain
    /// name is refused before any program runs, so none is read as one of docker's options.
    fn docker_shell(&self, conn: &Conn, args: &Map<String, Value>) -> Result<Value, HubError> {
        proven_window(conn, "docker.shell")?;
        let container = args
            .get("container")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("docker.shell needs container"))?;
        if !docker_name(container, false) {
            return Err(bad(format!(
                "docker.shell: {container:?} is not a container's name or id"
            )));
        }
        let user = match args.get("user") {
            None | Some(Value::Null) => None,
            Some(Value::String(u)) if docker_name(u, true) => Some(u.as_str()),
            Some(u) => {
                return Err(bad(format!(
                    "docker.shell: {u} is not a user's name or uid"
                )));
            }
        };
        let size = crate::term::size_arg(args)?;
        let Some(program) = crate::docker::engine() else {
            return Err(docker_not_found());
        };
        self.terms.open_docker(
            program.to_string_lossy().into_owned(),
            container,
            user,
            size,
        )
    }

    /// `accounts.remove {id}`: v2's Kaldır, once the app asked: its folder goes to the root's trash
    /// (a link there as the link) and its card goes ([`crate::accounts::remove`]); the answer says
    /// where it went (`trash`), and `accounts.changed` says it is gone. An
    /// account with a chat that is not closed is refused (`account_busy`), as v2 refuses one with
    /// an open chat: that chat's next turn would make its folder again.
    fn remove_account(self: &Arc<Self>, args: &Map<String, Value>) -> Result<Value, HubError> {
        let id = args
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("accounts.remove needs id"))?;
        let open = self
            .chats
            .lock()
            .unwrap()
            .values()
            .filter(|e| e.chat.account == id && !e.chat.closed)
            .count();
        if open > 0 {
            return Err(refused(
                ErrorCode::Conflict,
                Notice::new(
                    "account_busy",
                    json!({"id": id, "chats": open}),
                    format!("account {id:?} has {open} chat(s) not closed; close them first"),
                ),
            ));
        }
        let moved = crate::accounts::remove(&self.root, id).map_err(|e| match e {
            crate::accounts::RemoveError::BadId => bad(format!(
                "accounts.remove: {id:?} is not an account (a plain folder name in accounts)"
            )),
            crate::accounts::RemoveError::NotFound => {
                HubError::new(ErrorCode::NotFound, format!("no account {id:?}"))
            }
            crate::accounts::RemoveError::Unreadable => refused(
                ErrorCode::Refused,
                Notice::new(
                    "accounts_file_unreadable",
                    json!({"file": crate::accounts::FILE}),
                    "accounts.json is there but is not a list of accounts; it is not written over",
                ),
            ),
            crate::accounts::RemoveError::Io(e) => HubError::new(
                ErrorCode::Internal,
                format!("the account could not be removed: {e}"),
            ),
        })?;
        // What its agents said of its sign-in was of the folder that is gone.
        self.auth.lock().unwrap().remove(id);
        self.accounts_looked(true);
        let mut answer = json!({"id": id, "removed": true});
        if let Some(at) = moved {
            answer["trash"] = json!(at);
        }
        Ok(answer)
    }

    /// The closed chats' rows, newest first.
    fn history(&self, args: &Map<String, Value>) -> Value {
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .map_or(usize::MAX, |l| l as usize);
        let chats = self.chats.lock().unwrap();
        let mut closed: Vec<&Entry> = chats.values().filter(|e| e.chat.closed).collect();
        closed.sort_by_key(|e| std::cmp::Reverse(e.chat.last_activity));
        Value::Array(
            closed
                .into_iter()
                .take(limit)
                .map(|e| {
                    let mut row = e.chat.summary();
                    if let Some(first) = e.chat.first_message() {
                        row["first"] = json!(first);
                    }
                    row
                })
                .collect(),
        )
    }

    /// `chats.search` ([`crate::search`]): the chats, open and closed, whose name or messages
    /// hold a text, the most recently active first, each with where it matched.
    fn search(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let text = args
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if text.is_empty() || text.chars().count() > crate::search::TEXT_MAX {
            return Err(bad(format!(
                "text: 1 to {} characters to look for",
                crate::search::TEXT_MAX
            )));
        }
        let needle = crate::search::folded(text);
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .map_or(50, |l| l.clamp(1, 200) as usize);
        // All chats are in memory (closed ones too, since the hub started): nothing is read
        // from disk. Reading them all takes a moment with many (about 50 ms for 1 000 chats of
        // 100 messages, see search.rs): off the runtime's turn.
        let rows = tokio::task::block_in_place(|| {
            let chats = self.chats.lock().unwrap();
            let mut all: Vec<&Entry> = chats.values().collect();
            all.sort_by_key(|e| std::cmp::Reverse(e.chat.last_activity));
            all.into_iter()
                .filter_map(|e| {
                    let m = crate::search::matched(&e.chat, &needle)?;
                    Some(json!({"chat": e.chat.summary(), "closed": e.chat.closed, "match": m}))
                })
                .take(limit)
                .collect()
        });
        Ok(Value::Array(rows))
    }

    /// An account may have been signed in or out ([`crate::signins`]): when one was (an
    /// account folder made or removed alone is not), `accounts.changed` goes to events
    /// subscribers, and each open chat of an account now signed in that did not start for want
    /// of it starts once more (still not signed in, or failing otherwise, it says so again and
    /// waits for the user).
    pub fn accounts_seen(self: &Arc<Self>) {
        self.accounts_looked(false);
    }

    /// A chat that did not start for want of something this computer lacked (`setup_needed`)
    /// and whose message waits starts once more, once, when that step is done (installed in a
    /// terminal meanwhile): its message goes then, or the next step says what is missing. The
    /// daemon looks each second, and `accounts.list` each time it is asked; only waiting chats
    /// are looked at, and with none nothing is.
    pub fn setup_seen(self: &Arc<Self>) {
        self.setup_waiting(None);
    }

    /// [`Hub::setup_seen`] with what this computer lacks just looked at ([`agent::setup`]).
    pub fn setup_seen_with(self: &Arc<Self>, needs: &[agent::Need]) {
        self.setup_waiting(Some(needs));
    }

    fn setup_waiting(self: &Arc<Self>, needs: Option<&[agent::Need]>) {
        // Each waiting chat, with the step its last notice named.
        let waiting: Vec<(String, String, String)> = {
            let chats = self.chats.lock().unwrap();
            chats
                .values()
                .filter(|e| {
                    e.chat.not_started == Some("setup_needed")
                        && !e.chat.closed
                        && e.session.agent.is_none()
                        && !e.session.queue.is_empty()
                })
                .filter_map(|e| {
                    let what = e.chat.items.iter().rev().find_map(|i| {
                        (i["code"] == "setup_needed").then(|| i["args"]["what"].as_str())?
                    })?;
                    Some((e.chat.key.clone(), e.chat.account.clone(), what.to_string()))
                })
                .collect()
        };
        if waiting.is_empty() {
            return;
        }
        let looked;
        let needs = match needs {
            Some(n) => n,
            None => {
                looked = agent::setup(&self.root);
                &looked
            }
        };
        for (key, account, what) in waiting {
            let now = first_need(needs, self.may_start_as(&account)).map(|n| n.what);
            if now == Some(what.as_str()) {
                continue;
            }
            self.with_chat(&key, |e| {
                if e.chat.not_started == Some("setup_needed") && e.session.agent.is_none() {
                    self.start_again(e);
                }
            });
        }
    }

    /// [`Hub::accounts_seen`]; `changed`: something of an account changed though who is signed
    /// in may not have (what an agent said it is signed in as), so `accounts.changed` goes all
    /// the same.
    fn accounts_looked(self: &Arc<Self>, changed: bool) {
        // As accounts.list says it, without making the default account's folder.
        let now: std::collections::BTreeSet<String> = self
            .account_folders(&crate::accounts::entries(&self.root))
            .iter()
            .filter_map(|r| {
                let id = r["id"].as_str()?;
                let file = r["signedIn"] == true;
                let yes = self.auth_said(id).map_or(file, |a| a.signed_in());
                yes.then(|| id.to_string())
            })
            .collect();
        let became: Vec<String> = {
            let mut last = self.signed_in.lock().unwrap();
            if *last == now && !changed {
                return;
            }
            let became = now.difference(&last).cloned().collect();
            *last = now;
            became
        };
        // Looked at twice at once (the folder's watch and an agent's word), the same rows go
        // once.
        let rows = self.accounts();
        {
            let mut told = self.accounts_told.lock().unwrap();
            if told.as_ref() != Some(&rows) {
                *told = Some(rows.clone());
                self.events.lock().unwrap().accounts(rows);
            }
        }
        let mut chats = self.chats.lock().unwrap();
        for e in chats.values_mut() {
            if e.chat.not_started == Some("sign_in_needed")
                && !e.chat.closed
                && e.session.agent.is_none()
                && became.contains(&e.chat.account)
            {
                self.start_again(e);
            }
        }
    }

    /// What `account`'s agents last said it is signed in as, while its `.claude.json` has not
    /// changed since ([`AuthSeen`]).
    /// Only a Claude Code account runs chats so far: another tool's (its card's) is refused
    /// before anything is made, so Claude Code never runs in its folder.
    fn claude_account(&self, account: &str) -> Result<(), HubError> {
        let tool = crate::accounts::tool_of(&crate::accounts::entries(&self.root), account);
        if tool.id == agent::CLAUDE.id {
            return Ok(());
        }
        Err(HubError::new(
            ErrorCode::Refused,
            format!(
                "{account} is a {} account: only Claude Code runs chats in Faustian so far",
                tool.name
            ),
        ))
    }

    /// The account folders' `accounts.list` rows, each of the tool its card names
    /// ([`crate::accounts::tool_of`]).
    fn account_folders(&self, entries: &[Value]) -> Vec<Value> {
        agent::list_accounts_of(&self.root, &|id| crate::accounts::tool_of(entries, id))
    }

    fn auth_said(&self, account: &str) -> Option<AuthSeen> {
        let stamp = claude_json_stamp(&agent::account_dir(&self.root, account));
        self.auth
            .lock()
            .unwrap()
            .get(account)
            .filter(|a| a.stamp == stamp)
            .cloned()
    }

    /// Whether a chat with `account` may start without a sign-in first: its folder says it is
    /// signed in, or its agents said so (an API key, say), or none of them has said anything
    /// since its folder was last written and Claude Code has been run with it: the agent then
    /// says (an API key the folder does not show starts; one signed out is refused by the
    /// adapter, said as `sign_in_needed`, and the next start is held back by its word). Only a
    /// fresh folder, or an agent's "not signed in", holds a start back before it is tried; an
    /// account signed in again in a terminal since is not.
    fn may_start_as(&self, account: &str) -> bool {
        let dir = agent::account_dir(&self.root, account);
        agent::signed_in(&dir)
            || self
                .auth_said(account)
                .map_or_else(|| agent::used(&dir), |a| a.signed_in())
    }

    /// An agent said something new of its account's rate limit: `accounts.changed` says it (its
    /// rows carry `rateLimit`), at once, or, when one went less than [`RATE_TELL_GAP`] ago, once
    /// that time is up, with what was said last by then.
    fn rate_heard(self: &Arc<Self>) {
        self.rate_reset_arm();
        let now = tokio::time::Instant::now();
        let later = {
            let mut t = self.rate_told.lock().unwrap();
            match t.last {
                Some(last) if now < last + RATE_TELL_GAP => {
                    if t.due {
                        return;
                    }
                    t.due = true;
                    Some(last + RATE_TELL_GAP)
                }
                _ => {
                    t.last = Some(now);
                    None
                }
            }
        };
        let Some(at) = later else {
            return self.accounts_looked(true);
        };
        let me = Arc::clone(self);
        tokio::spawn(async move {
            tokio::time::sleep_until(at).await;
            {
                let mut t = me.rate_told.lock().unwrap();
                t.due = false;
                t.last = Some(tokio::time::Instant::now());
            }
            me.accounts_looked(true);
        });
    }

    /// Now, in ms, as rate limits are read against it.
    fn now_ms(&self) -> i64 {
        Timestamp::now().as_millisecond() + self.clock_skew.load(Ordering::Relaxed)
    }

    /// The nearest reset still to come of what each account's agents last said of its rate
    /// limit (its own `resetsAt` or a window's): when its `accounts.list` row changes by itself
    /// ([`limit::rate_limit_as_of`]).
    fn next_rate_reset(&self, now: i64) -> Option<i64> {
        let chats = self.chats.lock().unwrap();
        let mut last: HashMap<&str, &Value> = HashMap::new();
        for e in chats.values() {
            if let Some(rl) = e.chat.rate_limit.as_ref() {
                let seen = |v: &Value| v["seenAt"].as_i64().unwrap_or(0);
                let keep = last
                    .get(e.chat.account.as_str())
                    .is_none_or(|o| seen(o) < seen(rl));
                if keep {
                    last.insert(e.chat.account.as_str(), rl);
                }
            }
        }
        last.values()
            .flat_map(|rl| {
                let windows = rl["windows"]
                    .as_object()
                    .into_iter()
                    .flat_map(|w| w.values());
                std::iter::once(&rl["resetsAt"]).chain(windows.map(|w| &w["resetsAt"]))
            })
            .filter_map(Value::as_i64)
            .filter(|at| *at > now)
            .min()
    }

    /// Sets the one wake-up at the nearest reset to come ([`Hub::next_rate_reset`]): then
    /// `accounts.changed` gives the rows as they are once it has passed (`allowed` again), and the
    /// next one is set. A nearer or later one replaces it; none is set when no reset is to come,
    /// so an idle hub does not wake for this.
    fn rate_reset_arm(self: &Arc<Self>) {
        let now = self.now_ms();
        let next = self.next_rate_reset(now);
        let mut set = self.rate_reset.lock().unwrap();
        if set.as_ref().map(|(at, _)| *at) == next {
            return;
        }
        if let Some((_, task)) = set.take() {
            task.abort();
        }
        let Some(at) = next else {
            return;
        };
        let me = Arc::clone(self);
        let wait = Duration::from_millis(u64::try_from(at - now).unwrap_or(0));
        let task = tokio::spawn(async move {
            tokio::time::sleep(wait).await;
            {
                let mut set = me.rate_reset.lock().unwrap();
                if set.as_ref().is_some_and(|(a, _)| *a == at) {
                    *set = None;
                }
            }
            // The rows as of now; the same as told before are not told again.
            me.accounts_looked(true);
            me.rate_reset_arm();
        });
        *set = Some((at, task.abort_handle()));
    }

    /// A chat's agent said who it is signed in as ([`AgentEvent::Auth`]): kept for its account,
    /// and `accounts.changed` goes when that changed; chats waiting for its sign-in start once
    /// more when it is signed in now.
    fn auth_seen(self: &Arc<Self>, key: &str, kind: String, label: String) {
        let Some(account) = self.with_chat(key, |e| e.chat.account.clone()) else {
            return;
        };
        self.auth_said_now(account, kind, label);
    }

    /// `account`'s adapter refused a session as not signed in (ACP `authRequired`): kept as its
    /// agents' word ([`Hub::auth_seen`]) at once, with the words they said for it before, if any.
    fn auth_refused(self: &Arc<Self>, account: &str) {
        let label = self
            .auth_said(account)
            .filter(|a| !a.signed_in())
            .map(|a| a.label)
            .unwrap_or_default();
        self.auth_said_now(account.to_string(), "none".into(), label);
    }

    fn auth_said_now(self: &Arc<Self>, account: String, kind: String, label: String) {
        let seen = AuthSeen {
            kind,
            label,
            stamp: claude_json_stamp(&agent::account_dir(&self.root, &account)),
        };
        let before = self.auth.lock().unwrap().insert(account, seen.clone());
        if before.as_ref() != Some(&seen) {
            self.accounts_looked(true);
        }
    }

    /// `places.list`: the folders to start an agent in ([`places`]): those chats worked in, the
    /// most recently used first, then repositories found under the home's code folders.
    fn places(&self, args: &Map<String, Value>) -> Value {
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .map_or(6, |l| l.clamp(1, 50) as usize);
        let (used, open) = {
            let chats = self.chats.lock().unwrap();
            let mut used: BTreeMap<String, u64> = BTreeMap::new();
            let mut open: BTreeMap<String, usize> = BTreeMap::new();
            for e in chats.values().filter(|e| !e.chat.folder.is_empty()) {
                let last = used.entry(e.chat.folder.clone()).or_default();
                *last = (*last).max(e.chat.last_activity);
                if !e.chat.closed {
                    *open.entry(e.chat.folder.clone()).or_default() += 1;
                }
            }
            (used.into_iter().collect::<Vec<_>>(), open)
        };
        let home = places::home();
        // The home's code folders are looked through only when the used ones do not fill the list.
        let found = match places_home(home.as_deref(), &self.root) {
            Some(h) if used.len() < limit => places::discover(&h),
            _ => Vec::new(),
        };
        let rows: Vec<Value> = places::offer(&used, &found, limit)
            .iter()
            .map(|p| places::row(p, home.as_deref(), open.get(&p.path).copied().unwrap_or(0)))
            .collect();
        // git's reading can take a moment: off the runtime's turn.
        let kept = tokio::task::block_in_place(|| crate::worktree::list(&self.root));
        let worktrees: Vec<Value> = kept
            .iter()
            .map(|k| {
                let chats: usize = open
                    .iter()
                    .filter(|(f, _)| Path::new(f.as_str()).starts_with(&k.folder))
                    .map(|(_, n)| n)
                    .sum();
                json!({
                    "folder": k.folder.to_string_lossy(),
                    "branch": k.branch,
                    "repo": k.repo.to_string_lossy(),
                    "chats": chats,
                    "uncommitted": k.uncommitted,
                    "unmerged": k.unmerged,
                })
            })
            .collect();
        json!({"places": rows, "worktrees": worktrees})
    }

    /// `chat.resume`: a closed chat is open again (asleep). `false` when it was not closed.
    fn reopen(&self, e: &mut Entry) -> bool {
        if !e.chat.closed {
            return false;
        }
        e.chat.closed = false;
        e.chat.dirty = true;
        true
    }

    fn resume_chat(&self, args: &Map<String, Value>) -> Result<Value, HubError> {
        let name = args
            .get("chat")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("chat.resume needs chat"))?;
        let mut chats = self.chats.lock().unwrap();
        let e = Self::chat_of(&mut chats, name)?;
        let back = self.reopen(e);
        let answer = json!({
            "chat": e.chat.key,
            "state": e.chat.state,
            "sleeping": e.chat.summary()["sleeping"],
        });
        if back {
            let key = e.chat.key.clone();
            team_ops::starter_closed(&mut chats, &key, false);
        }
        self.events.lock().unwrap().list(Self::summaries(&chats));
        Ok(answer)
    }

    /// Sends `chat.list` to the events subscribers when the list changed (the daemon calls it
    /// every 150 ms, so a burst of changes is one event).
    pub fn publish_list(&self) {
        if let Some(me) = self.me.upgrade() {
            me.deliver_summaries();
        }
        self.close_handed_over();
        let seen = self.seen();
        let bound = self.item_chats.lock().unwrap().clone();
        let mut chats = self.chats.lock().unwrap();
        team_ops::set_peers(&mut chats, &seen, &mut self.team.lock().unwrap().peers_seen);
        let asking: std::collections::HashSet<String> = bound
            .keys()
            .filter(|k| Self::find(&mut chats, k).is_some_and(|e| waits_on_you(&e.chat)))
            .cloned()
            .collect();
        let mut events = self.events.lock().unwrap();
        events.list(Self::summaries(&chats));
        drop(chats);
        let mut was = self.item_asking.lock().unwrap();
        // v2's `chatsChanged`: an item whose chat starts or stops waiting on a permission is sent
        // again (its `needsYou`, [`Hub::items_live`]).
        for key in was.symmetric_difference(&asking) {
            if let Some(b) = bound.get(key) {
                events.projects(b.project(), vec![b.item().to_string()]);
            }
        }
        *was = asking;
    }

    /// Chats handed over ([`handover`]): one whose new chat is at work, and which has nothing
    /// left for the user, closes [`handover::CLOSE_AFTER`] later; one whose new chat did not
    /// get going stays and says so.
    fn close_handed_over(&self) {
        let mut to_close = Vec::new();
        {
            let mut chats = self.chats.lock().unwrap();
            let pending: Vec<(String, String, usize)> = chats
                .iter()
                .filter_map(|(k, e)| {
                    let h = e.session.handover.as_ref()?;
                    Some((k.clone(), h.next.clone(), h.seen))
                })
                .collect();
            for (old, next, seen) in pending {
                let step =
                    handover::step(&chats[&old].chat, seen, chats.get(&next).map(|e| &e.chat));
                let Some(e) = chats.get_mut(&old) else {
                    continue;
                };
                match step {
                    handover::Step::Wait => {
                        if let Some(h) = &mut e.session.handover {
                            h.ready_since = None;
                        }
                    }
                    handover::Step::Close => {
                        let Some(h) = &mut e.session.handover else {
                            continue;
                        };
                        let since = *h.ready_since.get_or_insert_with(Instant::now);
                        if since.elapsed() >= handover::CLOSE_AFTER {
                            e.session.handover = None;
                            to_close.push(old);
                        }
                    }
                    handover::Step::Failed => {
                        e.session.handover = None;
                        let name = e
                            .chat
                            .handed_to
                            .as_ref()
                            .and_then(|t| t["name"].as_str())
                            .unwrap_or("The new chat")
                            .to_string();
                        e.chat.close_open();
                        e.chat.notice(&Notice::new(
                            "handover_failed",
                            json!({"name": name}),
                            format!("{name} did not get going, so this chat stays open."),
                        ));
                    }
                    handover::Step::Kept => e.session.handover = None,
                }
            }
        }
        for key in to_close {
            let mut args = Map::new();
            args.insert("chat".into(), json!(key));
            let _ = self.close_chat(&args);
        }
    }

    fn subscribe_events(&self, conn: &Conn, id: u64, args: &Map<String, Value>) {
        let kinds = args.get("kinds").and_then(Value::as_array).map(|k| {
            k.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        });
        let since = args.get("since").and_then(Value::as_u64);
        let sub = format!("s{}", self.next_sub.fetch_add(1, Ordering::Relaxed) + 1);
        // Both locks held: no change slips between the list in the answer and the events after.
        let chats = self.chats.lock().unwrap();
        self.events
            .lock()
            .unwrap()
            .subscribe(conn, id, sub, kinds, since, Self::summaries(&chats));
    }

    fn unsubscribe_events(
        &self,
        conn: &Conn,
        args: &Map<String, Value>,
    ) -> Result<Value, HubError> {
        let sub = args
            .get("sub")
            .and_then(Value::as_str)
            .ok_or_else(|| bad("events.unsubscribe needs sub"))?;
        self.events.lock().unwrap().unsubscribe(conn, sub);
        Ok(json!({"sub": sub}))
    }

    fn arc(&self) -> Arc<Hub> {
        self.me.upgrade().expect("the hub is alive while it serves")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The MCP settings of a home are read only for a root that is one of its Faustian folders
    /// or holds it (a test's hub): a hub on any other root opens nothing of the user's home.
    #[test]
    fn a_hub_reads_mcp_settings_only_of_its_own_home() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let elsewhere = tmp.path().join("scratch");
        assert_eq!(servers_home(Some(&home), &elsewhere), None);
        assert_eq!(servers_home(None, &home.join(".faustian-preview")), None);
        for own in [".faustian-preview", ".faustian"] {
            assert_eq!(
                servers_home(Some(&home), &home.join(own)),
                Some(home.clone())
            );
        }
        assert_eq!(servers_home(Some(&home), tmp.path()), Some(home.clone()));
    }

    /// A sign-in terminal gets its tool's variable with the account's folder and nothing of the
    /// home's; OpenCode's also gets mise's own data folder back, when it is there and not set;
    /// Antigravity's gets none (one sign-in for the computer).
    #[test]
    fn a_sign_in_terminal_gets_its_tools_folder() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("root/accounts/x");
        let none = |_: &str| None;
        let env = |id: &str, var: &dyn Fn(&str) -> Option<std::ffi::OsString>| {
            sign_in_env(
                agent::tool(id).unwrap(),
                &dir,
                var,
                Some(home.path().to_path_buf()),
            )
        };
        let d = dir.to_string_lossy().into_owned();
        assert_eq!(env("codex", &none), [("CODEX_HOME".to_string(), d.clone())]);
        assert_eq!(
            env("claude", &none),
            [("CLAUDE_CONFIG_DIR".to_string(), d.clone())]
        );
        assert!(env("antigravity", &none).is_empty());
        assert_eq!(
            env("opencode", &none),
            [("XDG_DATA_HOME".to_string(), d.clone())],
            "no mise here"
        );
        // Built part by part, as the hub builds it: on Windows the parts join with a backslash.
        let mise = home.path().join(".local").join("share").join("mise");
        std::fs::create_dir_all(&mise).unwrap();
        assert_eq!(
            env("deepseek", &none),
            [
                ("XDG_DATA_HOME".to_string(), d.clone()),
                (
                    "MISE_DATA_DIR".to_string(),
                    mise.to_string_lossy().into_owned()
                )
            ]
        );
        let set = |k: &str| (k == "MISE_DATA_DIR").then(|| "/elsewhere".into());
        assert_eq!(env("opencode", &set).len(), 1, "set already: as it is");
    }

    /// An account's rate limit that stopped it says when it opens again: at that time (and not
    /// before) one `accounts.changed` gives its row `allowed` again, with no one asking; the
    /// hub then sets no further wake-up. A nearer reset said later replaces the wake-up; a reset
    /// already past, or none, sets none. On tokio's paused clock, the wall clock moved with it.
    #[tokio::test(start_paused = true)]
    async fn an_accounts_rate_limit_is_told_again_once_its_reset_has_passed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("accounts/claude")).unwrap();
        let (stop, _) = watch::channel(false);
        let hub = Hub::new(
            dir.path(),
            1,
            stop,
            false,
            Arc::new(|_: &str, _: Value| {}),
            crate::tree::Tree::new(),
        );
        let start = hub.now_ms();
        let chat = Chat::new(
            "hub:1".into(),
            "Chat 1".into(),
            "claude".into(),
            "/w".into(),
            1,
        );
        hub.chats.lock().unwrap().insert(
            "hub:1".into(),
            Entry {
                chat,
                session: Session::new(VecDeque::new()),
            },
        );
        let say = |rl: Value| {
            hub.with_chat("hub:1", |e| e.chat.rate_limit = Some(rl));
            hub.rate_heard();
        };
        let told = || -> Vec<Value> {
            hub.events
                .lock()
                .unwrap()
                .kept()
                .into_iter()
                .filter(|(e, _)| *e == "accounts.changed")
                .map(|(_, d)| d["accounts"][0]["rateLimit"].clone())
                .collect()
        };
        let wait = |ms: i64| {
            hub.clock_skew.fetch_add(ms, Ordering::Relaxed);
            tokio::time::advance(Duration::from_millis(ms as u64))
        };

        say(json!({"status": "rejected", "resetsAt": start + 3_600_000, "seenAt": start}));
        assert_eq!(told().len(), 1, "said at once");
        assert_eq!(told()[0]["status"], "rejected");
        assert_eq!(
            hub.rate_reset.lock().unwrap().as_ref().map(|r| r.0),
            Some(start + 3_600_000)
        );

        // A nearer one said: the wake-up moves to it.
        wait(2_000).await;
        say(
            json!({"status": "rejected", "resetsAt": start + 60_000, "seenAt": start + 2_000,
            "windows": {"seven_day": {"status": "allowed", "resetsAt": start + 90_000}}}),
        );
        tokio::task::yield_now().await;
        assert_eq!(told().len(), 2);
        assert_eq!(
            hub.rate_reset.lock().unwrap().as_ref().map(|r| r.0),
            Some(start + 60_000)
        );

        wait(57_000).await;
        tokio::task::yield_now().await;
        assert_eq!(told().len(), 2, "nothing before the reset");
        wait(1_000).await;
        for _ in 0..3 {
            tokio::task::yield_now().await;
        }
        let all = told();
        assert_eq!(all.len(), 3, "once at the reset: {all:?}");
        assert_eq!(all[2]["status"], "allowed", "{all:?}");
        assert_eq!(all[2]["windows"]["seven_day"].get("utilization"), None);
        // Then the window's own reset, once.
        assert_eq!(
            hub.rate_reset.lock().unwrap().as_ref().map(|r| r.0),
            Some(start + 90_000)
        );
        wait(30_000).await;
        for _ in 0..3 {
            tokio::task::yield_now().await;
        }
        // The window had no use said, so its row is as it was: nothing more is told.
        assert_eq!(told().len(), 3, "{:?}", told());
        assert!(
            hub.rate_reset.lock().unwrap().is_none(),
            "no reset to come, no wake-up"
        );
        wait(3_600_000).await;
        tokio::task::yield_now().await;
        assert_eq!(told().len(), 3, "an idle hub is not woken again");

        // A reset already past, or none: no wake-up.
        let now = hub.now_ms();
        say(json!({"status": "rejected", "resetsAt": now - 1, "seenAt": now}));
        assert!(hub.rate_reset.lock().unwrap().is_none());
        say(json!({"status": "allowed_warning", "utilization": 0.9, "seenAt": now + 1}));
        assert!(hub.rate_reset.lock().unwrap().is_none());
    }

    /// `FAUSTIAN_LANG` as the app gives it (`tr`), or as a locale names it: Turkish names a new
    /// chat `Sohbet`, anything else or nothing `Chat`.
    #[test]
    fn a_new_chat_is_named_in_the_hubs_language() {
        for (lang, word) in [
            (Some("tr"), "Sohbet"),
            (Some("tr_TR.UTF-8"), "Sohbet"),
            (Some(" TR "), "Sohbet"),
            (Some("en"), "Chat"),
            (Some(""), "Chat"),
            (None, "Chat"),
        ] {
            assert_eq!(chat_word(lang), word, "{lang:?}");
        }
    }

    /// The composer's ↻ sends the agent's own command, as v2 does (Claude Code's reconnects every
    /// server), labelled in the hub's language; a tool with no such command has none.
    #[test]
    fn the_mcp_refresh_is_each_agents_own_command_labelled_in_the_hubs_language() {
        assert_eq!(mcp_refresh_text("claude"), Some("/mcp reconnect all"));
        assert_eq!(mcp_refresh_text("codex"), Some("/mcp reconnect"));
        assert_eq!(mcp_refresh_text("gemini"), None);
        assert_eq!(mcp_refresh_label(Some("tr_TR.UTF-8")), "MCP Yenileme");
        assert_eq!(mcp_refresh_label(Some("en")), "MCP Refresh");
        assert_eq!(mcp_refresh_label(None), "MCP Refresh");
    }

    /// An agent that did not start: what kind of failure, beside its raw error.
    #[test]
    fn an_agent_that_did_not_start_says_what_kind_of_failure() {
        use agent::AgentError;
        use std::io::{Error, ErrorKind};
        let kind = |e: AgentError| Value::Object(did_not_start_kind(&e));
        let exited = |code| AgentError::Exited {
            code,
            stderr_tail: "Error: Cannot find module".into(),
        };
        assert_eq!(kind(exited(Some(1))), json!({"kind": "exited", "code": 1}));
        assert_eq!(kind(exited(None)), json!({"kind": "exited", "code": null}));
        assert_eq!(
            kind(AgentError::Spawn(Error::from(ErrorKind::NotFound))),
            json!({"kind": "not_found"})
        );
        assert_eq!(
            kind(AgentError::Spawn(Error::from(ErrorKind::PermissionDenied))),
            json!({"kind": "no_permission"})
        );
        for other in [
            AgentError::Spawn(Error::other("boom")),
            AgentError::Missing("no adapter".into()),
            AgentError::Protocol("not ACP".into()),
            AgentError::Rpc {
                code: -32603,
                message: "boom".into(),
            },
        ] {
            assert_eq!(kind(other), json!({"kind": "other"}));
        }
    }

    #[test]
    fn a_turn_stopped_at_the_limit_says_so_in_its_own_notice() {
        let mut c = Chat::new("hub:1".into(), "Chat 1".into(), "a".into(), "/w".into(), 1);
        let failed = || {
            Notice::new(
                "turn_failed",
                json!({"error": "boom"}),
                "the turn failed: boom",
            )
        };
        let n = at_the_limit(&c, failed(), "boom");
        assert_eq!(
            (n.code, n.args, n.text),
            (
                "turn_failed",
                json!({"error": "boom"}),
                "the turn failed: boom".into()
            )
        );
        c.set_stop("limit", None);
        let n = at_the_limit(&c, failed(), "boom");
        assert_eq!(
            (n.code, n.args, n.text),
            (
                "usage_limit",
                json!({"resetsAt": null, "error": "boom"}),
                "The account's usage limit is reached.".into()
            )
        );
        c.set_stop("limit", Some(1_767_225_600_000));
        let n = at_the_limit(&c, failed(), "boom");
        assert_eq!(n.args["resetsAt"], 1_767_225_600_000i64);
        assert!(
            n.text
                .starts_with("The account's usage limit is reached; it opens again at 202"),
            "{}",
            n.text
        );
    }

    #[test]
    fn a_folder_an_agent_cannot_work_in_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let ok = dir.path().join("work");
        std::fs::create_dir_all(&ok).unwrap();
        assert!(check_folder(&ok).is_ok());
        let why = |p: &Path| check_folder(p).unwrap_err();
        let n = why(Path::new(""));
        assert!(n.text.contains("No folder was given"));
        assert_eq!((n.code, &n.args), ("folder_none", &json!({})));
        let n = why(Path::new("work"));
        assert!(n.text.contains("is not a full path"));
        assert_eq!(
            (n.code, &n.args),
            ("folder_not_full_path", &json!({"folder": "work"}))
        );
        let gone = dir.path().join("gone");
        let n = why(&gone);
        let w = &n.text;
        assert!(
            w.contains("does not exist") && w.contains(&*gone.to_string_lossy()),
            "{w}"
        );
        assert_eq!(
            (n.code, &n.args),
            ("folder_missing", &json!({"folder": gone.to_string_lossy()}))
        );
        let file = dir.path().join("notes.md");
        std::fs::write(&file, "x").unwrap();
        let n = why(&file);
        assert!(n.text.contains("is a file, not a folder"));
        assert_eq!(n.code, "folder_is_file");
    }

    #[test]
    fn a_cards_detail_is_the_first_text_input_in_v2s_order() {
        let call = json!({"rawInput": {"url": "https://example.com", "command": 3, "path": "/a"}});
        assert_eq!(
            tool_detail(&call),
            "/a",
            "path comes before url; a number is skipped"
        );
        assert_eq!(tool_detail(&json!({"rawInput": {"other": "x"}})), "");
        assert_eq!(tool_detail(&json!({})), "");
    }

    /// v2's `optionOf`: an effort the tool gives no category is found by its id; a model is
    /// never taken for one, and a row with neither is no effort.
    #[test]
    fn an_effort_is_found_by_its_id_when_the_tool_gives_no_category() {
        let rows = [
            json!({"id": "model", "category": "", "current": "opus",
                "choices": [{"value": "opus"}, {"value": "reasoning-max"}]}),
            json!({"id": "reasoning_effort", "category": "", "current": "low",
                "choices": [{"value": "low"}, {"value": "high"}]}),
        ];
        assert_eq!(
            start_setting(&rows, "effort", "high").ok(),
            Some(Some(("reasoning_effort".to_string(), "high".to_string())))
        );
        let none = [json!({"id": "speed", "category": "", "choices": [{"value": "high"}]})];
        assert_eq!(
            start_setting(&none, "effort", "high").err().map(|n| n.code),
            Some("setting_missing")
        );
    }
}
